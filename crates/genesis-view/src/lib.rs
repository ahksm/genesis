//! Live view of a running world: a local HTTP API (v1) and the browser
//! page that shows the ground, the agents and the events.
//!
//! The simulation keeps running on the calling thread; the server runs
//! on its own thread and listens only on 127.0.0.1.

#![forbid(unsafe_code)]

mod assets;
pub mod family;
pub mod fauna;
pub mod history;
pub mod live;
pub mod map;
pub mod model;
pub mod server;
pub mod text;
pub mod why;

use genesis_brain::Brain;
use genesis_core::Event;
use genesis_runtime::{Pace, RunStats, Runtime};
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

pub use live::Shared;

#[derive(Clone, Debug)]
pub struct ViewOptions {
    /// World name shown on the page.
    pub name: String,
    /// Speed to start with; the page can change it.
    pub pace: Pace,
    /// First port to try; the next ten are tried if it is busy.
    pub port: u16,
    /// True when no `--fsync` was given: then a speed change from the page
    /// also changes when logs are forced to disk.
    pub durability_follows_pace: bool,
}

#[derive(Debug)]
pub enum ViewError {
    NoPort(u16),
    Runtime(genesis_runtime::RuntimeError),
    Io(std::io::Error),
}

impl std::fmt::Display for ViewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ViewError::NoPort(p) => write!(f, "ports {p}–{} are busy; give another with --port", p + 10),
            ViewError::Runtime(e) => write!(f, "{e}"),
            ViewError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ViewError {}

/// A random key for changing requests, new on every start.
pub fn new_token() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("system random generator");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn bind(first: u16) -> Result<TcpListener, ViewError> {
    for port in first..=first.saturating_add(10) {
        if let Ok(l) = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port))) {
            return Ok(l);
        }
    }
    Err(ViewError::NoPort(first))
}

/// Starts the server, then runs the world until `stop` is set or the
/// world reaches `until`.
/// `ready` gets the page address (with the key) once the server listens.
pub fn run_with_view<B: Brain>(
    rt: &mut Runtime<B>,
    opts: ViewOptions,
    until: Option<genesis_core::Tick>,
    stop: &AtomicBool,
    ready: impl FnOnce(&str),
    on_tick: impl FnMut(&Runtime<B>, &[Event]),
) -> Result<RunStats, ViewError> {
    let listener = bind(opts.port)?;
    listener.set_nonblocking(true).map_err(ViewError::Io)?;
    let port = listener.local_addr().map_err(ViewError::Io)?.port();
    let token = new_token();
    let shared = Arc::new(Shared::new(rt, opts.name, opts.pace, token.clone(), port));
    let app = server::router(shared.clone());
    let server = std::thread::Builder::new()
        .name("genesis-view".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("tokio runtime");
            rt.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listener).expect("listener");
                let _ = axum::serve(listener, app).await;
            });
        })
        .map_err(ViewError::Io)?;
    ready(&format!("http://127.0.0.1:{port}/#token={token}"));
    let stats =
        live::run_loop(rt, &shared, until, stop, opts.durability_follows_pace, on_tick).map_err(ViewError::Runtime);
    // Let the last frame reach open pages (the stream sends at most every
    // 100 ms); the server thread ends with the process.
    std::thread::sleep(std::time::Duration::from_millis(250));
    drop(server);
    stats
}
