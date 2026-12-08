//! `genesis new` starts a band unless told otherwise; the group and the
//! pair are still there, and each world runs and verifies.

use std::path::Path;
use std::process::Command;

fn genesis(args: &[&str], world: &Path) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_genesis")).arg(args[0]).arg(world).args(&args[1..]).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{args:?}: {stderr}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn new_starts_a_band_by_default() {
    let tmp = tempfile::tempdir().unwrap();
    for (world, args, name, agents) in [
        ("band", &[][..], "«Band»", 25),
        ("group", &["--preset", "group"][..], "«Группа»", 10),
        ("pair", &["--preset", "pair"][..], "«Пара основателей»", 2),
    ] {
        let dir = tmp.path().join(world);
        let mut new = vec!["new", "--seed", "3"];
        new.extend_from_slice(args);
        genesis(&new, &dir);
        genesis(&["run", "--speed", "max", "--for", "6h", "--quiet"], &dir);
        let info = genesis(&["info"], &dir);
        let line = info.lines().find(|l| l.contains("агентов при создании")).unwrap();
        assert!(line.contains(name) && line.ends_with(&format!(" {agents}")), "{line}");
        assert!(genesis(&["verify"], &dir).contains("Всё совпало"));
    }
}
