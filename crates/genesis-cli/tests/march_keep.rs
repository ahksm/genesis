//! `genesis bench --march <км> --keep <папка>`: the flag belongs to the
//! march, and a folder with anything in it is refused before the walk. (The
//! walk itself takes minutes in a debug build: the kept world is checked by
//! hand with `genesis verify` and `genesis view`.)

use std::process::Command;

fn bench(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_genesis")).arg("bench").args(args).output().unwrap();
    (out.status.success(), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}

#[test]
fn keep_is_a_flag_of_the_march() {
    let (ok, stdout, stderr) = bench(&["--keep", "genesis-keep-without-march"]);
    assert!(!ok && stdout.is_empty(), "{stdout}");
    assert!(stderr.contains("--march"), "{stderr}");
    assert!(!std::path::Path::new("genesis-keep-without-march").exists());
}

#[test]
fn a_folder_with_files_is_refused_before_the_walk() {
    let dir = std::env::temp_dir().join(format!("genesis-keep-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("письмо.txt"), "не мир").unwrap();
    let (ok, stdout, stderr) = bench(&["--march", "1", "--keep", dir.to_str().unwrap()]);
    assert!(!ok && stdout.is_empty(), "nothing is walked: {stdout}");
    assert!(stderr.contains("--keep") && stderr.contains("уже есть и не пуста"), "{stderr}");
    // The folder is as it was.
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["письмо.txt"]);
    assert_eq!(std::fs::read_to_string(dir.join("письмо.txt")).unwrap(), "не мир");
    // A file in place of the folder is refused as well.
    let (ok, _, stderr) = bench(&["--march", "1", "--keep", dir.join("письмо.txt").to_str().unwrap()]);
    assert!(!ok && stderr.contains("— файл; для мира с переходом нужна новая или пустая папка"), "{stderr}");
    std::fs::remove_dir_all(&dir).unwrap();
}
