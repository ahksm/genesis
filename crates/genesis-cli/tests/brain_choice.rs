//! `genesis new --brain v1`: the world records its brain, and running,
//! opening and verifying it go by that record (brain v0 stays the
//! default).

use std::path::Path;
use std::process::Command;

fn genesis(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_genesis")).args(args).output().unwrap();
    (out.status.success(), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}

fn world(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("genesis-brain-choice-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn info(dir: &Path) -> String {
    let (ok, stdout, stderr) = genesis(&["info", dir.to_str().unwrap()]);
    assert!(ok, "{stderr}");
    stdout
}

#[test]
fn a_world_runs_with_the_brain_it_was_made_with() {
    let v1 = world("v1");
    let d = v1.to_str().unwrap();
    let (ok, stdout, stderr) = genesis(&["new", d, "--seed", "4", "--agents", "4", "--brain", "v1"]);
    assert!(ok, "{stderr}");
    assert!(stdout.contains("genesis.brain.v1.homeostatic"), "{stdout}");
    assert!(info(&v1).contains("мозг genesis.brain.v1.homeostatic v2"));
    for _ in 0..2 {
        let (ok, _, stderr) = genesis(&["run", d, "--for", "3h", "--speed", "max", "--quiet"]);
        assert!(ok, "{stderr}");
    }
    let (ok, stdout, stderr) = genesis(&["verify", d]);
    assert!(ok, "{stdout}{stderr}");
    // Its numbers are those of mind v1.
    let v1n = world("v1n");
    let (ok, _, stderr) =
        genesis(&["new", v1n.to_str().unwrap(), "--brain", "v1", "--set", "brain.v1.drive_exponent=1"]);
    assert!(ok, "{stderr}");
    assert!(info(&v1n).contains("brain.v1.drive_exponent"));

    // Brain v0 is the default, and knows nothing of mind v1's numbers.
    let v0 = world("v0");
    let (ok, _, stderr) = genesis(&["new", v0.to_str().unwrap(), "--agents", "4"]);
    assert!(ok, "{stderr}");
    assert!(info(&v0).contains("мозг genesis.brain.v0"));
    let other = world("v0n");
    let (ok, _, stderr) = genesis(&["new", other.to_str().unwrap(), "--set", "brain.v1.drive_exponent=1"]);
    assert!(!ok && stderr.contains("brain.v1.drive_exponent"), "{stderr}");
    let (ok, _, stderr) = genesis(&["new", world("v9").to_str().unwrap(), "--brain", "v9"]);
    assert!(!ok && stderr.contains("v9"), "{stderr}");
    for dir in [v1, v1n, v0, other] {
        let _ = std::fs::remove_dir_all(dir);
    }
}
