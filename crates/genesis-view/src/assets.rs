//! The browser page, built from `client/` and embedded at compile time.

pub static INDEX_HTML: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/index.html"));
pub static APP_JS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app.js"));
pub static APP_CSS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app.css"));
