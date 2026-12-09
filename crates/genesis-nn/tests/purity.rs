//! A mind's network must stay a pure integer function: the same inputs give
//! the same outputs and the same learned weights on any computer. This test
//! fails if someone adds I/O, clocks, threads, hash maps or floating point.

use std::fs;
use std::path::Path;

const FORBIDDEN: &[&str] = &[
    "std::fs",
    "std::io",
    "std::net",
    "std::time",
    "std::thread",
    "std::env",
    "std::process",
    "HashMap",
    "HashSet",
    "f32",
    "f64",
    "Instant",
    "SystemTime",
];

#[test]
fn nn_sources_are_pure() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut problems = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            for word in FORBIDDEN {
                if code.contains(word) {
                    problems.push(format!("{}:{}: `{word}`", path.display(), n + 1));
                }
            }
        }
    }
    assert!(problems.is_empty(), "genesis-nn must stay pure:\n{}", problems.join("\n"));
}
