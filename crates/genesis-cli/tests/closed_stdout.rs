//! A closed reader (`genesis events | head`) is not an error: the program ends
//! quietly, and a running world stops as on Ctrl+C.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn genesis(args: &[&str], world: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_genesis"));
    c.arg(args[0]).arg(world).args(&args[1..]);
    c
}

fn ok(c: &mut Command) {
    assert!(c.stdout(Stdio::null()).status().unwrap().success());
}

fn quiet(out: Output) {
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && stderr.is_empty(), "status {:?}, stderr: {stderr}", out.status);
}

/// World time from `genesis info`, in ticks.
fn tick(world: &Path) -> u64 {
    let out = genesis(&["info"], world).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let line = text.lines().find(|l| l.contains("время мира")).unwrap();
    line.rsplit("такт").next().unwrap().chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap()
}

#[test]
fn closed_stdout_ends_quietly() {
    let tmp = tempfile::tempdir().unwrap();
    let world = tmp.path().join("w");
    ok(&mut genesis(&["new", "--seed", "7"], &world));
    ok(&mut genesis(&["run", "--speed", "max", "--for", "1d", "--quiet"], &world));

    // The reader is gone before the first line.
    for args in [&["info"][..], &["events", "--all"], &["verify"]] {
        let mut child = genesis(args, &world).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        drop(child.stdout.take());
        quiet(child.wait_with_output().unwrap());
    }

    // The reader leaves while the world runs: the world stops at its next line
    // and closes its logs, long before the 30 days.
    let start = tick(&world);
    let mut child = genesis(&["run", "--speed", "max", "--for", "30d"], &world)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while !line.starts_with("Скорость") {
        line.clear();
        assert!(reader.read_line(&mut line).unwrap() > 0, "no speed line");
    }
    drop(reader);
    quiet(child.wait_with_output().unwrap());
    let end = tick(&world);
    assert!(end > start && end < start + 30 * 1440, "ran from tick {start} to {end}");
    ok(&mut genesis(&["verify"], &world));
}
