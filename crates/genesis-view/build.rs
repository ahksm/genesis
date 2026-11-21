//! Embeds the browser page from `client/dist`. When the page has not been
//! built (no Node.js on this machine), a placeholder explains what to do.

use std::path::Path;
use std::{env, fs};

const FILES: [&str; 3] = ["index.html", "app.js", "app.css"];
/// Files that are also embedded compressed (`<name>.gz`).
const PACKED: [&str; 2] = ["app.js", "app.css"];

fn main() {
    let out = env::var("OUT_DIR").expect("OUT_DIR");
    let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../client/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    for name in FILES {
        let src = dist.join(name);
        println!("cargo:rerun-if-changed={}", src.display());
        let bytes = fs::read(&src).unwrap_or_else(|_| placeholder(name).into_bytes());
        // The script and the style are also kept compressed: the server
        // sends that copy to a browser that accepts gzip (860 KB of script
        // become about 250 KB).
        if PACKED.contains(&name) {
            fs::write(Path::new(&out).join(format!("{name}.gz")), gzip(&bytes)).expect("write packed asset");
        }
        fs::write(Path::new(&out).join(name), bytes).expect("write asset");
    }
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut packer = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    packer.write_all(bytes).expect("compress asset");
    packer.finish().expect("compress asset")
}

fn placeholder(name: &str) -> String {
    match name {
        "index.html" => "<!doctype html><meta charset=utf-8><title>Genesis</title>\
            <p>Страница не собрана. В папке client выполните <code>npm ci</code> и <code>npm run build</code>, \
            затем пересоберите программу.</p>"
            .to_string(),
        _ => String::new(),
    }
}
