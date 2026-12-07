//! The words of the tools' outputs (the lead's decision of 22.11.2026): a
//! 75 m patch is «участок», a chunk of 64 × 64 patches is «квадрат», and the
//! window the audit counts food and water in is «окно переписи 2 × 2
//! квадрата». The sources of the CLI and of the lab it prints (`genesis-lab`:
//! the audit and the calibration) are read as text: their code comments are
//! English, so every Russian word in them is one a user can read (an output,
//! an error or a line of `--help`).

use std::path::{Path, PathBuf};

/// The source folders: the CLI's own and the lab's.
fn roots() -> [PathBuf; 2] {
    let cli = Path::new(env!("CARGO_MANIFEST_DIR"));
    [cli.join("src"), cli.join("../genesis-lab/src")]
}

/// Every `.rs` file under `src`, with its text in lower case.
fn sources() -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<(String, String)>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push((path.display().to_string(), std::fs::read_to_string(&path).unwrap().to_lowercase()));
            }
        }
    }
    let mut out = Vec::new();
    for root in roots() {
        walk(&root, &mut out);
    }
    assert!(out.len() >= 7, "main, march, calibrate, audit and its modules: {}", out.len());
    out
}

/// A source file by its path inside its `src` folder, CLI or lab.
fn source(name: &str) -> String {
    let path = roots().iter().map(|r| r.join(name)).find(|p| p.exists()).unwrap_or_else(|| panic!("нет {name}"));
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn a_chunk_is_a_square_and_a_patch_is_a_plot() {
    // «чанк» and «кусок» for a chunk, «клетка» for a patch, in any form.
    for (path, text) in sources() {
        for stem in ["чанк", "клет", "кусок", "куск"] {
            let lines: Vec<String> = text
                .lines()
                .enumerate()
                .filter(|(_, l)| l.contains(stem))
                .map(|(n, l)| format!("{}: {}", n + 1, l.trim()))
                .collect();
            assert!(lines.is_empty(), "{path}: «{stem}» вместо «квадрат» или «участок»:\n{}", lines.join("\n"));
        }
    }
}

#[test]
fn the_census_is_counted_in_a_window() {
    let mut seen = 0;
    for (path, text) in sources() {
        for (at, _) in text.match_indices("перепис") {
            let before = text[..at].trim_end();
            let word = before.rsplit(|c: char| !c.is_alphabetic()).next().unwrap_or_default();
            assert!(word.starts_with("окн"), "{path}: «{word} перепис…» — перепись идёт в окне");
            seen += 1;
        }
    }
    assert!(seen >= 3, "{seen}");
    // Its size is said once, where the table of the audit begins.
    assert_eq!(source("audit.rs").matches("в окне переписи 2 × 2 квадрата (9,6 × 9,6 км вокруг группы").count(), 1);
}

#[test]
fn the_outputs_of_the_bench_speak_of_squares_and_plots() {
    let pinned = [
        ("audit.rs", "местность без края (участок 75 м)"),
        ("audit.rs", "стартовое окно: квадраты ({}, {})…({}, {}), старт на участке ({sx}, {sy})"),
        ("audit.rs", "‰ участков-котловин с водой"),
        ("audit/cohesion.rs", "сторона рамки, в которую помещается вся группа, ≤ 140 участков"),
        ("audit/cohesion.rs", "вокруг стоянки (окно 129 × 129 участков"),
        ("march.rs", "text::plural(steps as u64, \"участок\", \"участка\", \"участков\")"),
        ("march.rs", "все квадраты с записями досчитываются разом"),
        ("march.rs", "активных квадратов не больше 4 на агента в каждом такте"),
        ("march.rs", "открыто квадратов за переход от 9 до 40"),
        ("march.rs", "досчёт любого квадрата не дольше 1 мс"),
        ("calibrate.rs", "большая: 32 × 32 квадрата (2048 × 2048 участков)"),
        ("calibrate.rs", "СТАРТОВОЕ ОКНО (2 × 2 квадрата)"),
        ("calibrate.rs", "набросок квадрата для дальнего вида"),
    ];
    for (file, text) in pinned {
        assert!(source(file).contains(text), "{file}: нет «{text}»");
    }
}
