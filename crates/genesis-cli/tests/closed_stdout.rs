//! A closed reader (`genesis events | head`) is not an error: later lines are
//! dropped, the command finishes as usual, and a running world stops as on Ctrl+C.
//! `genesis events` on a missing world fails like `genesis info`.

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

/// Runs a command whose reader is gone before the first line.
fn closed(c: &mut Command) -> Output {
    let mut child = c.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    drop(child.stdout.take());
    child.wait_with_output().unwrap()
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
        quiet(closed(&mut genesis(args, &world)));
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

#[test]
fn closed_stdout_keeps_failures_and_cleanup() {
    let tmp = tempfile::tempdir().unwrap();

    // A failed check still fails and says why on stderr.
    let world = tmp.path().join("w");
    ok(&mut genesis(&["new", "--seed", "7"], &world));
    let manifest = world.join("manifest.json");
    let text = std::fs::read_to_string(&manifest).unwrap();
    assert!(text.contains(r#""branch": "main""#), "{text}");
    std::fs::write(&manifest, text.replace(r#""branch": "main""#, r#""branch": "other""#)).unwrap();
    let out = closed(&mut genesis(&["verify"], &world));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "status {:?}, stderr: {stderr}", out.status);
    assert!(stderr.starts_with("Ошибка: паспорт мира или профиль изменены после создания"), "stderr: {stderr}");

    // The benchmark still removes its temporary world.
    let temp = tmp.path().join("temp");
    std::fs::create_dir(&temp).unwrap();
    let mut bench = Command::new(env!("CARGO_BIN_EXE_genesis"));
    bench.args(["bench", "--days", "1", "--size", "32", "--agents", "3"]);
    for var in ["TMPDIR", "TMP", "TEMP"] {
        bench.env(var, &temp);
    }
    quiet(closed(&mut bench));
    let left: Vec<_> = std::fs::read_dir(&temp).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert!(left.is_empty(), "left behind: {left:?}");
}

#[test]
fn events_of_a_missing_world_is_the_same_error_as_info() {
    let tmp = tempfile::tempdir().unwrap();
    let world = tmp.path().join("nosuch");
    let info = genesis(&["info"], &world).output().unwrap();
    let events = genesis(&["events"], &world).output().unwrap();
    assert!(!info.status.success() && !events.status.success());
    let stderr = String::from_utf8_lossy(&events.stderr);
    assert!(stderr.contains("нет мира"), "{stderr}");
    assert_eq!(stderr, String::from_utf8_lossy(&info.stderr));
}
