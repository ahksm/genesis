//! The browser page, built from `client/` and embedded at compile time.
//! The script and the style are embedded twice: as they are and
//! compressed (gzip, made by `build.rs`).

pub static INDEX_HTML: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/index.html"));
pub static APP_JS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app.js"));
pub static APP_CSS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app.css"));
pub static APP_JS_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app.js.gz"));
pub static APP_CSS_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app.css.gz"));
