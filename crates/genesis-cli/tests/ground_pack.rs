//! `genesis pack build-test`, `pack info`, `new --pack`, `run`, `verify` and
//! `info` on a world whose ground comes from a pack.

use std::path::Path;
use std::process::Command;

fn genesis(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_genesis")).args(args).output().unwrap();
    (out.status.success(), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

#[test]
fn a_world_on_the_test_pack() {
    let tmp = tempfile::tempdir().unwrap();
    let (pack, world) = (tmp.path().join("pack"), tmp.path().join("world"));

    let (ok, out, err) = genesis(&["pack", "build-test", s(&pack), "--seed", "3", "--margin", "1"]);
    assert!(ok, "{err}");
    assert!(out.contains("16 квадратов"), "{out}");
    let hash = out.lines().find_map(|l| l.strip_prefix("Хеш пакета: ")).unwrap().to_string();
    assert_eq!(hash.len(), 64);

    let (ok, out, err) = genesis(&["pack", "info", s(&pack)]);
    assert!(ok, "{err}");
    assert!(out.contains(&hash) && out.contains("Все 16 плиток прочитаны"), "{out}");

    let (ok, out, err) = genesis(&["new", s(&world), "--seed", "3", "--pack", s(&pack), "--outside", "flat"]);
    assert!(ok, "{err}");
    assert!(out.contains(&format!("хеш пакета {hash}")) && out.contains("ровная сухая земля"), "{out}");

    let (ok, _, err) = genesis(&["run", s(&world), "--speed", "max", "--for", "2h", "--quiet"]);
    assert!(ok, "{err}");
    let (ok, out, err) = genesis(&["verify", s(&world)]);
    assert!(ok, "{err}");
    assert!(out.contains("плиток пакета местности: 16"), "{out}");
    let (ok, out, err) = genesis(&["info", s(&world)]);
    assert!(ok, "{err}");
    assert!(out.contains(&format!("местность: пакет «genesis.test-ground» v1, хеш пакета {hash}")), "{out}");

    // Another pack is refused.
    let other = tmp.path().join("other");
    assert!(genesis(&["pack", "build-test", s(&other), "--seed", "4", "--margin", "0"]).0);
    let (ok, _, err) = genesis(&["verify", s(&world), "--pack", s(&other)]);
    assert!(!ok && err.contains("не тот"), "{err}");
    // A pack is not built over another.
    let (ok, _, err) = genesis(&["pack", "build-test", s(&pack)]);
    assert!(!ok && err.contains("уже есть пакет"), "{err}");
    // `--outside` belongs to `--pack`.
    let (ok, _, _) = genesis(&["new", s(&tmp.path().join("w2")), "--outside", "flat"]);
    assert!(!ok);
}
