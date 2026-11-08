//! The core must stay a pure function of its inputs. This test fails if
//! someone adds I/O, clocks, threads, hash maps or floating point to it.

use std::fs;
use std::path::Path;

const FORBIDDEN: &[(&str, &str)] = &[
    ("std::fs", "файлы"),
    ("std::io", "ввод-вывод"),
    ("std::net", "сеть"),
    ("std::time", "часы"),
    ("std::thread", "потоки"),
    ("std::env", "окружение"),
    ("std::process", "процессы"),
    ("HashMap", "порядок обхода зависит от запуска"),
    ("HashSet", "порядок обхода зависит от запуска"),
    ("f32", "плавающая точка"),
    ("f64", "плавающая точка"),
    ("Instant", "часы"),
    ("SystemTime", "часы"),
];

/// Rust sources under `dir`, subfolders included.
fn sources(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn core_sources_are_pure() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut problems = Vec::new();
    let mut files = Vec::new();
    sources(&dir, &mut files);
    assert!(files.len() > 10);
    for path in files {
        let text = fs::read_to_string(&path).unwrap();
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            for (word, why) in FORBIDDEN {
                if code.contains(word) {
                    problems.push(format!("{}:{}: `{word}` ({why})", path.display(), n + 1));
                }
            }
        }
    }
    assert!(problems.is_empty(), "ядро должно быть чистым:\n{}", problems.join("\n"));
}
