//! API v1 end to end: a real world runs on a thread while requests go
//! through the router, guard included.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use genesis_access::{FeatureState, Profile, hash_hex};
use genesis_brain::v0::BrainV0;
use genesis_brain::{Brain, BrainError, BrainInfo};
use genesis_core::{
    Action, CalendarStart, ChunkPos, CoarseTile, Decision, EntityId, Need, Observation, Pos, StateHash, TICKS_PER_DAY,
    Tick, WorldCommand, WorldConfig, source_of,
};
use genesis_runtime::{Durability, Options, Pace, Runtime, verify};
use genesis_view::{Shared, live, server};
use serde_json::Value;
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use tower::ServiceExt;

const HOST: &str = "127.0.0.1:7878";
const TOKEN: &str = "test-token";

/// A brain that never does anything: its agents die of thirst.
struct IdleBrain;

impl Brain for IdleBrain {
    fn describe(&self) -> BrainInfo {
        BrainInfo { name: "test.idle".into(), version: 1, deterministic: true }
    }
    fn decide_batch(&mut self, _: Tick, obs: &[Observation]) -> Vec<Decision> {
        obs.iter().map(|o| Decision { agent: o.agent, action: Action::Idle }).collect()
    }
    fn checkpoint(&self) -> Vec<u8> {
        Vec::new()
    }
    fn restore(&mut self, _: &[u8]) -> Result<(), BrainError> {
        Ok(())
    }
}

/// A brain whose agents fall asleep and wake up every tick: a notable
/// event per agent per tick, and they die of thirst like idle ones.
struct FlipBrain;

impl Brain for FlipBrain {
    fn describe(&self) -> BrainInfo {
        BrainInfo { name: "test.flip".into(), version: 1, deterministic: true }
    }
    fn decide_batch(&mut self, _: Tick, obs: &[Observation]) -> Vec<Decision> {
        obs.iter()
            .map(|o| Decision { agent: o.agent, action: if o.asleep { Action::Idle } else { Action::Sleep } })
            .collect()
    }
    fn checkpoint(&self) -> Vec<u8> {
        Vec::new()
    }
    fn restore(&mut self, _: &[u8]) -> Result<(), BrainError> {
        Ok(())
    }
}

struct World<B: Brain + Send + 'static> {
    _dir: tempfile::TempDir,
    root: std::path::PathBuf,
    shared: Arc<Shared>,
    app: Router,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<Runtime<B>>>,
}

fn start<B: Brain + Send + 'static>(brain: B, pace: Pace, until: Option<Tick>) -> World<B> {
    start_with(Profile::personal(), brain, pace, until)
}

fn start_with<B: Brain + Send + 'static>(profile: Profile, brain: B, pace: Pace, until: Option<Tick>) -> World<B> {
    start_config(genesis_pack::mvp(5), profile, brain, pace, until)
}

fn start_config<B: Brain + Send + 'static>(
    config: WorldConfig,
    profile: Profile,
    brain: B,
    pace: Pace,
    until: Option<Tick>,
) -> World<B> {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let opts = Options { durability: Durability::Hour, ..Options::default() };
    let rt = Runtime::create(&root, "test", config, profile, brain, opts).unwrap();
    serve(dir, rt, pace, until)
}

/// A world of seed 5 that starts on `day_of_year` (0-based) at `hour`, in `climate`.
fn dated(day_of_year: u16, hour: u8, climate: &str) -> WorldConfig {
    let mut c = genesis_pack::mvp(5);
    c.start = CalendarStart { day_of_year, hour };
    c.climate = climate.to_string();
    c
}

/// Opens a world again, as after a restart of the program.
fn reopen<B: Brain + Send + 'static>(dir: tempfile::TempDir, brain: B, pace: Pace) -> World<B> {
    reopen_until(dir, brain, pace, None)
}

/// Opens a world again and runs it up to `until`.
fn reopen_until<B: Brain + Send + 'static>(
    dir: tempfile::TempDir,
    brain: B,
    pace: Pace,
    until: Option<Tick>,
) -> World<B> {
    let opts = Options { durability: Durability::Hour, ..Options::default() };
    let (rt, _) = Runtime::open(dir.path(), brain, opts).unwrap();
    serve(dir, rt, pace, until)
}

fn serve<B: Brain + Send + 'static>(
    dir: tempfile::TempDir,
    rt: Runtime<B>,
    pace: Pace,
    until: Option<Tick>,
) -> World<B> {
    serve_watched(dir, rt, pace, until, |_| {})
}

/// As [`serve`]; `on_tick` sees the runtime after every tick.
fn serve_watched<B: Brain + Send + 'static>(
    dir: tempfile::TempDir,
    mut rt: Runtime<B>,
    pace: Pace,
    until: Option<Tick>,
    mut on_tick: impl FnMut(&Runtime<B>) + Send + 'static,
) -> World<B> {
    let root = dir.path().to_path_buf();
    let shared = Arc::new(Shared::new(&rt, "test".into(), pace, TOKEN.into(), 7878));
    let app = server::router(shared.clone());
    let stop = Arc::new(AtomicBool::new(false));
    let (s, st) = (shared.clone(), stop.clone());
    let thread = std::thread::spawn(move || {
        live::run_loop(&mut rt, &s, until, &st, false, |rt, _| on_tick(rt)).unwrap();
        rt
    });
    World { _dir: dir, root, shared, app, stop, thread: Some(thread) }
}

impl<B: Brain + Send + 'static> World<B> {
    /// Stops the world; the folder lives as long as the returned guard.
    fn finish(mut self) -> (std::path::PathBuf, tempfile::TempDir) {
        self.stop.store(true, Ordering::SeqCst);
        let rt = self.thread.take().unwrap().join().unwrap();
        rt.close().unwrap();
        (self.root.clone(), self._dir)
    }

    async fn call(
        &self,
        method: &str,
        path: &str,
        host: Option<&str>,
        token: Option<&str>,
        body: &str,
    ) -> (StatusCode, Vec<u8>) {
        let mut req = Request::builder().method(method).uri(path);
        if let Some(h) = host {
            req = req.header("host", h);
        }
        if let Some(t) = token {
            req = req.header("x-genesis-token", t);
        }
        let req = req.body(Body::from(body.to_string())).unwrap();
        let resp = self.app.clone().oneshot(req).await.unwrap();
        let status = resp.status();
        (status, to_bytes(resp.into_body(), 1 << 26).await.unwrap().to_vec())
    }

    /// Only the status: the stream never ends.
    async fn status(&self, method: &str, path: &str, token: Option<&str>) -> StatusCode {
        let mut req = Request::builder().method(method).uri(path).header("host", HOST);
        if let Some(t) = token {
            req = req.header("x-genesis-token", t);
        }
        self.app.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap().status()
    }

    /// A GET with the headers of the answer.
    async fn get_raw(&self, path: &str) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        self.get_as(path, &[]).await
    }

    /// A GET as the owner (with the key), with the headers of the answer.
    async fn get_owner(&self, path: &str) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        self.get_as(path, &[("x-genesis-token", TOKEN)]).await
    }

    /// A GET with headers of its own, with the headers of the answer.
    async fn get_as(&self, path: &str, with: &[(&str, &str)]) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        let mut req = Request::builder().method("GET").uri(path).header("host", HOST);
        for (name, value) in with {
            req = req.header(*name, *value);
        }
        let resp = self.app.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        let (status, headers) = (resp.status(), resp.headers().clone());
        (status, headers, to_bytes(resp.into_body(), 1 << 26).await.unwrap().to_vec())
    }

    async fn get(&self, path: &str) -> (StatusCode, Value) {
        let (s, b) = self.call("GET", path, Some(HOST), None, "").await;
        (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }

    async fn post(&self, path: &str, body: &str) -> (StatusCode, Value) {
        let (s, b) = self.call("POST", path, Some(HOST), Some(TOKEN), body).await;
        (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }

    async fn post_as(&self, token: Option<&str>, path: &str, body: &str) -> (StatusCode, Value) {
        let (s, b) = self.call("POST", path, Some(HOST), token, body).await;
        (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }

    async fn tick(&self) -> u64 {
        self.get("/v1/state").await.1["tick"].as_u64().unwrap()
    }

    /// Pauses and waits until the frame says so.
    async fn pause(&self) -> u64 {
        assert_eq!(self.post("/v1/control", r#"{"action":"pause"}"#).await.0, StatusCode::OK);
        self.wait_for("pause", |v| v["paused"] == true, "/v1/state").await;
        // The tick in progress may still finish.
        tokio::time::sleep(Duration::from_millis(150)).await;
        self.tick().await
    }

    /// Waits for the result of a command in the event feed.
    async fn command_result(&self, command_id: u64) -> Value {
        let v = self
            .wait_for(
                "the command result",
                |v| v["events"].as_array().is_some_and(|l| l.iter().any(|e| e["command_id"] == command_id)),
                "/v1/events?min_importance=2&limit=1000",
            )
            .await;
        v["events"].as_array().unwrap().iter().find(|e| e["command_id"] == command_id).unwrap().clone()
    }

    async fn wait_for(&self, what: &str, mut ok: impl FnMut(&Value) -> bool, path: &str) -> Value {
        // Up to 2 min: only a guard against a hang, not a speed check. Debug
        // builds are slow, and on Windows every flush of the logs to disk
        // (once a simulated hour) costs far more than on Linux, so a month
        // of world at full speed took over 30 s on the Windows CI runner.
        for _ in 0..2400 {
            let (_, v) = self.get(path).await;
            if ok(&v) {
                return v;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("timed out waiting for {what}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_this_computer_and_only_with_the_key() {
    let w = start(BrainV0::new(5, 0), Pace::Speed(60.0), None);
    assert_eq!(w.call("GET", "/v1/world", Some(HOST), None, "").await.0, StatusCode::OK);
    assert_eq!(w.call("GET", "/v1/world", Some("localhost:7878"), None, "").await.0, StatusCode::OK);
    assert_eq!(w.call("GET", "/v1/world", Some("evil.example:7878"), None, "").await.0, StatusCode::FORBIDDEN);
    assert_eq!(w.call("GET", "/v1/world", None, None, "").await.0, StatusCode::FORBIDDEN);
    let pause = r#"{"action":"pause"}"#;
    assert_eq!(w.call("POST", "/v1/control", Some(HOST), None, pause).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(w.call("POST", "/v1/control", Some(HOST), Some("wrong"), pause).await.0, StatusCode::UNAUTHORIZED);
    let (code, body) = w.call("POST", "/v1/control", Some(HOST), Some(TOKEN), pause).await;
    assert_eq!(code, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    assert!(w.shared.control().paused);
    let (code, body) = w.get("/v1/nowhere").await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    assert!(body["error"].is_string());
    // The launch id is in the world and in every frame, and it is not the key.
    let (_, world) = w.get("/v1/world").await;
    let instance = world["instance"].as_str().unwrap().to_string();
    assert_eq!(instance.len(), 16);
    assert!(!TOKEN.contains(&instance));
    assert_eq!(w.get("/v1/state").await.1["instance"], instance.as_str());
    // A new world: the genesis events of the unfinished hour are in the feed.
    let (_, ev) = w.get("/v1/events?min_importance=2").await;
    let spawned = ev["events"].as_array().unwrap().iter().filter(|e| e["kind"] == "spawned").count();
    assert_eq!(spawned, 10);
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn errors_are_json_with_the_documented_codes() {
    let w = start(BrainV0::new(5, 0), Pace::Speed(60.0), None);
    let raw = |method: &'static str, path: &'static str, body: String| {
        let w = &w;
        async move {
            let (code, b) = w.call(method, path, Some(HOST), Some(TOKEN), &body).await;
            (code, serde_json::from_slice::<Value>(&b).unwrap_or(Value::Null))
        }
    };
    let (code, v) = raw("GET", "/v1/control", String::new()).await;
    assert_eq!(code, StatusCode::METHOD_NOT_ALLOWED);
    assert!(v["error"].is_string());
    let (code, v) = raw("POST", "/v1/control", "not json".into()).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    assert!(!v["error"].as_str().unwrap().is_empty());
    for bad in [
        r#"{"command":{"type":"nuke"}}"#,
        r#"{"command":{"type":"add_food","x":1,"y":1,"radius":1}}"#,
        r#"{"command":{"type":"add_food","x":1.5,"y":1,"radius":1,"units":5}}"#,
        r#"{"command":{"type":"add_food","x":"1","y":1,"radius":1,"units":5}}"#,
    ] {
        let (code, v) = raw("POST", "/v1/proposals", bad.into()).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
        assert!(!v["error"].as_str().unwrap().contains("invalid"), "{v}");
    }
    let (code, v) = raw("POST", "/v1/control", format!(r#"{{"action":"pause","x":"{}"}}"#, "a".repeat(3 << 20))).await;
    assert_eq!(code, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(v["error"].is_string());
    // An agent stands on land.
    let f = w.wait_for("agents", |v| v["agents"].as_array().is_some_and(|a| !a.is_empty()), "/v1/state").await;
    let (x, y) = (&f["agents"][0]["x"], &f["agents"][0]["y"]);
    let body = format!(r#"{{"command":{{"type":"add_food","x":{x},"y":{y},"radius":0,"units":5}}}}"#);
    let (code, p) = w.post("/v1/proposals", &body).await;
    assert_eq!(code, StatusCode::CREATED);
    let at = place(&w.shared, x.as_i64().unwrap(), y.as_i64().unwrap());
    assert_eq!(p["summary"], format!("Add 5 units of food to the cell: {at}"));
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_speed_change_shows_at_once_even_at_slow_speed() {
    let w = start(BrainV0::new(5, 0), Pace::Speed(1.0), None);
    w.wait_for("first frame", |v| v["speed"]["requested"] == 1.0, "/v1/state").await;
    w.post("/v1/control", r#"{"action":"speed","speed":2}"#).await;
    let v = w.wait_for("the new speed", |v| v["speed"]["requested"] == 2.0, "/v1/state").await;
    assert_eq!(v["tick"], 0);
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_confirmed_while_paused_is_applied_before_stopping() {
    let w = start(BrainV0::new(5, 0), Pace::Speed(600.0), None);
    w.wait_for("ticks", |v| v["tick"].as_u64().unwrap_or(0) > 2, "/v1/state").await;
    w.post("/v1/control", r#"{"action":"pause"}"#).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let paused_at = w.get("/v1/state").await.1["tick"].as_u64().unwrap();
    let (_, p) = w.post("/v1/proposals", r#"{"command":{"type":"set_regrowth","percent":50}}"#).await;
    let (_, c) = w.post(&format!("/v1/proposals/{}/confirm", p["id"]), "").await;
    let command_id = c["command_id"].as_u64().expect("command number");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(w.get("/v1/state").await.1["tick"].as_u64().unwrap(), paused_at, "still paused");
    let (root, dir) = w.finish();
    assert!(verify(&root).unwrap().ok());
    // In the input log: a resume replays it.
    let opts = Options { durability: Durability::Hour, ..Options::default() };
    let (rt, _) = Runtime::open(&root, BrainV0::new(5, 0), opts).unwrap();
    assert_eq!(rt.world().tick(), paused_at + 1);
    assert_eq!(rt.world().state().regrowth_percent, 50);
    let applied = rt
        .unflushed_events()
        .iter()
        .any(|e| matches!(e.kind, genesis_core::EventKind::CommandApplied { command_id: id, .. } if id == command_id));
    assert!(applied);
    drop(rt);
    drop(dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn static_and_binary_data_have_the_documented_shape() {
    let w = start(BrainV0::new(5, 0), Pace::Max, None);
    let (code, page) = w.call("GET", "/", Some(HOST), None, "").await;
    assert_eq!(code, StatusCode::OK);
    assert!(String::from_utf8_lossy(&page).to_lowercase().contains("<html") || !page.is_empty());
    // The script and the style go compressed to a browser that accepts it.
    for (path, kind) in [("/app.js", "text/javascript; charset=utf-8"), ("/app.css", "text/css; charset=utf-8")] {
        let (code, headers, plain) = w.get_raw(path).await;
        assert_eq!((code, headers["content-type"].to_str().unwrap()), (StatusCode::OK, kind));
        assert!(headers.get("content-encoding").is_none(), "{path}: plain unless asked");
        assert_eq!(headers["vary"], "Accept-Encoding");
        let (code, headers, packed) = w.get_as(path, &[("accept-encoding", "gzip, deflate, br")]).await;
        assert_eq!((code, headers["content-encoding"].to_str().unwrap()), (StatusCode::OK, "gzip"));
        assert_eq!(headers["content-type"], kind);
        let mut unpacked = Vec::new();
        flate2::read::GzDecoder::new(&packed[..]).read_to_end(&mut unpacked).unwrap();
        assert_eq!(unpacked, plain, "{path}");
        assert!(
            plain.len() < 10_000 || packed.len() * 5 < plain.len() * 2,
            "{path}: {} of {}",
            packed.len(),
            plain.len()
        );
        let (_, headers, body) = w.get_as(path, &[("accept-encoding", "br, gzip;q=0")]).await;
        assert!(headers.get("content-encoding").is_none() && body == plain, "{path}: gzip refused");
    }
    // The map of the bounded world is gone with its routes.
    for gone in ["/v1/terrain", "/v1/layers/food", "/v1/layers/water", "/v1/layers/plants", "/v1/layers/trail"] {
        assert_eq!(w.get(gone).await.0, StatusCode::NOT_FOUND, "{gone}");
    }
    w.wait_for("a frame with agents", |v| v["tick"].as_u64().unwrap_or(0) > 100, "/v1/state").await;
    let (_, world) = w.get("/v1/world").await;
    assert!(world.get("width").is_none() && world["map"]["chunk"] == 64);
    assert_eq!(world["track_ticks"], 1440);
    let (_, track) = w.get("/v1/track").await;
    let frames = track["frames"].as_array().unwrap();
    assert!(!frames.is_empty() && frames.len() <= 1440);
    assert_eq!(track["agents"].as_array().unwrap().len(), 10);
    assert_eq!(track["to"].as_u64().unwrap() - track["from"].as_u64().unwrap() + 1, frames.len() as u64);
    // The last tick of the track is the tick of the frame, with the same positions.
    w.post("/v1/control", r#"{"action":"pause"}"#).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let (_, state) = w.get("/v1/state").await;
    let (_, track) = w.get("/v1/track").await;
    assert_eq!(track["to"], state["tick"]);
    let last = track["frames"].as_array().unwrap().last().unwrap().as_array().unwrap();
    for (i, id) in track["agents"].as_array().unwrap().iter().enumerate() {
        let a = state["agents"].as_array().unwrap().iter().find(|a| a["id"] == *id).unwrap();
        assert_eq!((last[i][0].as_i64(), last[i][1].as_i64()), (a["x"].as_i64(), a["y"].as_i64()));
    }
    let (code, _) = w.get("/v1/agents/abc").await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    let (code, _) = w.get("/v1/agents/999").await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (_, a) = w.get("/v1/agents/1").await;
    assert_eq!(a["alive"], true);
    assert!(a["memory"]["water_places"].is_u64());
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_confirmed_proposal_goes_through_the_input_log() {
    let w = start(BrainV0::new(5, 0), Pace::Speed(3650.0), None);
    let frame = w.wait_for("agents", |v| v["agents"].as_array().is_some_and(|a| !a.is_empty()), "/v1/state").await;
    let (x, y) = (frame["agents"][0]["x"].as_i64().unwrap(), frame["agents"][0]["y"].as_i64().unwrap());

    let bad = r#"{"command":{"type":"add_food","x":1,"y":1,"radius":99,"units":5}}"#;
    assert_eq!(w.post("/v1/proposals", bad).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(w.post("/v1/proposals", "{not json").await.0, StatusCode::BAD_REQUEST);

    let body = format!(r#"{{"command":{{"type":"add_food","x":{x},"y":{y},"radius":1,"units":40}}}}"#);
    let (code, p) = w.post("/v1/proposals", &body).await;
    assert_eq!(code, StatusCode::CREATED);
    assert_eq!(p["status"], "pending");
    assert!(p["summary"].as_str().unwrap().contains("40"));
    let id = p["id"].as_u64().unwrap();
    let (code, c) = w.post(&format!("/v1/proposals/{id}/confirm"), "").await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(c["status"], "queued");
    let command_id = c["command_id"].as_u64().expect("command number assigned");
    assert_eq!(w.post(&format!("/v1/proposals/{id}/confirm"), "").await.0, StatusCode::CONFLICT);

    let (_, r) = w.post("/v1/proposals", r#"{"command":{"type":"set_regrowth","percent":50}}"#).await;
    let rid = r["id"].as_u64().unwrap();
    assert_eq!(w.post(&format!("/v1/proposals/{rid}/reject"), "").await.1["status"], "rejected");
    assert_eq!(w.post(&format!("/v1/proposals/{rid}/confirm"), "").await.0, StatusCode::CONFLICT);

    let v = w
        .wait_for(
            "command_applied",
            |v| {
                v["events"]
                    .as_array()
                    .is_some_and(|l| l.iter().any(|e| e["kind"] == "command_applied" && e["command_id"] == command_id))
            },
            "/v1/events?min_importance=2",
        )
        .await;
    let applied = v["events"].as_array().unwrap().iter().find(|e| e["kind"] == "command_applied").unwrap();
    assert!(applied["text"].as_str().unwrap().contains(&format!("#{command_id}")));
    let (_, list) = w.get("/v1/proposals").await;
    let list = list["proposals"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    let done = list.iter().find(|p| p["id"] == id).unwrap();
    assert_eq!(done["result"]["applied"], true);
    assert_eq!(done["result"]["event"], applied["id"]);
    assert!(list.iter().find(|p| p["id"] == rid).unwrap()["result"].is_null());
    // The world has no edge, but coordinates have a limit: 2²⁴ patches.
    let too_far = r#"{"command":{"type":"add_food","x":16777217,"y":1,"radius":1,"units":5}}"#;
    let (code, v) = w.post("/v1/proposals", too_far).await;
    assert_eq!(
        (code, v["error"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some("the place is too far from the start"))
    );
    let (root, _guard) = w.finish();
    let report = verify(&root).unwrap();
    assert!(report.ok(), "{:?}", report.problem);
}

#[tokio::test(flavor = "multi_thread")]
async fn pause_holds_the_world_and_speed_changes() {
    let w = start(BrainV0::new(5, 0), Pace::Speed(600.0), None);
    w.wait_for("ticks", |v| v["tick"].as_u64().unwrap_or(0) > 3, "/v1/state").await;
    let (_, c) = w.post("/v1/control", r#"{"action":"pause"}"#).await;
    assert_eq!(c["paused"], true);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let t1 = w.get("/v1/state").await.1["tick"].as_u64().unwrap();
    tokio::time::sleep(Duration::from_millis(400)).await;
    let (_, s) = w.get("/v1/state").await;
    assert_eq!(s["tick"].as_u64().unwrap(), t1);
    assert_eq!(s["paused"], true);
    let (_, c) = w.post("/v1/control", r#"{"action":"speed","speed":"max"}"#).await;
    assert_eq!(c["speed"]["max"], true);
    assert_eq!(w.post("/v1/control", r#"{"action":"speed","speed":0}"#).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(w.post("/v1/control", r#"{"action":"jump"}"#).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    w.post("/v1/control", r#"{"action":"resume"}"#).await;
    w.wait_for("ticks after resume", |v| v["tick"].as_u64().unwrap_or(0) > t1 + 100, "/v1/state").await;
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn why_tells_what_the_operator_did() {
    let dir = tempfile::tempdir().unwrap();
    let opts = Options { durability: Durability::Hour, ..Options::default() };
    let mut rt =
        Runtime::create(dir.path(), "test", genesis_pack::mvp(5), Profile::personal(), IdleBrain, opts).unwrap();
    rt.queue_command(WorldCommand::TendAgent { agent: EntityId(1), need: Need::Thirst });
    let w = serve(dir, rt, Pace::Max, Some(3 * TICKS_PER_DAY));
    let v = w
        .wait_for("deaths", |v| v["events"].as_array().is_some_and(|l| l.len() == 10), "/v1/events?min_importance=3")
        .await;
    let death = v["events"].as_array().unwrap().iter().find(|e| e["agent"] == 1).unwrap().clone();
    let (_, why) = w.get(&format!("/v1/events/{}/why", death["id"])).await;
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert!(
        facts.iter().any(|f| f.starts_with("The operator gave the agent water: 1 April, year 1, 06:00, ")),
        "{facts:?}"
    );
    // Watched since its birth.
    assert!(facts.contains(&"Never drank in its whole life."), "{facts:?}");
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn why_explains_a_death() {
    let w = start(IdleBrain, Pace::Max, Some(3 * TICKS_PER_DAY));
    let v = w
        .wait_for("deaths", |v| v["events"].as_array().is_some_and(|l| l.len() == 10), "/v1/events?min_importance=3")
        .await;
    let death = &v["events"][0];
    assert_eq!(death["kind"], "died");
    let id = death["id"].as_u64().unwrap();
    let (code, why) = w.get(&format!("/v1/events/{id}/why")).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(why["chain"][0]["kind"], "need_critical");
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert!(facts.iter().any(|f| f.contains("water")), "{facts:?}");
    assert!(facts.iter().any(|f| f.contains("Age")), "{facts:?}");
    let agent = death["agent"].as_u64().unwrap();
    let (_, a) = w.get(&format!("/v1/agents/{agent}")).await;
    assert_eq!(a["alive"], false);
    assert_eq!(a["death"]["cause"], "dehydration");
    // The body of the dead is not kept.
    assert!(a["hunger"].is_null() && a["thirst"].is_null() && a["energy"].is_null(), "{a}");
    assert_eq!(a["health"], 0);
    assert_eq!(a["generation"], 0);
    let sex = a["sex"].clone();
    let (_, s) = w.get("/v1/state").await;
    assert_eq!(s["alive"], 0);
    assert_eq!(s["dead"], 10);
    assert_eq!(w.get("/v1/events/999999999/why").await.0, StatusCode::NOT_FOUND);
    let (_, guard) = w.finish();

    // After a restart: the same death, its cause, and nothing made up.
    let w = reopen(guard, IdleBrain, Pace::Max);
    let a = w.wait_for("the dead agent", |v| v["alive"] == false, &format!("/v1/agents/{agent}")).await;
    // The world keeps the sex and the generation of the dead.
    assert!(a["hunger"].is_null() && a["generation"] == 0 && a["sex"] == sex, "{a}");
    assert_eq!(a["death"]["cause"], "dehydration");
    let (_, why) = w.get(&format!("/v1/events/{id}/why")).await;
    assert_eq!(why["chain"][0]["kind"], "need_critical");
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn deaths_outlive_the_event_memory() {
    let w = start(FlipBrain, Pace::Max, None);
    let (_, x, y) = first_agent(&w).await;
    let v = w
        .wait_for("deaths", |v| v["events"].as_array().is_some_and(|l| l.len() == 10), "/v1/events?min_importance=3")
        .await;
    let death = v["events"][0].clone();
    let id = death["id"].as_u64().unwrap();
    let agent = death["agent"].as_u64().unwrap();
    // Newcomers who fall asleep and wake up every tick push the death out of the feed.
    for _ in 0..4 {
        let (code, p) =
            w.post("/v1/proposals", &format!(r#"{{"command":{{"type":"spawn_agent","x":{x},"y":{y}}}}}"#)).await;
        assert_eq!(code, StatusCode::CREATED, "{p}");
        assert_eq!(w.post(&format!("/v1/proposals/{}/confirm", p["id"]), "").await.0, StatusCode::OK);
    }
    for _ in 0..600 {
        if w.shared.live().events.front().is_some_and(|e| e.id > id) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(w.shared.live().events.front().is_some_and(|e| e.id > id), "the feed still holds the death");
    let listed = |v: &Value| v["events"].as_array().unwrap().iter().any(|e| e["id"] == id);
    let (_, v) = w.get("/v1/events?min_importance=3").await;
    assert!(listed(&v), "{v}");
    assert!(!listed(&w.get(&format!("/v1/events?min_importance=3&after={id}")).await.1));
    let (code, why) = w.get(&format!("/v1/events/{id}/why")).await;
    assert_eq!(code, StatusCode::OK, "{why}");
    assert_eq!(why["event"]["kind"], "died");
    assert_eq!(why["chain"][0]["kind"], "need_critical");
    assert!(!why["facts"].as_array().unwrap().is_empty(), "{why}");
    let (_, guard) = w.finish();

    // After a restart the death is read back from disk with the rest.
    let w = reopen(guard, FlipBrain, Pace::Speed(1.0));
    let (_, v) = w.get("/v1/events?min_importance=3").await;
    assert!(listed(&v), "{v}");
    let (code, why) = w.get(&format!("/v1/events/{id}/why")).await;
    assert_eq!(code, StatusCode::OK, "{why}");
    assert_eq!(why["chain"][0]["kind"], "need_critical");
    // The dead agent's card still tells of the death.
    let has_death = |v: &Value| v["recent_events"].as_array().is_some_and(|l| l.iter().any(|e| e["id"] == id));
    w.wait_for("the dead agent", has_death, &format!("/v1/agents/{agent}")).await;
    w.finish();
}

/// The first living agent of the frame and where it stands.
async fn first_agent<B: Brain + Send + 'static>(w: &World<B>) -> (u64, i64, i64) {
    let f = w.wait_for("agents", |v| v["agents"].as_array().is_some_and(|a| !a.is_empty()), "/v1/state").await;
    let a = &f["agents"][0];
    (a["id"].as_u64().unwrap(), a["x"].as_i64().unwrap(), a["y"].as_i64().unwrap())
}

/// «3.2 km east, 1.1 km north of the start»: a place as the server tells it.
fn place(w: &Shared, x: i64, y: i64) -> String {
    genesis_view::text::place(x as i32, y as i32, w.start)
}

/// The patches of the square of `r` around a place, row by row.
fn around(x: i32, y: i32, r: i32) -> impl Iterator<Item = (i32, i32)> {
    (y - r..=y + r).flat_map(move |cy| (x - r..=x + r).map(move |cx| (cx, cy)))
}

/// Basin depth and water depth today of a patch, from the view's own ground.
fn water_at(w: &Shared, x: i32, y: i32) -> (u8, u8) {
    let drop = w.live().ground.now.water_drop;
    let basin = w.ground.reader().patch(x, y).basin;
    (basin, basin.saturating_sub(drop))
}

/// A patch with water today near the start.
fn water_cell(w: &Shared) -> (i32, i32) {
    around(w.start.x, w.start.y, 96).find(|(x, y)| water_at(w, *x, *y).1 > 0).expect("water near the start")
}

/// «1 cell», «5 cells».
fn from_patches(n: usize) -> &'static str {
    if n == 1 { "cell" } else { "cells" }
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn i32_at(b: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

/// The chunk of a patch coordinate.
fn chunk(v: i32) -> i32 {
    v.div_euclid(64)
}

/// A live answer: tick, water version and per chunk its place and the
/// four planes (food, water depth, flags, trail).
struct LiveMap {
    tick: u64,
    water_version: u32,
    chunks: Vec<(i32, i32, Vec<u8>)>,
}

fn parse_live(b: &[u8]) -> LiveMap {
    const N: usize = 4096;
    assert_eq!(&b[..4], b"GNLV");
    assert_eq!((u16_at(b, 4), u16_at(b, 6), u16_at(b, 22)), (1, 64, 0));
    let count = usize::from(u16_at(b, 20));
    assert_eq!(b.len(), 24 + count * (8 + 4 * N), "24 bytes and 16 392 per chunk");
    let chunks = (0..count)
        .map(|k| {
            let at = 24 + k * (8 + 4 * N);
            (i32_at(b, at), i32_at(b, at + 4), b[at + 8..at + 8 + 4 * N].to_vec())
        })
        .collect();
    LiveMap {
        tick: u64::from_le_bytes(b[8..16].try_into().unwrap()),
        water_version: u32::from_le_bytes(b[16..20].try_into().unwrap()),
        chunks,
    }
}

/// A coarse answer: per chunk in row order its place, the presence byte
/// and (unless absent) the 256 bytes of its blocks.
fn parse_coarse(b: &[u8]) -> Vec<(i32, i32, u8, Vec<u8>)> {
    assert_eq!(&b[..4], b"GNCO");
    assert_eq!((u16_at(b, 4), u16_at(b, 6)), (1, 64));
    let (cx0, cy0, w, h) = (i32_at(b, 8), i32_at(b, 12), i32::from(u16_at(b, 16)), i32::from(u16_at(b, 18)));
    let mut at = 20;
    let mut out = Vec::new();
    for cy in cy0..cy0 + h {
        for cx in cx0..cx0 + w {
            let presence = b[at];
            at += 1;
            let blocks = if presence == 0 { Vec::new() } else { b[at..at + 256].to_vec() };
            at += blocks.len();
            out.push((cx, cy, presence, blocks));
        }
    }
    assert_eq!(at, b.len(), "nothing after the last chunk");
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn a_viewer_may_look_but_not_change() {
    let w = start(BrainV0::new(5, 0), Pace::Speed(600.0), None);
    let (_, x, y) = first_agent(&w).await;
    let (code, p) = w.post("/v1/proposals", r#"{"command":{"type":"set_regrowth","percent":50}}"#).await;
    assert_eq!(code, StatusCode::CREATED);
    let id = p["id"].as_u64().unwrap();
    let add = format!(r#"{{"command":{{"type":"add_food","x":{x},"y":{y},"radius":1,"units":5}}}}"#);
    let changing = [
        ("/v1/control".to_string(), r#"{"action":"pause"}"#.to_string()),
        ("/v1/control".to_string(), r#"{"action":"step","ticks":5}"#.to_string()),
        ("/v1/control".to_string(), r#"{"action":"speed","speed":"max"}"#.to_string()),
        ("/v1/proposals".to_string(), add.clone()),
        (format!("/v1/proposals/{id}/confirm"), String::new()),
        (format!("/v1/proposals/{id}/reject"), String::new()),
    ];
    for (path, body) in &changing {
        for token in [None, Some("wrong"), Some("")] {
            let (code, v) = w.post_as(token, path, body).await;
            assert_eq!(code, StatusCode::UNAUTHORIZED, "{path} {body} {token:?}");
            assert_eq!(v["error"], "no access key: open the link shown by the genesis program");
            assert!(v.get("type").is_none(), "{v}");
        }
    }
    // Nothing changed.
    assert!(!w.shared.control().paused);
    assert_eq!(w.get("/v1/proposals").await.1["proposals"].as_array().unwrap().len(), 1);
    assert_eq!(w.get("/v1/proposals").await.1["proposals"][0]["status"], "pending");
    // Everything a page reads is open without the key.
    for (path, method) in server::route_list() {
        if method != Method::GET {
            continue;
        }
        let path = path.replace("{id}", "1");
        let code = w.status("GET", &path, None).await;
        assert!(code != StatusCode::UNAUTHORIZED && code != StatusCode::FORBIDDEN, "{path}: {code}");
    }
    // The owner may do all of it.
    assert_eq!(w.post("/v1/control", r#"{"action":"pause"}"#).await.0, StatusCode::OK);
    assert_eq!(w.post("/v1/control", r#"{"action":"step","ticks":5}"#).await.0, StatusCode::OK);
    assert_eq!(w.post("/v1/proposals", &add).await.0, StatusCode::CREATED);
    assert_eq!(w.post(&format!("/v1/proposals/{id}/confirm"), "").await.0, StatusCode::OK);
    let (_, r) = w.post("/v1/proposals", &add).await;
    assert_eq!(w.post(&format!("/v1/proposals/{}/reject", r["id"]), "").await.1["status"], "rejected");
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_public_world_refuses_what_its_profile_switches_off() {
    let mut profile = Profile::public();
    profile.profile_id = "public-strict".into();
    profile.features.insert("console.spawn_agent".into(), FeatureState::Off);
    profile.features.insert("console.tend_agent".into(), FeatureState::Gated);
    profile.forbids.push("control_clock".into());
    let w = start_with(profile, BrainV0::new(5, 0), Pace::Speed(600.0), None);
    let (_, world) = w.get("/v1/world").await;
    assert_eq!(world["profile"], serde_json::json!({"id": "public-strict", "class": "public", "version": 1}));
    let (agent, x, y) = first_agent(&w).await;

    let spawn = format!(r#"{{"command":{{"type":"spawn_agent","x":{x},"y":{y}}}}}"#);
    let (code, v) = w.post("/v1/proposals", &spawn).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    assert_eq!(v["type"], "disabled-by-publication-profile");
    assert_eq!(v["error"], "publication profile «public-strict» does not allow the command «new agent»");
    let (code, v) = w.post("/v1/control", r#"{"action":"pause"}"#).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    assert_eq!(v["type"], "disabled-by-publication-profile");
    assert_eq!(v["error"], "publication profile «public-strict» does not allow controlling the clock");
    assert!(!w.shared.control().paused);
    // Without the key the answer is about the key, not the profile.
    let (code, v) = w.post_as(None, "/v1/proposals", &spawn).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
    assert!(v.get("type").is_none());

    // What the profile allows works; gated counts as allowed for now.
    let tend = format!(r#"{{"command":{{"type":"tend_agent","agent":{agent},"need":"hunger"}}}}"#);
    let (code, p) = w.post("/v1/proposals", &tend).await;
    assert_eq!(code, StatusCode::CREATED, "{p}");
    let (code, c) = w.post(&format!("/v1/proposals/{}/confirm", p["id"]), "").await;
    assert_eq!(code, StatusCode::OK);
    let applied = w.command_result(c["command_id"].as_u64().unwrap()).await;
    assert_eq!(applied["kind"], "command_applied");
    let (root, _guard) = w.finish();
    assert!(verify(&root).unwrap().ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_step_runs_exactly_the_asked_ticks_and_stays_paused() {
    let w = start(BrainV0::new(5, 0), Pace::Speed(600.0), None);
    w.wait_for("ticks", |v| v["tick"].as_u64().unwrap_or(0) > 2, "/v1/state").await;
    let (code, v) = w.post("/v1/control", r#"{"action":"step"}"#).await;
    assert_eq!(code, StatusCode::CONFLICT);
    assert_eq!(v["error"], "stepping works only while paused");

    let t0 = w.pause().await;
    let (code, c) = w.post("/v1/control", r#"{"action":"step"}"#).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(c["paused"], true);
    w.wait_for("one tick", |v| v["tick"] == t0 + 1, "/v1/state").await;
    assert_eq!(w.post("/v1/control", r#"{"action":"step","ticks":60}"#).await.0, StatusCode::OK);
    w.wait_for("an hour", |v| v["tick"] == t0 + 61, "/v1/state").await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    let (_, f) = w.get("/v1/state").await;
    assert_eq!((f["tick"].as_u64(), &f["paused"]), (Some(t0 + 61), &Value::Bool(true)));
    assert_eq!(w.shared.control().steps, 0);
    for bad in [r#""ticks":0"#, r#""ticks":1441"#, r#""ticks":1.5"#, r#""ticks":"5""#, r#""ticks":-1"#] {
        let body = format!(r#"{{"action":"step",{bad}}}"#);
        assert_eq!(w.post("/v1/control", &body).await.0, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
    }
    // A command confirmed on pause is applied by the next step, and its
    // events reach the feed.
    let (_, p) = w.post("/v1/proposals", r#"{"command":{"type":"set_regrowth","percent":40}}"#).await;
    let (_, c) = w.post(&format!("/v1/proposals/{}/confirm", p["id"]), "").await;
    let command_id = c["command_id"].as_u64().unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(w.tick().await, t0 + 61, "confirming does not tick");
    assert_eq!(w.post("/v1/control", r#"{"action":"step","ticks":1440}"#).await.0, StatusCode::OK);
    let applied = w.command_result(command_id).await;
    assert_eq!(applied["kind"], "command_applied");
    assert_eq!(applied["tick"], t0 + 61);
    w.wait_for("a day", |v| v["tick"] == t0 + 61 + 1440, "/v1/state").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(w.tick().await, t0 + 61 + 1440);
    // After a resume the world runs on as usual, and the speed shown is
    // not inflated by the ticks of the step.
    w.post("/v1/control", r#"{"action":"resume"}"#).await;
    for _ in 0..5 {
        tokio::time::sleep(Duration::from_millis(200)).await;
        let actual = w.get("/v1/state").await.1["speed"]["actual"].as_f64().unwrap();
        assert!(actual < 1800.0, "{actual}");
    }
    w.wait_for("ticks after resume", |v| v["tick"].as_u64().unwrap_or(0) > t0 + 1600, "/v1/state").await;
    let (root, _guard) = w.finish();
    let report = verify(&root).unwrap();
    assert!(report.ok(), "{:?}", report.problem);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_new_commands_go_through_the_input_log() {
    let w = start(BrainV0::new(5, 0), Pace::Speed(600.0), None);
    let (agent, x, y) = first_agent(&w).await;
    w.pause().await;
    let alive = w.get("/v1/state").await.1["alive"].as_u64().unwrap();
    let (wx, wy) = water_cell(&w.shared);

    let land = around(x as i32, y as i32, 2).filter(|(cx, cy)| water_at(&w.shared, *cx, *cy).1 == 0).count();
    let cells = from_patches(land);
    let at = place(&w.shared, x, y);
    let commands = [
        (
            format!(r#"{{"type":"clear_food","x":{x},"y":{y},"radius":2}}"#),
            format!("Remove food from {land} land {cells} around the place: {at}"),
        ),
        (format!(r#"{{"type":"clear_food","x":{x},"y":{y},"radius":0}}"#), format!("Remove food from the cell: {at}")),
        (format!(r#"{{"type":"spawn_agent","x":{x},"y":{y}}}"#), format!("New agent: {at}")),
        (
            format!(r#"{{"type":"spawn_agent","x":{x},"y":{y},"sex":"female","age_years":27}}"#),
            format!("New agent: {at}: woman, 27 years"),
        ),
        (
            format!(r#"{{"type":"spawn_agent","x":{x},"y":{y},"sex":"male","age_years":4}}"#),
            format!("New agent: {at}: boy, 4 years"),
        ),
        (
            format!(r#"{{"type":"spawn_agent","x":{x},"y":{y},"sex":"female","age_years":0}}"#),
            format!("New agent: {at}: newborn girl"),
        ),
        (format!(r#"{{"type":"tend_agent","agent":{agent},"need":"hunger"}}"#), format!("Feed agent A{agent}")),
        (
            format!(r#"{{"type":"tend_agent","agent":{agent},"need":"thirst"}}"#),
            format!("Give water to agent A{agent}"),
        ),
        (
            format!(r#"{{"type":"tend_agent","agent":{agent},"need":"energy"}}"#),
            format!("Restore the energy of agent A{agent}"),
        ),
        (format!(r#"{{"type":"tend_agent","agent":{agent},"need":"cold"}}"#), format!("Warm agent A{agent}")),
        (format!(r#"{{"type":"tend_agent","agent":{agent},"need":"heat"}}"#), format!("Cool agent A{agent}")),
    ];
    let mut ids = Vec::new();
    for (command, summary) in &commands {
        let (code, p) = w.post("/v1/proposals", &format!(r#"{{"command":{command}}}"#)).await;
        assert_eq!(code, StatusCode::CREATED, "{command}: {p}");
        assert_eq!(p["summary"], summary.as_str());
        assert_eq!(&p["command"], &serde_json::from_str::<Value>(command).unwrap());
        let (code, c) = w.post(&format!("/v1/proposals/{}/confirm", p["id"]), "").await;
        assert_eq!(code, StatusCode::OK);
        ids.push(c["command_id"].as_u64().unwrap());
    }
    // The same limits as the core, told in words.
    for (command, error) in [
        (format!(r#"{{"type":"spawn_agent","x":{wx},"y":{wy}}}"#), "there is water at this place"),
        (r#"{"type":"spawn_agent","x":-16777217,"y":3}"#.to_string(), "the place is too far from the start"),
        (r#"{"type":"clear_food","x":3,"y":16777217,"radius":1}"#.to_string(), "the place is too far from the start"),
        (format!(r#"{{"type":"spawn_agent","x":{x},"y":{y},"age_years":101}}"#), "age must be from 0 to 100 years"),
        (r#"{"type":"tend_agent","agent":999,"need":"thirst"}"#.to_string(), "no such living agent"),
        (r#"{"type":"tend_agent","agent":-4,"need":"thirst"}"#.to_string(), "no such living agent"),
        (
            format!(r#"{{"type":"clear_food","x":{x},"y":{y},"radius":17}}"#),
            "the radius must be from 0 to 16 cells (up to 1.2\u{a0}km)",
        ),
    ] {
        let (code, v) = w.post("/v1/proposals", &format!(r#"{{"command":{command}}}"#)).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{command}");
        assert_eq!(v["error"], error, "{command}");
    }
    let joy = format!(r#"{{"command":{{"type":"tend_agent","agent":{agent},"need":"joy"}}}}"#);
    assert_eq!(w.post("/v1/proposals", &joy).await.0, StatusCode::UNPROCESSABLE_ENTITY);

    assert_eq!(w.post("/v1/control", r#"{"action":"step"}"#).await.0, StatusCode::OK);
    let mut texts = Vec::new();
    for id in &ids {
        let e = w.command_result(*id).await;
        assert_eq!(e["kind"], "command_applied", "{e}");
        texts.push(e["text"].as_str().unwrap().to_string());
    }
    assert_eq!(texts[0], format!("command #{} applied, cells: {land}", ids[0]));
    assert_eq!(texts[2], format!("command #{} applied", ids[2]));
    // The new agent is in the frame, the feed and the agent tab.
    let f = w.wait_for("the new agents", |v| v["alive"].as_u64() == Some(alive + 4), "/v1/state").await;
    let newcomer = f["agents"].as_array().unwrap().iter().map(|a| a["id"].as_u64().unwrap()).max().unwrap();
    let (_, a) = w.get(&format!("/v1/agents/{newcomer}")).await;
    assert_eq!((a["alive"].as_bool(), a["x"].as_i64(), a["y"].as_i64()), (Some(true), Some(x), Some(y)));
    assert_eq!(a["generation"], 0);
    assert!(a["recent_events"].as_array().unwrap().iter().any(|e| e["kind"] == "spawned"));
    let (_, tended) = w.get(&format!("/v1/agents/{agent}")).await;
    assert!(tended["thirst"].as_u64().unwrap() < 10_000, "{tended}");
    assert!(tended["hunger"].as_u64().unwrap() < 10_000, "{tended}");
    assert!(tended["energy"].as_u64().unwrap() > 990_000, "{tended}");

    let (root, _guard) = w.finish();
    let report = verify(&root).unwrap();
    assert!(report.ok(), "{:?}", report.problem);
    let opts = Options { durability: Durability::Hour, ..Options::default() };
    let (rt, _) = Runtime::open(&root, BrainV0::new(5, 0), opts).unwrap();
    assert_eq!(rt.world().alive() as u64, alive + 4);
    assert!(rt.world().state().pos.get(EntityId(newcomer)).is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_passport_is_served_with_its_hash() {
    let w = start(BrainV0::new(5, 0), Pace::Speed(60.0), None);
    let (_, world) = w.get("/v1/world").await;
    let (code, m) = w.get("/v1/manifest").await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(m["format"], "genesis.manifest.v1");
    assert_eq!(m["publication_profile"]["id"], "personal");
    assert_eq!(world["manifest_hash"].as_str().unwrap(), hash_hex(&m).unwrap());
    assert_eq!(world["manifest_hash"].as_str().unwrap().len(), 64);
    assert_eq!(world["profile"], serde_json::json!({"id": "personal", "class": "personal", "version": 1}));
    // The very file in the world folder.
    let file: Value = serde_json::from_slice(&std::fs::read(w.root.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(file, m);
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_openapi_document_lists_every_route() {
    let doc: Value = serde_json::from_str(server::OPENAPI).expect("docs/openapi-v1.json is JSON");
    assert!(doc["openapi"].as_str().unwrap().starts_with("3.1."));
    let paths = doc["paths"].as_object().unwrap();
    let routes = server::route_list();
    for (path, method) in &routes {
        let op = &paths.get(*path).unwrap_or_else(|| panic!("{path} is not in openapi-v1.json"))
            [method.as_str().to_lowercase()];
        assert!(op["responses"].is_object(), "{method} {path}");
        assert!(op["summary"].is_string(), "{method} {path}");
    }
    // And nothing that the router does not have.
    for (path, item) in paths {
        let methods = ["get", "post", "put", "delete", "patch", "head", "options", "trace"];
        for method in item.as_object().unwrap().keys().filter(|k| methods.contains(&k.as_str())) {
            let known = routes.iter().any(|(p, m)| p == path && m.as_str().eq_ignore_ascii_case(method));
            assert!(known, "{method} {path} is documented but not routed");
        }
    }
    // Every reference points somewhere.
    fn refs<'a>(v: &'a Value, out: &mut Vec<&'a str>) {
        match v {
            Value::Object(m) => {
                if let Some(Value::String(r)) = m.get("$ref") {
                    out.push(r);
                }
                m.values().for_each(|v| refs(v, out));
            }
            Value::Array(a) => a.iter().for_each(|v| refs(v, out)),
            _ => {}
        }
    }
    let mut all = Vec::new();
    refs(&doc, &mut all);
    assert!(!all.is_empty());
    for r in all {
        let pointer = r.strip_prefix('#').unwrap_or_else(|| panic!("{r} is not local"));
        assert!(doc.pointer(pointer).is_some(), "{r} points nowhere");
    }
    let w = start(BrainV0::new(5, 0), Pace::Speed(60.0), None);
    let (code, served) = w.get("/v1/openapi.json").await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(served, doc);
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_world_tells_its_calendar_climate_and_plants() {
    let w = start(BrainV0::new(5, 0), Pace::Speed(60.0), None);
    let (_, world) = w.get("/v1/world").await;
    let cal = &world["calendar"];
    assert_eq!(cal["start"], serde_json::json!({"calendar_day": 90, "hour": 6, "text": "1 April, year 1, 06:00"}));
    assert_eq!(cal["days_per_year"], 365);
    let months = cal["months"].as_array().unwrap();
    assert_eq!(months.len(), 12);
    assert_eq!(months[3], serde_json::json!({"name": "April", "genitive": "April", "days": 30, "season": "spring"}));
    assert_eq!(months.iter().map(|m| m["days"].as_u64().unwrap()).sum::<u64>(), 365);
    assert_eq!(cal["seasons"][3], serde_json::json!({"id": "winter", "name": "winter", "months": [1, 2, 12]}));
    assert_eq!(world["climate"]["id"], "warm_dry_summer");
    assert_eq!(world["climate"]["name"], "warm, dry summer");
    assert_eq!(world["climate"]["monthly_mean"].as_array().unwrap().len(), 12);
    let plants = world["plants"].as_array().unwrap();
    let catalog = genesis_pack::base();
    assert_eq!(plants.len(), catalog.plants.len());
    for (i, (p, c)) in plants.iter().zip(&catalog.plants).enumerate() {
        assert_eq!(
            (p["index"].as_u64(), p["id"].as_str(), p["name"].as_str()),
            (Some(i as u64), Some(&*c.id), Some(genesis_view::text::en(&c.name)))
        );
        assert_eq!(p["hunger_relief"], c.food.hunger_relief);
    }
    let kinds: Vec<&str> = plants.iter().map(|p| p["kind"].as_str().unwrap()).collect();
    assert!(kinds.contains(&"fruiting") && kinds.contains(&"vegetative") && kinds.contains(&"none"), "{kinds:?}");
    assert_eq!(world["weather_kinds"].as_array().unwrap().len(), 7);
    assert_eq!(world["weather_kinds"][4], serde_json::json!({"id": "snow", "name": "snow"}));
    assert_eq!(
        world["temperature"],
        serde_json::json!({"lapse_per_km": 65, "comfort_low": 150, "comfort_high": 280, "shade_light": 600, "shade_air": 200})
    );
    assert_eq!(world["water"]["wade_depth"], 3);
    assert_eq!(world["stats_max_days"], 730);
    assert_eq!(world["rules_version"], 12);
    // The ground has no edge: its scale and the start instead of a size.
    let map = &world["map"];
    assert_eq!((map["cell_m"].as_u64(), map["chunk"].as_u64(), map["block"].as_u64()), (Some(75), Some(64), Some(8)));
    assert_eq!(map["start"], serde_json::json!({"x": w.shared.start.x, "y": w.shared.start.y}));
    assert_eq!(map["source"], serde_json::json!({"kind": "procedural", "version": 1}));
    assert_eq!(map["fall_drop_dm"], genesis_pack::mvp(5).physiology.fall_drop);
    assert_eq!(map["reveal"], false, "a caller without the key");
    for gone in ["width", "height", "sea_level", "max_elevation", "max_food_cap"] {
        assert!(world.get(gone).is_none(), "{gone}");
    }
    // No patch of the start chunk holds more than the richest patch can.
    let (cx, cy) = (chunk(w.shared.start.x), chunk(w.shared.start.y));
    let (code, _, ground) = w.get_raw(&format!("/v1/map/chunk/{cx}/{cy}")).await;
    assert_eq!(code, StatusCode::OK);
    let cap = ground[16 + 9 * 4096..].iter().max().unwrap();
    assert!(*cap > 0 && u64::from(*cap) <= map["max_food_cap"].as_u64().unwrap(), "{cap} of {}", map["max_food_cap"]);
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn frames_carry_the_date_weather_and_water() {
    let w = start(BrainV0::new(5, 0), Pace::Speed(3650.0), None);
    let f = w.wait_for("ticks", |v| v["tick"].as_u64().unwrap_or(0) > 30, "/v1/state").await;
    let d = &f["date"];
    assert_eq!((d["year"].as_u64(), d["month"].as_u64(), d["day"].as_u64()), (Some(1), Some(4), Some(1)));
    assert_eq!(d["calendar_day"], 90);
    assert_eq!(d["day_of_year"], 91);
    assert_eq!(d["day_of_year"], f["time"]["day"]);
    assert_eq!((&d["season"], &d["season_text"]), (&Value::from("spring"), &Value::from("spring")));
    assert_eq!(d["text"], f["time_text"]);
    assert!(d["text"].as_str().unwrap().starts_with("1 April, year 1, 06:"), "{d}");
    let wx = &f["weather"];
    let (_, world) = w.get("/v1/world").await;
    let kind = world["weather_kinds"].as_array().unwrap().iter().find(|k| k["id"] == wx["kind"]).expect("a known kind");
    assert_eq!(kind["name"], wx["text"]);
    assert!(wx["light"].as_u64().unwrap() <= 1000);
    assert!((-500..=500).contains(&wx["air"].as_i64().unwrap()), "{wx}");
    assert!(wx["raining"].is_boolean() && wx["snowing"].is_boolean() && wx["storm"].is_boolean());
    assert!(!(wx["raining"] == true && wx["snowing"] == true));
    let water = &f["water"];
    assert!(water["drop"].is_u64() && water["frost"] == false && water["version"].as_u64().unwrap() >= 1, "{water}");
    // The agents' needs include cold and heat; none is cold on an April morning.
    assert!(f["agents"].as_array().unwrap().iter().all(|a| a["need"] != "cold"));
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_live_map_follows_the_water_and_the_plants_of_the_world() {
    // 1 September: the ponds are low.
    let w = start_config(dated(243, 12, "warm_dry_summer"), Profile::personal(), BrainV0::new(5, 0), Pace::Max, None);
    let f = w.wait_for("ticks", |v| v["tick"].as_u64().unwrap_or(0) > 10, "/v1/state").await;
    assert!(f["water"]["drop"].as_u64().unwrap() > 0, "late summer lowers the water: {f}");
    let tick = w.pause().await;
    // The ground is handed over once a second: wait for the tick of the pause.
    w.wait_for("the ground of the pause", |v| v["tick"] == tick, "/v1/map/discovered").await;
    let f = w.get("/v1/state").await.1;
    let drop = f["water"]["drop"].as_u64().unwrap() as u8;
    // The 3 × 3 chunks around the start, as the owner sees them.
    let (scx, scy) = (chunk(w.shared.start.x), chunk(w.shared.start.y));
    let list: Vec<String> =
        (scy - 1..=scy + 1).flat_map(|cy| (scx - 1..=scx + 1).map(move |cx| format!("{cx}:{cy}"))).collect();
    let (code, _, bytes) = w.get_owner(&format!("/v1/map/live?chunks={}&reveal=1", list.join(","))).await;
    assert_eq!(code, StatusCode::OK);
    let live = parse_live(&bytes);
    assert_eq!((live.tick, live.chunks.len()), (tick, 9));
    assert_eq!(u64::from(live.water_version), f["water"]["version"].as_u64().unwrap());
    let n = 4096;
    let (mut dried, mut berries, mut wet, mut bare, mut planted) = (0, 0, 0, 0, 0);
    for (cx, cy, planes) in &live.chunks {
        let (code, _, ground) = w.get_owner(&format!("/v1/map/chunk/{cx}/{cy}?reveal=1")).await;
        assert_eq!((code, ground.len()), (StatusCode::OK, 40_976));
        let plane = |k: usize| &ground[16 + 4 * n + k * n..16 + 4 * n + (k + 1) * n];
        let (basin, species, cap) = (plane(0), plane(3), plane(5));
        for i in 0..n {
            assert_eq!(planes[n + i], basin[i].saturating_sub(drop), "depth of patch {i} of {cx}:{cy}");
            assert_eq!(planes[2 * n + i] & 0b101, 0, "no ice and no snow in September");
            // Nobody has fed this world: a patch holds no more than its plant can.
            assert!(planes[i] <= cap[i], "food {} of {} on patch {i} of {cx}:{cy}", planes[i], cap[i]);
            assert!(planes[i] == 0 || basin[i] == 0, "no food under water: patch {i} of {cx}:{cy}");
        }
        dried += (0..n).filter(|i| basin[*i] > 0 && planes[n + *i] == 0).count();
        wet += (0..n).filter(|i| planes[n + *i] > 0).count();
        // Late summer: berries (species 0) are ripe.
        berries += (0..n).filter(|i| species[*i] == 0 && planes[*i] > 0).count();
        bare += species.iter().filter(|s| **s == 255).count();
        planted += species.iter().filter(|s| **s < 10).count();
        assert_eq!(bare + planted, (planted + bare) / n * n, "a plant of the catalog or none");
    }
    assert!(dried > 0 && wet > 0 && berries > 0, "dried {dried}, wet {wet}, berries {berries}");
    assert!(bare > 0 && planted > 0, "plants and bare ground: {planted} and {bare}");
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn proposals_check_the_water_of_today() {
    let w = start_config(
        dated(243, 12, "warm_dry_summer"),
        Profile::personal(),
        BrainV0::new(5, 0),
        Pace::Speed(600.0),
        None,
    );
    w.wait_for("ticks", |v| v["tick"].as_u64().unwrap_or(0) > 2, "/v1/state").await;
    w.pause().await;
    let s = &w.shared;
    let near = || around(s.start.x, s.start.y, 96);
    // A pond patch that is dry today is land; a wet one is not.
    let (dx, dy) = near().find(|(x, y)| matches!(water_at(s, *x, *y), (1.., 0))).expect("a dry pond patch");
    let (wx, wy) = near().find(|(x, y)| water_at(s, *x, *y).1 > 0).expect("a wet patch");
    let spawn = |x: i32, y: i32| format!(r#"{{"command":{{"type":"spawn_agent","x":{x},"y":{y}}}}}"#);
    let (code, v) = w.post("/v1/proposals", &spawn(wx, wy)).await;
    assert_eq!((code, v["error"].as_str()), (StatusCode::UNPROCESSABLE_ENTITY, Some("there is water at this place")));
    let (code, p) = w.post("/v1/proposals", &spawn(dx, dy)).await;
    assert_eq!(code, StatusCode::CREATED, "{p}");
    // Food on the dry pond bed counts it as land.
    let land = around(dx, dy, 1).filter(|(x, y)| water_at(s, *x, *y).1 == 0).count();
    let add = format!(r#"{{"command":{{"type":"add_food","x":{dx},"y":{dy},"radius":1,"units":7}}}}"#);
    let (code, a) = w.post("/v1/proposals", &add).await;
    assert_eq!(code, StatusCode::CREATED, "{a}");
    let cells = if land == 1 { "cell" } else { "cells" };
    let at = place(s, i64::from(dx), i64::from(dy));
    assert_eq!(a["summary"], format!("Add 7 units of food to each of {land} land {cells} around the place: {at}"));
    // Only water all around: nothing to put food on.
    let deep = near().find(|(x, y)| around(*x, *y, 1).all(|(cx, cy)| water_at(s, cx, cy).1 > 0));
    if let Some((x, y)) = deep {
        let body = format!(r#"{{"command":{{"type":"add_food","x":{x},"y":{y},"radius":1,"units":7}}}}"#);
        let (code, v) = w.post("/v1/proposals", &body).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(v["error"], "no land at this place: food exists only on land");
    }
    // The core agrees: the agent is born on the dry pond bed.
    let (_, c) = w.post(&format!("/v1/proposals/{}/confirm", p["id"]), "").await;
    let (_, c2) = w.post(&format!("/v1/proposals/{}/confirm", a["id"]), "").await;
    assert_eq!(w.post("/v1/control", r#"{"action":"step"}"#).await.0, StatusCode::OK);
    for id in [&c["command_id"], &c2["command_id"]] {
        let e = w.command_result(id.as_u64().unwrap()).await;
        assert_eq!(e["kind"], "command_applied", "{e}");
    }
    let (root, _guard) = w.finish();
    assert!(verify(&root).unwrap().ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn stats_give_one_entry_per_day() {
    let w = start(IdleBrain, Pace::Max, Some(3 * TICKS_PER_DAY));
    let v = w.wait_for("three days", |v| v["day"].as_array().is_some_and(|d| d.len() >= 3), "/v1/stats").await;
    let days: Vec<u64> = v["day"].as_array().unwrap().iter().map(|d| d.as_u64().unwrap()).collect();
    assert_eq!(days[..3], [90, 91, 92]);
    assert_eq!((v["first_day"].as_u64(), v["from_day"].as_u64()), (Some(90), Some(90)));
    assert_eq!(v["to_day"], v["last_day"]);
    assert_eq!(v["max_days"], 730);
    let len = days.len();
    for key in ["date_text", "year", "month", "day_of_month", "alive", "births", "critical", "food_operator"] {
        assert_eq!(v[key].as_array().unwrap().len(), len, "{key}");
    }
    for key in ["eaten_operator", "water_cells", "frozen_cells", "snow_cover", "temp_min", "temp_mean", "temp_max"] {
        assert_eq!(v[key].as_array().unwrap().len(), len, "{key}");
    }
    for key in ["rain_mm", "weather", "area", "food_peak", "basin_cells", "food_share", "water_share"] {
        assert_eq!(v[key].as_array().unwrap().len(), len, "{key}");
    }
    for key in ["stored_chunks", "discovered_chunks", "records"] {
        assert_eq!(v[key].as_array().unwrap().len(), len, "{key}");
    }
    // Food and water are those of the census window: the 2 × 2 chunks
    // around the group, named by its north-west chunk.
    let stored = w.shared.live().stats.clone();
    for (i, d) in stored.iter().enumerate() {
        assert_eq!(v["area"][i], serde_json::json!([d.area.cx, d.area.cy]));
        let (food, peak): (u64, u64) = (d.food.iter().sum(), d.food_peak.iter().sum());
        assert_eq!(v["food_peak"][i].as_u64(), Some(peak));
        assert_eq!(v["food_share"][i].as_u64(), Some(food * 1000 / peak));
        let basins = v["basin_cells"][i].as_u64().unwrap();
        assert!(basins > 0 && basins <= 4 * 4096, "{basins}");
        assert_eq!(v["water_share"][i].as_u64(), Some(v["water_cells"][i].as_u64().unwrap() * 1000 / basins));
        assert_eq!(v["discovered_chunks"][i].as_u64(), Some(u64::from(d.discovered_chunks)));
    }
    let (ax, ay) = (v["area"][0][0].as_i64().unwrap(), v["area"][0][1].as_i64().unwrap());
    let (sx, sy) = (i64::from(w.shared.start.x), i64::from(w.shared.start.y));
    assert!(
        (ax * 64..(ax + 2) * 64).contains(&sx) && (ay * 64..(ay + 2) * 64).contains(&sy),
        "the window holds the start"
    );
    assert!(v["discovered_chunks"][0].as_u64().unwrap() >= 1);
    for key in ["hunger", "thirst", "energy", "health", "core_temp"] {
        for part in ["mean", "min", "max"] {
            assert_eq!(v[key][part].as_array().unwrap().len(), len, "{key}.{part}");
        }
    }
    assert_eq!(v["date_text"][0], "1 April, year 1");
    assert_eq!((v["month"][1].as_u64(), v["day_of_month"][1].as_u64()), (Some(4), Some(2)));
    let species = v["species"].as_array().unwrap();
    assert_eq!(species.len(), 10);
    assert_eq!(species[0]["id"], "berry_bush");
    assert_eq!(v["food"].as_array().unwrap().len(), 10);
    assert_eq!(v["eaten"].as_array().unwrap().len(), 10);
    assert!(v["food"].as_array().unwrap().iter().all(|f| f.as_array().unwrap().len() == len));
    // Spring: roots and greens are there, berries are not ripe yet.
    assert_eq!(v["food"][0][0], 0);
    assert!(v["food"][3][0].as_u64().unwrap() > 0 && v["food"][4][0].as_u64().unwrap() > 0);
    // The idle agents die of thirst within the first days.
    let deaths = v["deaths"].as_object().unwrap();
    assert_eq!(deaths.len(), 9);
    let thirst: u64 = deaths["dehydration"].as_array().unwrap().iter().map(|n| n.as_u64().unwrap()).sum();
    let all: u64 = deaths.values().flat_map(|l| l.as_array().unwrap()).map(|n| n.as_u64().unwrap()).sum();
    assert_eq!((thirst, all), (10, 10));
    assert_eq!(v["alive"][len - 1], 0);
    let kinds: Vec<&Value> = v["weather_kinds"].as_array().unwrap().iter().map(|k| &k["id"]).collect();
    assert!(v["weather"].as_array().unwrap().iter().all(|k| kinds.contains(&k)));
    // The eaten counters of the core, day by day.
    let stored = w.shared.live().stats.clone();
    assert_eq!(stored.len(), len);
    for i in 0..10 {
        let sum: u64 = v["eaten"][i].as_array().unwrap().iter().map(|n| n.as_u64().unwrap()).sum();
        assert_eq!(sum, stored[len - 1].eaten[i]);
    }
    // Ranges.
    let (_, one) = w.get("/v1/stats?from_day=91&to_day=91").await;
    assert_eq!(one["day"], serde_json::json!([91]));
    assert_eq!((one["from_day"].as_u64(), one["first_day"].as_u64()), (Some(91), Some(90)));
    assert_eq!(one["eaten"][3][0], v["eaten"][3][1], "a day's eating does not depend on the range");
    let (_, upto) = w.get("/v1/stats?to_day=91").await;
    assert_eq!(upto["day"], serde_json::json!([90, 91]));
    let (_, none) = w.get("/v1/stats?from_day=5000").await;
    assert!(none["day"].as_array().unwrap().is_empty() && none["from_day"].is_null());
    assert_eq!(none["last_day"], v["last_day"]);
    for bad in ["from_day=92&to_day=91", "from_day=abc", "to_day=-1"] {
        assert_eq!(w.get(&format!("/v1/stats?{bad}")).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }
    let (_, guard) = w.finish();

    // After a restart the whole history is there again.
    let w = reopen(guard, IdleBrain, Pace::Speed(1.0));
    let (_, again) = w.get("/v1/stats").await;
    assert_eq!(again["day"], v["day"]);
    assert_eq!(again["eaten"], v["eaten"]);
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_tells_how_warm_it_is_and_what_it_knows() {
    let w = start(BrainV0::new(5, 0), Pace::Speed(3650.0), None);
    w.wait_for("ticks", |v| v["tick"].as_u64().unwrap_or(0) > 120, "/v1/state").await;
    let (_, a) = w.get("/v1/agents/1").await;
    assert_eq!(a["alive"], true);
    let core = a["core_temp"].as_i64().unwrap();
    assert!((350..=400).contains(&core), "{a}");
    assert!(a["felt_temp"].is_i64() && a["wet"].as_u64().unwrap() <= 1000);
    let feels = ["freezing", "cool", "comfortable", "hot", "overheating"];
    assert!(feels.contains(&a["feels"].as_str().unwrap()), "{a}");
    let words = ["freezing", "cool", "comfortable", "hot", "overheating"];
    assert!(words.contains(&a["feels_text"].as_str().unwrap()), "{a}");
    let actions = ["idle", "move", "eat", "drink", "sleep", "rest"];
    assert!(actions.contains(&a["action"].as_str().unwrap()), "{a}");
    assert!(a["action_text"].is_string());
    let m = &a["memory"];
    assert!(m["water_places"].is_u64() && m["water_dried"].is_u64(), "{m}");
    assert!(m["home"].is_null() || m["home"]["x"].is_i64());
    let (_, world) = w.get("/v1/world").await;
    for f in m["foods"].as_array().unwrap() {
        let p = &world["plants"][f["species"].as_u64().unwrap() as usize];
        assert_eq!((&f["id"], &f["name"]), (&p["id"], &p["name"]));
        assert!(f["relief"].as_u64().unwrap() > 0 && f["bites"].as_u64().unwrap() > 0);
    }
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn why_explains_a_death_from_cold() {
    // Mid-January in the harsh climate: the idle agents freeze long before thirst kills them.
    let w = start_config(dated(14, 0, "harsh"), Profile::personal(), IdleBrain, Pace::Max, Some(TICKS_PER_DAY + 60));
    let v = w
        .wait_for("deaths", |v| v["events"].as_array().is_some_and(|l| l.len() == 10), "/v1/events?min_importance=3")
        .await;
    let death = v["events"].as_array().unwrap().iter().find(|e| e["text"].as_str().unwrap().contains("of hypothermia"));
    let death = death.expect("a death from cold").clone();
    let (_, why) = w.get(&format!("/v1/events/{}/why", death["id"])).await;
    assert_eq!(why["chain"][0]["kind"], "need_critical");
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert!(
        facts.iter().any(
            |f| f.starts_with("Air at the moment of death: −") && f.contains("; since the start of the day from −")
        ),
        "{facts:?}"
    );
    assert!(facts.iter().any(|f| f.starts_with("Before death: body +2")), "{facts:?}");
    assert!(facts.iter().any(|f| f.starts_with("Other agents nearby (within 75\u{a0}m): ")), "{facts:?}");
    assert!(facts.iter().any(|f| f.starts_with("Hypothermia lasted ")), "{facts:?}");
    assert!(facts.iter().any(|f| f.starts_with("Age: ")), "{facts:?}");
    let (_, a) = w.get(&format!("/v1/agents/{}", death["agent"])).await;
    assert_eq!(a["death"]["cause"], "hypothermia");
    assert!(a["core_temp"].is_null() && a["feels"].is_null() && a["action"].is_null(), "{a}");
    let (_, world) = w.get("/v1/world").await;
    assert_eq!(world["climate"]["freezes"], true);
    // The day's record counts the deaths from cold.
    let v = w.wait_for("a day", |v| v["day"].as_array().is_some_and(|d| !d.is_empty()), "/v1/stats").await;
    let cold: u64 = v["deaths"]["hypothermia"].as_array().unwrap().iter().map(|n| n.as_u64().unwrap()).sum();
    assert!(cold >= 1, "{}", v["deaths"]);
    assert_eq!(v["first_day"], 14);
    w.finish();
}

impl<B: Brain + Send + 'static> World<B> {
    /// Steps `ticks` on pause and waits for the last frame of the step.
    async fn step(&self, ticks: u64) -> u64 {
        let t0 = self.tick().await;
        let body = format!(r#"{{"action":"step","ticks":{ticks}}}"#);
        assert_eq!(self.post("/v1/control", &body).await.0, StatusCode::OK);
        self.wait_for("the step", |v| v["tick"] == t0 + ticks, "/v1/state").await;
        // The agent tab is published with the frame.
        tokio::time::sleep(Duration::from_millis(100)).await;
        t0 + ticks
    }

    /// Proposes and confirms a command; returns the event that applied or rejected it.
    async fn command(&self, command: &str) -> (Value, Value) {
        let (code, p) = self.post("/v1/proposals", &format!(r#"{{"command":{command}}}"#)).await;
        assert_eq!(code, StatusCode::CREATED, "{command}: {p}");
        let (code, c) = self.post(&format!("/v1/proposals/{}/confirm", p["id"]), "").await;
        assert_eq!(code, StatusCode::OK, "{c}");
        self.step(1).await;
        (p, self.command_result(c["command_id"].as_u64().unwrap()).await)
    }

    async fn refused(&self, command: &str) -> (StatusCode, String) {
        let (code, v) = self.post("/v1/proposals", &format!(r#"{{"command":{command}}}"#)).await;
        (code, v["error"].as_str().unwrap_or_default().to_string())
    }
}

fn frame_agent(frame: &Value, id: u64) -> Value {
    frame["agents"].as_array().unwrap().iter().find(|a| a["id"] == id).cloned().unwrap_or(Value::Null)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_infected_agent_shows_its_illness_everywhere() {
    let w = start(BrainV0::new(5, 0), Pace::Speed(600.0), None);
    let (agent, _, _) = first_agent(&w).await;
    w.pause().await;
    // The brain has met the agent.
    w.step(1).await;
    // The world tells its diseases and life stages.
    let (_, world) = w.get("/v1/world").await;
    let ids: Vec<&str> = world["diseases"].as_array().unwrap().iter().map(|d| d["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["cold", "fever", "gut_infection", "poisoning", "wound_infection"]);
    let cold = &world["diseases"][0];
    assert_eq!(
        (&cold["name"], &cold["kind"], &cold["contagious"]),
        (&"common cold".into(), &"infection".into(), &true.into())
    );
    assert_eq!(cold["via"], serde_json::json!(["contact", "environment"]));
    assert_eq!(cold["immunity_days"], serde_json::json!([60, 120]));
    let poisoning = &world["diseases"][3];
    assert_eq!((&poisoning["kind"], &poisoning["via"]), (&"poisoning".into(), &serde_json::json!(["food"])));
    let catalog = genesis_pack::base();
    let toxic = [catalog.plant_index("toxic_berries").unwrap(), catalog.plant_index("toadstool").unwrap()];
    assert_eq!(poisoning["food"], serde_json::json!(toxic));
    assert_eq!(world["diseases"][4]["via"], serde_json::json!(["wound"]));
    let stages: Vec<(&str, u64)> = world["life_stages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["id"].as_str().unwrap(), s["from_years"].as_u64().unwrap()))
        .collect();
    assert_eq!(stages, [("infant", 0), ("child", 3), ("adolescent", 12), ("adult", 16), ("elder", 45)]);
    assert_eq!(world["life_stages"][4]["name"], "elder");

    // A healthy adult founder.
    let (_, a) = w.get(&format!("/v1/agents/{agent}")).await;
    let years = a["age_years"].as_u64().unwrap();
    assert!((16..=35).contains(&years), "{a}");
    assert_eq!(a["age_days"].as_u64().unwrap() / 365, years);
    assert_eq!((&a["life_stage"], &a["life_stage_text"]), (&"adult".into(), &"adult".into()));
    assert_eq!(a["life_text"], format!("woman, {}", a["age_text"].as_str().unwrap()));
    let c = &a["condition"];
    assert_eq!(c["text"], "healthy");
    assert_eq!(
        (&c["malaise"], &c["pain"], &c["fever"], &c["sick"]),
        (&0.into(), &0.into(), &false.into(), &false.into())
    );
    assert!(c["illnesses"].as_array().unwrap().is_empty() && c["injury"].is_null(), "{c}");
    assert_eq!(frame_agent(&w.get("/v1/state").await.1, agent)["marks"], 0);
    let m = &a["memory"];
    assert!(m["aversions"].is_array() && m["bad_water"].is_array() && m["avoiding"].is_array(), "{m}");

    // What the core refuses, the server refuses in the same words.
    let infect = |d: &str| format!(r#"{{"type":"infect_agent","agent":{agent},"disease":"{d}"}}"#);
    let heal = format!(r#"{{"type":"heal_agent","agent":{agent}}}"#);
    for (command, error) in [
        (infect("plague"), "no such disease"),
        (infect("wound_infection"), "the agent has no wound to become infected"),
        (heal.clone(), "the agent is healthy: nothing to cure"),
        (r#"{"type":"infect_agent","agent":999,"disease":"cold"}"#.to_string(), "no such living agent"),
        (r#"{"type":"heal_agent","agent":-1}"#.to_string(), "no such living agent"),
    ] {
        assert_eq!(w.refused(&command).await, (StatusCode::UNPROCESSABLE_ENTITY, error.to_string()), "{command}");
    }
    for bad in [
        format!(r#"{{"type":"infect_agent","agent":{agent},"disease":3}}"#),
        format!(r#"{{"type":"infect_agent","agent":{agent}}}"#),
        r#"{"type":"heal_agent"}"#.to_string(),
    ] {
        assert_eq!(w.refused(&bad).await.0, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
    }

    // Poisoning: incubation of 1–3 hours.
    let (p, applied) = w.command(&infect("poisoning")).await;
    assert_eq!(p["summary"], format!("Infect agent A{agent}: poisoning"));
    assert_eq!(p["command"], serde_json::from_str::<Value>(&infect("poisoning")).unwrap());
    assert_eq!(applied["kind"], "command_applied", "{applied}");
    let (_, a) = w.get(&format!("/v1/agents/{agent}")).await;
    let ill = &a["condition"]["illnesses"][0];
    assert_eq!(
        (&ill["id"], &ill["name"], &ill["stage"]),
        (&"poisoning".into(), &"poisoning".into(), &"incubating".into())
    );
    assert_eq!(ill["text"], "incubating");
    assert!(ill["onset_tick"].as_u64().unwrap() > applied["tick"].as_u64().unwrap(), "{ill}");
    assert!(ill["severity"].is_null() && ill["fell_ill_event"].is_null() && ill["infectious"] == false, "{ill}");
    assert_eq!(a["condition"]["text"], "infected: poisoning, no symptoms yet");
    assert_eq!(frame_agent(&w.get("/v1/state").await.1, agent)["marks"], 16);
    assert_eq!(w.refused(&infect("poisoning")).await.1, "the agent already has this disease");
    // The disease layer: the agent and how it caught it.
    let (code, layer) = w.get("/v1/layers/disease").await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(layer["days"], 7);
    let infected = layer["infections"].as_array().unwrap().iter().find(|i| i["agent"] == agent).cloned().unwrap();
    assert_eq!((&infected["disease"], &infected["via"]), (&3.into(), &"operator".into()));
    assert!(infected["from"].is_null() && infected["species"].is_null());
    assert_eq!(infected["event"], ill["infected_event"]);
    let entry = layer["agents"].as_array().unwrap().iter().find(|a| a["id"] == agent).cloned().unwrap();
    assert_eq!(
        entry["illnesses"][0],
        serde_json::json!({"disease": 3, "stage": "incubating", "severity": null, "infectious": false})
    );
    assert_eq!(entry["alive"], true);
    for bad in ["days=0", "days=31", "days=abc"] {
        assert_eq!(w.get(&format!("/v1/layers/disease?{bad}")).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }

    // After three hours it is ill: the card, the frame, the track.
    w.step(180).await;
    let (_, a) = w.get(&format!("/v1/agents/{agent}")).await;
    let ill = &a["condition"]["illnesses"][0];
    assert_eq!(ill["stage"], "sick", "{a}");
    let days = ill["days"].as_u64().unwrap();
    assert!((1..=2).contains(&days), "{ill}");
    assert_eq!(ill["text"], format!("ill, day 1 of ~{days}"));
    assert!(ill["severity"].as_u64().unwrap() >= 150 && ill["fell_ill_event"].is_u64(), "{ill}");
    assert_eq!(a["condition"]["text"], "ill: poisoning");
    assert!(a["condition"]["malaise"].as_u64().unwrap() > 0 && a["condition"]["nausea"].as_u64().unwrap() > 0);
    let marks = frame_agent(&w.get("/v1/state").await.1, agent)["marks"].as_u64().unwrap();
    assert_eq!(marks & 1, 1, "sick: {marks}");
    let (_, track) = w.get("/v1/track").await;
    let col = track["agents"].as_array().unwrap().iter().position(|a| *a == agent).unwrap();
    let last = track["frames"].as_array().unwrap().last().unwrap()[col][2].as_u64().unwrap();
    assert_eq!(last & 4, 4, "sick in the track: {last}");
    // The chronicle has its first case.
    let (code, ch) = w.get("/v1/chronicle").await;
    assert_eq!(code, StatusCode::OK);
    let season = &ch["seasons"][0];
    assert_eq!(
        (&season["key"], &season["title"], &season["season"]),
        (&"1-spring".into(), &"Spring, year 1".into(), &"spring".into())
    );
    let first = season["entries"].as_array().unwrap().iter().find(|e| e["kind"] == "first_case").cloned().unwrap();
    assert_eq!(first["text"], format!("First case in the world: poisoning. A{agent} fell ill (by operator command)."));
    assert_eq!(
        (&first["agent"], &first["disease"], &first["event"]),
        (&agent.into(), &3.into(), &ill["fell_ill_event"])
    );
    assert_eq!(first["date_text"], "1 April, year 1");

    // Healing ends it; poisoning leaves no immunity.
    let (p, applied) = w.command(&heal).await;
    assert_eq!(p["summary"], format!("Cure agent A{agent}: poisoning"));
    assert_eq!(applied["kind"], "command_applied");
    let (_, a) = w.get(&format!("/v1/agents/{agent}")).await;
    assert_eq!(a["condition"]["text"], "healthy", "{a}");
    assert!(a["condition"]["immunities"].as_array().unwrap().is_empty());
    // A cold healed in its hidden stage leaves immunity, as a recovery would.
    w.command(&infect("cold")).await;
    let (p, _) = w.command(&heal).await;
    assert_eq!(p["summary"], format!("Cure agent A{agent}: common cold"));
    let (_, a) = w.get(&format!("/v1/agents/{agent}")).await;
    let immune = &a["condition"]["immunities"][0];
    assert_eq!((&immune["id"], &immune["name"]), (&"cold".into(), &"common cold".into()));
    assert!(immune["text"].as_str().unwrap().starts_with("immune until "), "{immune}");
    assert!(immune["until_tick"].as_u64().unwrap() > w.tick().await + 59 * TICKS_PER_DAY / 2, "{immune}");
    assert_eq!(w.refused(&infect("cold")).await.1, "the agent is immune to this disease");

    // The day's record counts it all.
    w.step(TICKS_PER_DAY).await;
    let (_, v) = w.get("/v1/stats").await;
    let len = v["day"].as_array().unwrap().len();
    assert!(len >= 1);
    assert_eq!(v["diseases"], world["diseases"]);
    for key in ["sick", "incubating", "immune", "infections", "recoveries"] {
        let rows = v[key].as_array().unwrap();
        assert_eq!(rows.len(), 5, "{key}");
        assert!(rows.iter().all(|r| r.as_array().unwrap().len() == len), "{key}");
    }
    for key in ["sick_agents", "injured", "injuries", "elders"] {
        assert_eq!(v[key].as_array().unwrap().len(), len, "{key}");
    }
    let sum = |key: &str, d: usize| -> u64 { v[key][d].as_array().unwrap().iter().map(|n| n.as_u64().unwrap()).sum() };
    assert!(sum("infections", 3) >= 1 && sum("recoveries", 3) >= 1, "{}", v["infections"]);
    assert!(sum("infections", 0) >= 1 && sum("recoveries", 0) >= 1, "{}", v["recoveries"]);
    assert!(v["immune"][0].as_array().unwrap().last().unwrap().as_u64().unwrap() >= 1);
    let mean = v["age_days"]["mean"][0].as_u64().unwrap();
    assert!((16 * 365..36 * 365).contains(&mean), "{}", v["age_days"]);
    assert!(v["age_days"]["min"][0].as_u64().unwrap() <= mean && mean <= v["age_days"]["max"][0].as_u64().unwrap());
    assert_eq!(v["elders"][0], 0);
    let (root, _guard) = w.finish();
    assert!(verify(&root).unwrap().ok());
}

/// A catalog in which poisoning kills within the hour.
fn deadly_poison(agents: u32) -> WorldConfig {
    let mut c = genesis_pack::mvp(5);
    c.agent_count = agents;
    let d = c.catalog.disease_index("poisoning").unwrap();
    c.catalog.diseases[usize::from(d)].symptoms.health_loss = 100_000;
    c
}

#[tokio::test(flavor = "multi_thread")]
async fn a_death_from_illness_is_explained_and_chronicled() {
    let dir = tempfile::tempdir().unwrap();
    let opts = Options { durability: Durability::Hour, ..Options::default() };
    let mut rt = Runtime::create(dir.path(), "test", deadly_poison(10), Profile::personal(), IdleBrain, opts).unwrap();
    rt.queue_command(WorldCommand::InfectAgent { agent: EntityId(1), disease: 3 });
    let w = serve(dir, rt, Pace::Max, Some(2 * TICKS_PER_DAY));
    let died = |v: &Value| v["events"].as_array().is_some_and(|l| l.iter().any(|e| e["agent"] == 1));
    let v = w.wait_for("the poisoned agent's death", died, "/v1/events?min_importance=3").await;
    let death = v["events"].as_array().unwrap().iter().find(|e| e["agent"] == 1).unwrap().clone();
    assert!(death["text"].as_str().unwrap().starts_with("A1 died of disease at the age of "), "{death}");
    let (_, why) = w.get(&format!("/v1/events/{}/why", death["id"])).await;
    let chain: Vec<&str> = why["chain"].as_array().unwrap().iter().map(|e| e["kind"].as_str().unwrap()).collect();
    assert_eq!(chain, ["fell_ill", "infected"], "{why}");
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert!(
        facts
            .iter()
            .any(|f| f.starts_with("Disease: poisoning, severity ") && f.contains("; fell ill 1 April, year 1, ")),
        "{facts:?}"
    );
    assert!(facts.contains(&"Infected 1 April, year 1, 06:00: by operator command."), "{facts:?}");
    assert!(facts.iter().any(|f| f.starts_with("Never ate")), "{facts:?}");
    assert!(facts.last().unwrap().starts_with("Age: "), "{facts:?}");
    let (_, a) = w.get("/v1/agents/1").await;
    assert_eq!((&a["death"]["cause"], &a["alive"]), (&"illness".into(), &false.into()));
    assert!(a["condition"].is_null(), "{a}");
    assert_eq!(a["life_stage"], "adult");
    assert!(a["life_text"].as_str().unwrap().starts_with("woman, "), "{a}");
    // The chronicle names the disease and the age.
    // Both day records are in, so the chronicle is complete: the first case,
    // ten deaths (thirst kills the idle agents on the second day), the last
    // of the first agents, an empty world, and the famine of that day:
    // three of the nine were critically hungry before thirst killed them,
    // which the record of the day tells at its end.
    w.wait_for("two days", |v| v["day"].as_array().is_some_and(|d| d.len() >= 2), "/v1/stats").await;
    let (_, v) = w.get("/v1/chronicle").await;
    assert_eq!(v["total"], 14, "{v}");
    let entries: Vec<&Value> =
        v["seasons"].as_array().unwrap().iter().flat_map(|s| s["entries"].as_array().unwrap()).collect();
    let years = a["age_years"].as_u64().unwrap();
    let word = if years == 1 { "year" } else { "years" };
    let entry = entries.iter().find(|e| e["kind"] == "death" && e["agent"] == 1).unwrap();
    assert_eq!(entry["text"], format!("A1 died of disease (poisoning) at the age of {years} {word}."));
    assert_eq!(entry["event"], death["id"]);
    // Newest first, and paged by `before`.
    let ids: Vec<u64> = entries.iter().map(|e| e["id"].as_u64().unwrap()).collect();
    assert!(ids.windows(2).all(|p| p[0] > p[1]), "{ids:?}");
    assert!(entries.iter().filter(|e| e["kind"] == "death").count() == 10);
    assert_eq!(
        (entries[0]["kind"].as_str(), entries[1]["kind"].as_str(), entries[2]["kind"].as_str()),
        (Some("famine_start"), Some("extinct"), Some("last_founder_died"))
    );
    let (_, page) = w.get("/v1/chronicle?limit=3").await;
    let first: Vec<u64> =
        page["seasons"][0]["entries"].as_array().unwrap().iter().map(|e| e["id"].as_u64().unwrap()).collect();
    assert_eq!(first, ids[..3]);
    assert_eq!(page["next_before"], ids[2]);
    let (_, rest) = w.get(&format!("/v1/chronicle?before={}&limit=200", ids[2])).await;
    let more: Vec<u64> =
        rest["seasons"][0]["entries"].as_array().unwrap().iter().map(|e| e["id"].as_u64().unwrap()).collect();
    assert_eq!(more, ids[3..]);
    assert!(rest["next_before"].is_null());
    for bad in ["limit=0", "limit=201", "before=abc"] {
        assert_eq!(w.get(&format!("/v1/chronicle?{bad}")).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }
    // The day's record counts the death by its cause.
    let v = w.wait_for("a day", |v| v["day"].as_array().is_some_and(|d| !d.is_empty()), "/v1/stats").await;
    let ill: u64 = v["deaths"]["illness"].as_array().unwrap().iter().map(|n| n.as_u64().unwrap()).sum();
    assert_eq!(ill, 1);
    let (_, guard) = w.finish();

    // After a restart the chronicle is read back from the logs.
    let w = reopen(guard, IdleBrain, Pace::Speed(1.0));
    let (_, again) = w.get("/v1/chronicle").await;
    assert_eq!(again["seasons"], one_spring(&entries));
    let (_, why) = w.get(&format!("/v1/events/{}/why", death["id"])).await;
    assert_eq!(why["chain"][0]["kind"], "fell_ill");
    w.finish();
}

/// «Why?» on the end of an epidemic in the chronicle still answers when
/// the recovery it points to is long gone from the event feed.
#[tokio::test(flavor = "multi_thread")]
async fn an_epidemic_end_is_explained_after_the_feed_moved_on() {
    let mut c = genesis_pack::mvp(5);
    for d in &mut c.catalog.diseases {
        d.introduction_ppm = 0;
    }
    let cold = c.catalog.disease_index("cold").unwrap();
    let d = &mut c.catalog.diseases[usize::from(cold)];
    (d.contact_ppm, d.incubation_hours, d.infectious_before_hours, d.sick_days) = (1, (1, 1), 0, (1, 1));
    let dir = tempfile::tempdir().unwrap();
    // Logs on disk once an hour, as in the other served worlds: once a tick
    // means about 2600 flushes, which alone take over 30 s on Windows.
    let opts = Options { durability: Durability::Hour, ..Options::default() };
    let mut rt = Runtime::create(dir.path(), "test", c, Profile::personal(), FlipBrain, opts).unwrap();
    for a in 1..=3 {
        rt.queue_command(WorldCommand::InfectAgent { agent: EntityId(a), disease: cold });
    }
    let end = TICKS_PER_DAY + 3 * 60 + 1000;
    let w = serve(dir, rt, Pace::Max, Some(end));
    w.wait_for("the end of the run", |v| v["tick"] == end, "/v1/state").await;
    let (_, v) = w.get("/v1/chronicle?limit=200").await;
    let entries: Vec<&Value> =
        v["seasons"].as_array().unwrap().iter().flat_map(|s| s["entries"].as_array().unwrap()).collect();
    let over = entries.iter().find(|e| e["kind"] == "epidemic_end").expect("the epidemic ended");
    let id = over["event"].as_u64().unwrap();
    assert!(w.shared.live().events.front().is_some_and(|e| e.id > id), "the feed still holds the recovery");
    let (code, why) = w.get(&format!("/v1/events/{id}/why")).await;
    assert_eq!(code, StatusCode::OK, "{why}");
    assert_eq!(why["event"]["kind"], "recovered");
    assert_eq!(why["chain"][0]["kind"], "fell_ill");
    let (_, guard) = w.finish();

    // After a restart too.
    let w = reopen(guard, FlipBrain, Pace::Speed(1.0));
    let (code, why) = w.get(&format!("/v1/events/{id}/why")).await;
    assert_eq!(code, StatusCode::OK, "{why}");
    w.finish();
}

/// The chronicle as one season holding `entries`, for comparing after a restart.
fn one_spring(entries: &[&Value]) -> Value {
    serde_json::json!([{
        "key": "1-spring",
        "year": 1,
        "season": "spring",
        "title": "Spring, year 1",
        "entries": entries,
    }])
}

#[tokio::test(flavor = "multi_thread")]
async fn a_death_of_old_age_is_explained() {
    let mut config = genesis_pack::mvp(5);
    config.agent_count = 60;
    config.physiology.founder_age = (110, 110);
    let w = start_config(config, Profile::personal(), IdleBrain, Pace::Max, Some(3 * TICKS_PER_DAY));
    let old = |v: &Value| {
        v["events"].as_array().is_some_and(|l| l.iter().any(|e| e["text"].as_str().unwrap().contains("of old age")))
    };
    let v = w.wait_for("a death of old age", old, "/v1/events?min_importance=3").await;
    let death = v["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["text"].as_str().unwrap().contains("of old age"))
        .unwrap()
        .clone();
    assert!(death["text"].as_str().unwrap().ends_with("of old age at the age of 110 years"), "{death}");
    let (_, why) = w.get(&format!("/v1/events/{}/why", death["id"])).await;
    assert!(why["chain"].as_array().unwrap().is_empty(), "{why}");
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert_eq!(
        facts,
        [
            "Death of old age: from 45 years the chance of dying grows every year.",
            "At 110 years the chance of dying of old age is over 99\u{a0}% a year.",
            "Most health possible at this age: 50\u{a0}%.",
            "Age: 110 years.",
        ]
    );
    let (_, a) = w.get(&format!("/v1/agents/{}", death["agent"])).await;
    assert_eq!(
        (&a["death"]["cause"], &a["life_stage"], &a["age_years"]),
        (&"old_age".into(), &"elder".into(), &110.into())
    );
    let elder = if a["sex"] == "female" { "elderly woman, 110 years" } else { "elderly man, 110 years" };
    assert_eq!(a["life_text"], elder);
    let v = w.wait_for("a day", |v| v["day"].as_array().is_some_and(|d| !d.is_empty()), "/v1/stats").await;
    assert_eq!(v["elders"][0], v["alive"][0]);
    assert_eq!(v["age_days"]["min"][0].as_u64().unwrap() / 365, 110);
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_injury_shows_on_the_card_and_can_be_healed() {
    // Every step down in less than full light injures.
    let mut config = genesis_pack::mvp(5);
    config.physiology.fall_chance = 1000;
    config.physiology.fall_drop = 1;
    config.physiology.fall_light = 1000;
    config.physiology.fall_energy = genesis_core::NEED_MAX;
    let w = start_config(config, Profile::personal(), BrainV0::new(5, 0), Pace::Speed(600.0), None);
    let hurt =
        |v: &Value| v["agents"].as_array().is_some_and(|l| l.iter().any(|a| a["marks"].as_u64().unwrap_or(0) & 4 != 0));
    w.wait_for("an injury", hurt, "/v1/state").await;
    w.pause().await;
    let (_, f) = w.get("/v1/state").await;
    let a = f["agents"].as_array().unwrap().iter().find(|a| a["marks"].as_u64().unwrap() & 4 != 0).unwrap().clone();
    let agent = a["id"].as_u64().unwrap();
    assert_eq!(a["marks"].as_u64().unwrap() & 2, 2, "an injured agent looks ill: {a}");
    let (_, d) = w.get(&format!("/v1/agents/{agent}")).await;
    let injury = &d["condition"]["injury"];
    assert!(injury["severity_now"].as_u64().unwrap() <= injury["severity"].as_u64().unwrap(), "{injury}");
    assert!(injury["heals_tick"].as_u64().unwrap() > f["tick"].as_u64().unwrap() && injury["infected"] == false);
    let text = injury["text"].as_str().unwrap();
    let days = injury["days_left"].as_u64().unwrap();
    if days == 0 {
        assert_eq!(text, "wound, will heal soon");
    } else {
        assert!(text.starts_with("wound, will heal in about ") && text.contains(&days.to_string()), "{text}");
    }
    assert!(d["condition"]["pain"].as_u64().unwrap() > 0 && d["condition"]["looks_ill"] == true, "{d}");
    assert!(d["condition"]["text"].as_str().unwrap().ends_with("injured"), "{d}");
    // A wound can be infected on purpose, and healed with its infection.
    let infect = format!(r#"{{"type":"infect_agent","agent":{agent},"disease":"wound_infection"}}"#);
    let (p, applied) = w.command(&infect).await;
    assert_eq!(p["summary"], format!("Infect agent A{agent}: wound infection"));
    assert_eq!(applied["kind"], "command_applied", "{applied}");
    let (_, d) = w.get(&format!("/v1/agents/{agent}")).await;
    assert_eq!(d["condition"]["illnesses"][0]["id"], "wound_infection", "{d}");
    assert_eq!(d["condition"]["injury"]["infected"], true);
    // Still hidden: the wound is not inflamed yet.
    assert_eq!(d["condition"]["illnesses"][0]["stage"], "incubating", "{d}");
    assert!(d["condition"]["injury"]["text"].as_str().unwrap().starts_with("the wound is infected, "), "{d}");
    let (p, _) = w.command(&format!(r#"{{"type":"heal_agent","agent":{agent}}}"#)).await;
    assert_eq!(p["summary"], format!("Cure agent A{agent}: wound infection, wound"));
    let (_, d) = w.get(&format!("/v1/agents/{agent}")).await;
    assert!(d["condition"]["injury"].is_null() && d["condition"]["illnesses"].as_array().unwrap().is_empty(), "{d}");
    let (root, _guard) = w.finish();
    assert!(verify(&root).unwrap().ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_public_world_may_heal_but_not_infect() {
    let w = start_with(Profile::public(), BrainV0::new(5, 0), Pace::Speed(600.0), None);
    let (agent, _, _) = first_agent(&w).await;
    let infect = format!(r#"{{"command":{{"type":"infect_agent","agent":{agent},"disease":"cold"}}}}"#);
    let (code, v) = w.post("/v1/proposals", &infect).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    assert_eq!(v["type"], "disabled-by-publication-profile");
    assert_eq!(v["error"], "publication profile «public» does not allow the command «infect an agent»");
    assert_eq!(w.post_as(None, "/v1/proposals", &infect).await.0, StatusCode::UNAUTHORIZED);
    // Healing is allowed: the answer is about the agent, not the profile.
    let heal = format!(r#"{{"command":{{"type":"heal_agent","agent":{agent}}}}}"#);
    let (code, v) = w.post("/v1/proposals", &heal).await;
    assert_eq!(
        (code, v["error"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some("the agent is healthy: nothing to cure"))
    );
    w.finish();
}

#[test]
fn the_card_tells_each_stage_in_words() {
    use genesis_core::{Calendar, CalendarStart, EventId, Health, Illness, Injury, Stage};
    let catalog = genesis_pack::base();
    let cal = Calendar::new(CalendarStart { day_of_year: 90, hour: 6 });
    let d = |id: &str| catalog.disease_index(id).unwrap();
    let t = 10 * TICKS_PER_DAY;
    let mut h = Health::default();
    let ill = |disease, stage| Illness { disease, stage, infected: EventId(5), fell_ill: Some(EventId(6)) };
    h.illnesses = vec![
        ill(d("cold"), Stage::Incubating { infectious_at: t - 10, onset_at: t + 600, dose: 1 }),
        ill(d("fever"), Stage::Sick { since: t - 2 * TICKS_PER_DAY - 5, until: t + 5 * TICKS_PER_DAY, severity: 456 }),
        ill(d("gut_infection"), Stage::Immune { until: 30 * TICKS_PER_DAY }),
        ill(d("wound_infection"), Stage::Sick { since: t - 30, until: Tick::MAX, severity: 300 }),
    ];
    h.injury = Some(Injury {
        severity: 600,
        since: t - TICKS_PER_DAY,
        heals_at: t + 5 * TICKS_PER_DAY + 100,
        infected: true,
        walked: 0,
        event: EventId(4),
    });
    let c = live::condition_out(&h, &catalog, &cal, t);
    let texts: Vec<&str> = c.illnesses.iter().map(|i| i.text.as_str()).collect();
    assert_eq!(texts, ["incubating, already infectious", "ill, day 3 of ~8", "ill, day 1; ends when the wound heals"]);
    assert_eq!(c.illnesses[1].severity, Some(456));
    assert_eq!(c.illnesses[2].until_tick, None);
    assert_eq!(c.immunities[0].text, "immune until 1 May, year 1");
    let injury = c.injury.as_ref().unwrap();
    assert_eq!(injury.text, "the wound is inflamed, will heal in about 5 days");
    assert_eq!(injury.days_left, 5);
    // While the wound infection is hidden, the wound is not inflamed yet.
    let mut hidden = h.clone();
    let wound = hidden.illnesses.iter_mut().find(|i| i.disease == d("wound_infection")).unwrap();
    wound.stage = Stage::Incubating { infectious_at: Tick::MAX, onset_at: t + 60, dose: 1 };
    let text = live::condition_out(&hidden, &catalog, &cal, t).injury.unwrap().text;
    assert_eq!(text, "the wound is infected, will heal in about 5 days");
    assert_eq!(c.text, "ill: fever, wound infection; infected: common cold, no symptoms yet; injured");
    assert!(c.sick && c.looks_ill && c.infectious && c.fever && c.pain > 0);
    let marks = live::marks(&h, &catalog, t);
    assert_eq!(marks, 1 | 2 | 4 | 8 | 16);
}

#[test]
fn aversions_name_what_made_the_agent_sick() {
    use genesis_brain::{BadWater, FoodAversion, MemorySummary};
    use genesis_core::{Calendar, CalendarStart, Event, EventId, EventKind, Transmission};
    let catalog = genesis_pack::base();
    let cal = Calendar::new(CalendarStart { day_of_year: 90, hour: 6 });
    let mut history = genesis_view::history::History::new(catalog.clone(), cal, Pos { x: 0, y: 0 });
    let berries = catalog.plant_index("toxic_berries").unwrap();
    let mushroom = catalog.plant_index("mushroom").unwrap();
    let poisoning = catalog.disease_index("poisoning").unwrap();
    let t = 2 * TICKS_PER_DAY;
    let event = |id, tick, kind, cause: Option<u64>| Event {
        id: EventId(id),
        tick,
        agent: Some(EntityId(3)),
        kind,
        cause: cause.map(EventId),
    };
    history.feed(
        &[
            event(
                1,
                t - 120,
                EventKind::Infected { disease: poisoning, via: Transmission::Food { species: berries } },
                None,
            ),
            event(2, t, EventKind::FellIll { disease: poisoning, severity: 300 }, Some(1)),
        ],
        &[],
    );
    let summary = MemorySummary {
        water_places: 1,
        food_places: 2,
        home: None,
        water_dried: 0,
        camp: None,
        foods: vec![],
        aversions: vec![
            FoodAversion { species: berries, since: t + 1, until: t + 180 * TICKS_PER_DAY, meals: 4, sick: 2 },
            FoodAversion {
                species: mushroom,
                since: 20 * TICKS_PER_DAY,
                until: 200 * TICKS_PER_DAY,
                meals: 2,
                sick: 1,
            },
        ],
        bad_water: vec![BadWater { x: 12, y: 40, since: t + 1, until: t + 180 * TICKS_PER_DAY }],
        avoiding: vec![EntityId(7)],
        partners: vec![],
        kin: vec![],
        care: None,
        attached_to: None,
    };
    let plants = live::plants_out(&catalog);
    let m = live::memory_out(&plants, &catalog, &cal, &history, 3, summary, &|_| None);
    assert_eq!(m.aversions[0].text, "refuses poisonous berries: after poisoning 3 April, year 1");
    assert_eq!(m.aversions[0].illness.as_deref(), Some("poisoning"));
    assert_eq!((m.aversions[0].meals, m.aversions[0].sick), (4, 2));
    assert_eq!(m.aversions[1].text, "refuses edible mushrooms: after it felt sick 21 April, year 1");
    assert_eq!(m.aversions[1].illness, None);
    assert_eq!(
        m.bad_water[0].text,
        "avoids drinking at one place (900\u{a0}m east, 3.0\u{a0}km south of the start): after poisoning 3 April, year 1"
    );
    assert_eq!(m.avoiding, [7]);
    // The camp of brain v16 is told from the start too, never by coordinates.
    let camp = live::camp_from(28, -12, 12, 3, None, Pos { x: 0, y: 0 });
    assert_eq!(
        camp.text,
        "camp: 2.1\u{a0}km east, 900\u{a0}m north of the start; nights there: 12; hungry nights of the last 30: 3"
    );
    assert_eq!((camp.x, camp.y, camp.nights, camp.lean_nights), (28, -12, 12, 3));
    let alone = live::camp_from(0, 0, 1, 0, Some("alone and looking for its own"), Pos { x: 0, y: 0 });
    assert_eq!(
        alone.text,
        "camp: at the start; nights there: 1; hungry nights of the last 30: 0; alone and looking for its own"
    );
}

#[test]
fn partners_kin_and_care_are_told_in_words() {
    use genesis_brain::{CareKind, CareNow, KinCue, KinMemory, MemorySummary, PartnerPreference};
    use genesis_core::{Calendar, CalendarStart, Sex};
    let catalog = genesis_pack::base();
    let cal = Calendar::new(CalendarStart { day_of_year: 90, hour: 6 });
    let history = genesis_view::history::History::new(catalog.clone(), cal, Pos { x: 0, y: 0 });
    let summary = MemorySummary {
        water_places: 0,
        food_places: 0,
        home: None,
        water_dried: 0,
        camp: None,
        foods: vec![],
        aversions: vec![],
        bad_water: vec![],
        avoiding: vec![],
        partners: vec![
            PartnerPreference {
                agent: EntityId(7),
                appeal: 260,
                familiar_hours: 121,
                mated: 12,
                looked_ill: false,
                reared_together: false,
            },
            PartnerPreference {
                agent: EntityId(9),
                appeal: 60,
                familiar_hours: 0,
                mated: 0,
                looked_ill: true,
                reared_together: true,
            },
        ],
        kin: vec![
            KinMemory { agent: EntityId(14), cues: vec![KinCue::Nursed, KinCue::Carried], since: 10, with: None },
            KinMemory { agent: EntityId(15), cues: vec![KinCue::MateInfant], since: 20, with: Some(EntityId(7)) },
            KinMemory { agent: EntityId(2), cues: vec![KinCue::NursedMe, KinCue::CarriedMe], since: 0, with: None },
        ],
        care: Some(CareNow { kind: CareKind::Waiting, agent: EntityId(14) }),
        attached_to: Some(EntityId(2)),
    };
    let sex_of = |id: u64| Some(if [3, 2, 9].contains(&id) { Sex::Female } else { Sex::Male });
    let plants = live::plants_out(&catalog);
    let m = live::memory_out(&plants, &catalog, &cal, &history, 3, summary, &sex_of);
    assert_eq!(m.partners[0].text, "A7 — near for 121 hours, mated 12 times");
    assert_eq!(m.partners[1].text, "A9 — looked ill lately, grew up together");
    assert_eq!(m.kin[0].cues, ["nursed", "carried"]);
    assert_eq!(m.kin[0].text, "breastfed A14; carried A14");
    assert_eq!(m.kin[1].text, "first saw A15 as an infant with A7, with whom it had mated");
    assert_eq!(m.kin[2].text, "A2 breastfed her; A2 carried her");
    let care = m.care.unwrap();
    assert_eq!((care.kind, care.agent, care.text.as_str()), ("waiting", 14, "waits for A14 to catch up"));
    assert_eq!(m.attached_to, Some(2));
}

/// Adults mate with an adjacent adult of the other sex; everyone else idles.
struct PairBrain;

impl Brain for PairBrain {
    fn describe(&self) -> BrainInfo {
        BrainInfo { name: "test.pair".into(), version: 1, deterministic: true }
    }
    fn decide_batch(&mut self, _: Tick, obs: &[Observation]) -> Vec<Decision> {
        use genesis_core::LifeStage;
        let adult = |s: LifeStage| matches!(s, LifeStage::Adult | LifeStage::Elder);
        obs.iter()
            .map(|o| {
                let partner = o.others.iter().find(|a| {
                    a.sex != o.sex && adult(a.life_stage) && a.dx.abs() <= 1 && a.dy.abs() <= 1 && !a.carried
                });
                // A mother nurses the child she holds, so the nursing list does
                // not depend on how many days pass before the test pauses.
                let action = match (o.carrying, partner) {
                    (Some(child), _) => Action::Nurse(child),
                    (None, Some(p)) if adult(o.life_stage) => Action::Mate(p.id),
                    _ => Action::Idle,
                };
                Decision { agent: o.agent, action }
            })
            .collect()
    }
    fn checkpoint(&self) -> Vec<u8> {
        Vec::new()
    }
    fn restore(&mut self, _: &[u8]) -> Result<(), BrainError> {
        Ok(())
    }
}

/// The founder pair with bodies that need nothing, no diseases, a sure
/// conception and a pregnancy of 30 days.
fn fertile_pair(twins: bool, mother_dies: bool) -> WorldConfig {
    use genesis_core::{GeneEffect, Preset};
    let mut c = genesis_pack::mvp(5).with_preset(Preset::Pair);
    let p = &mut c.physiology;
    p.hunger_per_tick = 0;
    p.thirst_per_tick = 0;
    p.energy_awake_per_tick = 0;
    p.energy_rest_per_tick = 0;
    p.hunger_per_cold = 0;
    p.thirst_per_heat = 0;
    for d in &mut c.catalog.diseases {
        d.introduction_ppm = 0;
    }
    // Since hormones (#66, rules v9) a woman conceives only on a fertile
    // day of her cycle. The shortest cycle (8 + 6 days, ovulation on day 7)
    // and a certain conception on each fertile day: with seed 5 the woman
    // conceives on day 2 of the world (day 5 before the cycle drew its own
    // random stream 17, when matter, #36, took 16).
    let e = &mut c.physiology.endocrine;
    (e.follicular_days, e.follicular_spread, e.luteal_days, e.conception_scale) = (8, 0, 6, 10_000);
    let l = &mut c.catalog.life;
    l.miscarriage_ppm = 0;
    l.maternal_death = if mother_dies { 1000 } else { 0 };
    l.twins = if twins { 1000 } else { 0 };
    for g in &mut l.genes {
        if g.effect == GeneEffect::Fertility {
            g.strength = 0;
        }
    }
    l.gestation_days = 30;
    l.gestation_spread = 0;
    l.pregnancy_felt_days = 5;
    l.pregnancy_noticed_days = 10;
    l.pregnancy_visible_days = 20;
    c
}

fn kinds(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|e| e["kind"].as_str().unwrap().to_string()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_birth_shows_in_the_card_story_tree_and_chronicle() {
    let w =
        start_config(fertile_pair(false, false), Profile::personal(), PairBrain, Pace::Max, Some(14 * TICKS_PER_DAY));
    // Conceived on day 2 (see `fertile_pair`): day 12 of the pregnancy.
    w.wait_for("14 days", |v| v["tick"] == 14 * TICKS_PER_DAY, "/v1/state").await;
    let (_, frame) = w.get("/v1/state").await;
    let agents = frame["agents"].as_array().unwrap().clone();
    let mother = agents.iter().find(|a| a["sex"] == "female").unwrap()["id"].as_u64().unwrap();
    let father = agents.iter().find(|a| a["sex"] == "male").unwrap()["id"].as_u64().unwrap();
    let m = frame_agent(&frame, mother);
    assert_eq!(
        (m["pregnant"].as_bool(), m["stage"].as_str(), m["size"].as_u64()),
        (Some(true), Some("adult"), Some(1000))
    );
    assert!(m["carried_by"].is_null() && m["mother"].is_null());
    assert_eq!(frame_agent(&frame, father)["pregnant"], false);
    // Day 12 of the pregnancy: others do not see it yet (they do from day 20); founders are adults.
    assert_eq!(m["pregnancy_visible"], false);
    assert!(m["age_days"].as_u64().unwrap() >= 16 * 365, "{m}");
    // Pregnant: the observer knows from the start, she feels it from day 5,
    // others see it from day 20.
    let (_, card) = w.get(&format!("/v1/agents/{mother}")).await;
    assert_eq!(card["sex"], "female");
    assert!(card["life_text"].as_str().unwrap().starts_with("woman, "), "{}", card["life_text"]);
    let p = &card["reproduction"]["pregnancy"];
    let due = p["due_tick"].as_u64().unwrap();
    let day = p["day"].as_u64().unwrap();
    assert!((10..=12).contains(&day), "{day}");
    assert_eq!(
        (p["father"].as_u64(), p["felt"].as_bool(), p["visible"].as_bool()),
        (Some(father), Some(true), Some(false))
    );
    assert_eq!(p["text"], format!("pregnant, {day} days; not yet visible to others"));
    assert_eq!(card["reproduction"]["texts"][0], p["text"]);
    let fam = &card["family"];
    assert_eq!((fam["generation"].as_u64(), fam["founder"].as_bool()), (Some(0), Some(true)));
    assert_eq!(fam["generation_text"], "generation 0, one of the founders");
    assert_eq!(fam["partners"][0]["agent"].as_u64(), Some(father));
    assert!(fam["partners"][0]["mated"].as_u64().unwrap() >= 1);
    assert_eq!(fam["partners"][0]["relation"], "partner");
    assert!(fam["mother"].is_null() && fam["children"].as_array().unwrap().is_empty());
    let (_, ev) = w.get("/v1/events?min_importance=1&limit=1000").await;
    let noticed = ev["events"].as_array().unwrap().iter().find(|e| e["kind"] == "pregnancy_noticed").unwrap().clone();
    assert_eq!(noticed["agent"].as_u64(), Some(mother));
    let mated = ev["events"].as_array().unwrap().iter().find(|e| e["kind"] == "mated").unwrap().clone();
    assert_eq!(mated["related"].as_array().unwrap().len(), 1);
    let (_, guard) = w.finish();

    // After a restart the pairing is still known; the birth comes on day 30 of the pregnancy.
    // The world stops an hour after it, so the checks below do not depend on
    // how fast the test could pause a world running at full speed.
    let w = reopen_until(guard, PairBrain, Pace::Max, Some(due + 60));
    let ev = w
        .wait_for(
            "a birth",
            |v| v["events"].as_array().is_some_and(|l| l.iter().any(|e| e["kind"] == "born")),
            "/v1/events?min_importance=3",
        )
        .await;
    w.wait_for("the stop an hour after the birth", |v| v["tick"].as_u64() == Some(due + 60), "/v1/state").await;
    let born = ev["events"].as_array().unwrap().iter().find(|e| e["kind"] == "born").unwrap().clone();
    let child = born["agent"].as_u64().unwrap();
    assert_eq!(born["related"], serde_json::json!([mother, father]));
    let (_, frame) = w.get("/v1/state").await;
    let c = frame_agent(&frame, child);
    assert_eq!(
        (c["stage"].as_str(), c["mother"].as_u64(), c["pregnant"].as_bool()),
        (Some("infant"), Some(mother), Some(false))
    );
    assert!(c["size"].as_u64().unwrap() < 300, "{}", c["size"]);
    assert!(c["age_days"].as_u64().unwrap() < 30, "{c}");
    assert_eq!(c["pregnancy_visible"], false);
    // A newborn's full health is about a fifth of an adult's: the page
    // shows it against `health_max`, not against 1 000 000.
    let max = c["health_max"].as_u64().unwrap();
    assert!((150_000..=250_000).contains(&max), "{c}");
    assert!(c["health"].as_u64().unwrap() <= max, "{c}");
    assert_eq!(frame_agent(&frame, mother)["health_max"].as_u64(), Some(1_000_000));
    let csex = c["sex"].as_str().unwrap().to_string();
    let girl = csex == "female";
    // Born carried by the mother; she nurses it.
    assert_eq!(c["carried_by"].as_u64(), Some(mother), "{c}");
    assert_eq!(frame_agent(&frame, mother)["carrying"].as_u64(), Some(child));
    let (_, card) = w.get(&format!("/v1/agents/{mother}")).await;
    let r = &card["reproduction"];
    assert!(r["pregnancy"].is_null());
    assert_eq!((r["lactating"].as_bool(), r["births"].as_u64()), (Some(true), Some(1)));
    assert_eq!(r["nursing"], serde_json::json!([child]));
    let texts: Vec<&str> = r["texts"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
    assert!(texts.contains(&format!("breastfeeds A{child}").as_str()), "{texts:?}");
    assert!(texts.contains(&format!("carries A{child}").as_str()), "{texts:?}");
    let fam = &card["family"];
    assert_eq!(fam["children"][0]["agent"].as_u64(), Some(child));
    assert_eq!(fam["children"][0]["relation"], if girl { "daughter" } else { "son" });
    assert_eq!(fam["partners"][0]["children"], 1);
    assert_eq!((fam["descendants"].as_u64(), fam["living_descendants"].as_u64()), (Some(1), Some(1)));
    // The birth is in the mother's and the father's events too.
    for parent in [mother, father] {
        let (_, card) = w.get(&format!("/v1/agents/{parent}")).await;
        assert!(card["recent_events"].as_array().unwrap().iter().any(|e| e["kind"] == "born"), "{parent}");
    }
    let (_, card) = w.get(&format!("/v1/agents/{child}")).await;
    assert_eq!(card["life_text"], if girl { "newborn girl" } else { "newborn boy" });
    assert_eq!((card["generation"].as_u64(), card["sex"].as_str()), (Some(1), Some(csex.as_str())));
    assert_eq!(card["reproduction"]["carried_by"].as_u64(), Some(mother));
    assert!(card["reproduction"]["texts"].as_array().unwrap().iter().any(|t| *t == format!("carried by A{mother}")));
    let fam = &card["family"];
    assert_eq!((fam["mother"]["agent"].as_u64(), fam["father"]["agent"].as_u64()), (Some(mother), Some(father)));
    assert_eq!(fam["mother"]["relation"], "mother");
    assert!(fam["mother"]["text"].as_str().unwrap().starts_with(&format!("mother A{mother}, woman, ")));
    assert_eq!((fam["born_here"].as_bool(), fam["generation_text"].as_str()), (Some(true), Some("generation 1")));

    // The life story.
    let (s, story) = w.get(&format!("/v1/agents/{child}/story")).await;
    assert_eq!(s, StatusCode::OK);
    let first = &story["entries"][0];
    assert_eq!(first["kind"], "born");
    assert_eq!(first["text"], format!("Born; mother A{mother}, father A{father}"));
    assert_eq!((first["event"].as_u64(), first["agent"].as_u64()), (born["id"].as_u64(), Some(mother)));
    assert_eq!(story["max_entries"], 150);
    let (_, story) = w.get(&format!("/v1/agents/{mother}/story")).await;
    assert_eq!(kinds(&story["entries"]), ["appeared", "paired", "child_born"]);
    assert!(
        story["entries"][0]["text"].as_str().unwrap().starts_with("Appeared in the world together with the founders")
    );
    assert_eq!(story["entries"][1]["text"], format!("Mated for the first time with A{father}"));
    let child_word = if girl { "A daughter was born:" } else { "A son was born:" };
    assert_eq!(story["entries"][2]["text"], format!("{child_word} A{child}"));
    assert_eq!(story["entries"][2]["date_text"], born["time_text"].as_str().unwrap().rsplit_once(", ").unwrap().0);

    // The tree and the lineages.
    let (_, tree) = w.get(&format!("/v1/agents/{mother}/tree")).await;
    let rows: Vec<(u64, i64)> = tree["people"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["id"].as_u64().unwrap(), p["depth"].as_i64().unwrap()))
        .collect();
    assert_eq!(rows, [(mother, 0), (father, 0), (child, 1)]);
    assert_eq!(tree["people"][1]["relation"], "partner");
    assert_eq!(tree["people"][2]["mother"].as_u64(), Some(mother));
    assert_eq!(tree["people"][0]["years_text"], "from year 1");
    let (_, tree) = w.get(&format!("/v1/agents/{child}/tree")).await;
    let up: Vec<i64> = tree["people"].as_array().unwrap().iter().map(|p| p["depth"].as_i64().unwrap()).collect();
    assert_eq!(up, [0, -1, -1]);
    let (_, lin) = w.get("/v1/lineages").await;
    assert_eq!((lin["complete"].as_bool(), lin["total"].as_u64()), (Some(true), Some(3)));
    assert_eq!(lin["founders"].as_array().unwrap().len(), 2);
    assert_eq!(lin["founders"][0]["descendants"], 1);
    assert_eq!(lin["people"].as_array().unwrap().len(), 3);
    // The dossiers agree with the world: parents, children, age, origin.
    let (s, d) = w.get(&format!("/v1/agents/{child}/dossier")).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!((d["origin"].as_str(), d["sex"].as_str()), (Some("born"), Some(csex.as_str())));
    assert_eq!((d["mother"]["agent"].as_u64(), d["father"]["agent"].as_u64()), (Some(mother), Some(father)));
    assert_eq!(d["born_tick"].as_u64(), born["tick"].as_u64());
    assert_eq!(d["age_days"].as_u64(), c["age_days"].as_u64());
    assert_eq!(d["generation"], 1);
    assert_eq!(d["life_events"][0]["kind"], "born");
    assert_eq!(d["life_events"][0]["text"], format!("Born; mother A{mother}"));
    assert!(d["birthplace"].is_null() && d["name"].is_null());
    let untracked: Vec<&str> =
        d["untracked"].as_array().unwrap().iter().map(|u| u["field"].as_str().unwrap()).collect();
    assert!(
        untracked.contains(&"birthplace") && untracked.contains(&"name") && untracked.contains(&"skills"),
        "{untracked:?}"
    );
    let (_, d) = w.get(&format!("/v1/agents/{mother}/dossier")).await;
    assert_eq!(d["origin"], "founder");
    assert_eq!(d["children"][0]["agent"].as_u64(), Some(child));
    assert_eq!(d["children"][0]["relation"], "child");
    assert_eq!(d["partners"][0]["agent"].as_u64(), Some(father));
    assert_eq!(d["partners"][0]["children"], 1);
    assert_eq!(d["age_years"].as_u64(), card_age_years(&w, mother).await);
    assert!(d["birthplace"]["x"].is_i64(), "a founder was placed somewhere: {}", d["birthplace"]);
    assert!(d["untracked"].as_array().unwrap().iter().all(|u| u["field"] != "birthplace"), "{}", d["untracked"]);
    for path in ["/v1/agents/999/story", "/v1/agents/999/tree", "/v1/agents/999/dossier", "/v1/agents/999/decisions"] {
        assert_eq!(w.get(path).await.0, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(w.get("/v1/agents/x/story").await.0, StatusCode::BAD_REQUEST);

    // «Why?» of the birth: the chain back to the pairing, and facts.
    let (_, why) = w.get(&format!("/v1/events/{}/why", born["id"])).await;
    assert_eq!(kinds(&why["chain"]), ["conceived", "mated"]);
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert!(
        facts[0].starts_with(&format!("Mother A{mother}, ")) && facts[0].contains(&format!("; father A{father}, ")),
        "{facts:?}"
    );
    assert!(facts[1].starts_with("The pregnancy lasted 30 days: conception "), "{facts:?}");
    assert!(facts.contains(&"This is the mother’s first birth."), "{facts:?}");
    assert_eq!(facts.last(), Some(&"Generation: 1 (0 for the founders)."));
    // The chronicle.
    let (_, chron) = w.get("/v1/chronicle").await;
    let entries: Vec<Value> =
        chron["seasons"].as_array().unwrap().iter().flat_map(|s| s["entries"].as_array().unwrap().clone()).collect();
    let first = entries.iter().find(|e| e["kind"] == "first_birth").unwrap();
    assert_eq!(first["event"], born["id"]);
    let girl_text = format!(
        "The first child was born in the world: A{mother} gave birth to a daughter, A{child}; father A{father}."
    );
    let boy_text =
        format!("The first child was born in the world: A{mother} gave birth to a son, A{child}; father A{father}.");
    assert_eq!(first["text"], if girl { girl_text } else { boy_text });
    // The track marks the carried child.
    let (_, track) = w.get("/v1/track").await;
    let at = track["agents"].as_array().unwrap().iter().position(|a| a.as_u64() == Some(child)).unwrap();
    let last = track["frames"].as_array().unwrap().last().unwrap();
    assert_eq!(last[at][2].as_u64().unwrap() & 16, 16);
    w.finish();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mother_who_dies_giving_birth_to_twins_is_explained() {
    // Conceived on day 2 (see `fertile_pair`), born on day 32.
    let until = 36 * TICKS_PER_DAY;
    let w = start_config(fertile_pair(true, true), Profile::personal(), PairBrain, Pace::Max, Some(until));
    let ev = w
        .wait_for(
            "a death",
            |v| v["events"].as_array().is_some_and(|l| l.iter().any(|e| e["kind"] == "died")),
            "/v1/events?min_importance=3",
        )
        .await;
    // The day of the births is over by then.
    w.wait_for("the last tick", |v| v["tick"] == until, "/v1/state").await;
    let list = ev["events"].as_array().unwrap();
    let died = list.iter().find(|e| e["kind"] == "died").unwrap().clone();
    let mother = died["agent"].as_u64().unwrap();
    let born: Vec<&Value> = list.iter().filter(|e| e["kind"] == "born").collect();
    assert_eq!(born.len(), 2);
    let twins: Vec<u64> = born.iter().map(|e| e["agent"].as_u64().unwrap()).collect();
    assert_eq!(died["cause"], born[0]["id"]);
    assert!(died["text"].as_str().unwrap().starts_with(&format!("A{mother} died in childbirth at the age of ")));
    let (_, why) = w.get(&format!("/v1/events/{}/why", died["id"])).await;
    assert_eq!(kinds(&why["chain"]), ["born", "conceived", "mated"]);
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert!(facts[0].starts_with("Twin birth: ") && facts[0].contains(&format!(" A{}", twins[1])), "{facts:?}");
    assert!(facts.contains(&"Twins: a twin birth is more dangerous."), "{facts:?}");
    assert!(facts.contains(&"Chance of dying in such a birth: about 100\u{a0}%."), "{facts:?}");
    let (_, why) = w.get(&format!("/v1/events/{}/why", born[1]["id"])).await;
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert!(
        facts.iter().any(|f| f.starts_with("Twins: together with it ") && f.ends_with(&format!(" A{}.", twins[0]))),
        "{facts:?}"
    );
    assert!(facts.contains(&"The mother died in childbirth."), "{facts:?}");
    // The chronicle, the story and the family of a twin.
    let (_, chron) = w.get("/v1/chronicle").await;
    let entries: Vec<Value> =
        chron["seasons"].as_array().unwrap().iter().flat_map(|s| s["entries"].as_array().unwrap().clone()).collect();
    let kinds_: Vec<&str> = entries.iter().rev().map(|e| e["kind"].as_str().unwrap()).collect();
    // Three alive at the end of the day: more than ever.
    assert_eq!(kinds_, ["first_birth", "first_twins", "maternal_death", "population_record"]);
    let twins_text = entries.iter().find(|e| e["kind"] == "first_twins").unwrap()["text"].as_str().unwrap().to_string();
    assert!(
        twins_text.contains(&format!("A{} and ", twins[0])) && twins_text.contains(&format!(" A{}; father", twins[1])),
        "{twins_text}"
    );
    let maternal = entries.iter().find(|e| e["kind"] == "maternal_death").unwrap();
    assert!(maternal["text"].as_str().unwrap().ends_with(&format!("; children A{} and A{}.", twins[0], twins[1])));
    let (_, story) = w.get(&format!("/v1/agents/{}/story", twins[0])).await;
    assert_eq!(kinds(&story["entries"]), ["born", "relative_died"]);
    assert_eq!(story["entries"][1]["text"], format!("Mother died: A{mother} (in childbirth)"));
    let (_, card) = w.get(&format!("/v1/agents/{}", twins[0])).await;
    let fam = &card["family"];
    assert_eq!(fam["siblings"][0]["kind"], "twin");
    assert_eq!(fam["mother"]["alive"], false);
    assert!(fam["mother"]["death_text"].as_str().unwrap().starts_with("died in childbirth at the age of "));
    let (_, card) = w.get(&format!("/v1/agents/{mother}")).await;
    assert!(card["reproduction"].is_null() && card["family"]["children"].as_array().unwrap().len() == 2);
    assert_eq!(card["sex"], "female");
    w.finish();
}

/// The discovery list as (cy, cx) keys, in the order of the answer.
fn seen_keys(d: &Value) -> Vec<(i64, i64)> {
    d["chunks"].as_array().unwrap().iter().map(|c| (c[1].as_i64().unwrap(), c[0].as_i64().unwrap())).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_map_routes_have_the_documented_layouts_and_limits() {
    let config = genesis_pack::mvp(5);
    let w = start(BrainV0::new(5, 0), Pace::Speed(6000.0), None);
    w.wait_for("ticks", |v| v["tick"].as_u64().unwrap_or(0) > 120, "/v1/state").await;
    let tick = w.pause().await;
    // The ground is handed over once a second: wait for the tick of the pause.
    let d = w.wait_for("the ground of the pause", |v| v["tick"] == tick, "/v1/map/discovered").await;
    let f = w.get("/v1/state").await.1;
    let start = w.shared.start;
    let (scx, scy) = (chunk(start.x), chunk(start.y));

    // ---- /v1/map/discovered
    let chunks = d["chunks"].as_array().unwrap();
    assert!(d["full"] == true && d.get("next").is_none() && !chunks.is_empty());
    let masks: Vec<&str> = chunks.iter().map(|c| c[4].as_str().unwrap()).collect();
    assert!(masks.iter().all(|m| m.len() == 16 && m.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))));
    // The version is the number of blocks seen in the whole world.
    let bits: u32 = masks.iter().map(|m| u64::from_str_radix(m, 16).unwrap().count_ones()).sum();
    assert_eq!(d["version"].as_u64(), Some(u64::from(bits)));
    assert_eq!(f["map"], serde_json::json!({"version": bits, "chunks": chunks.len()}));
    // Map order (by row, then by column); the bounds are inclusive.
    let keys = seen_keys(&d);
    assert!(keys.windows(2).all(|p| p[0] < p[1]), "{keys:?}");
    let b = &d["bounds"];
    assert_eq!(b["cx0"].as_i64(), keys.iter().map(|k| k.1).min());
    assert_eq!(b["cx1"].as_i64(), keys.iter().map(|k| k.1).max());
    assert_eq!((b["cy0"].as_i64(), b["cy1"].as_i64()), (keys.first().map(|k| k.0), keys.last().map(|k| k.0)));
    // The start was seen on the first tick; its block is in the mask: a
    // byte per block row from the north, bit 0 the west.
    let at_start = chunks.iter().find(|c| c[0] == scx && c[1] == scy).expect("the start is seen");
    assert!(at_start[2].as_u64().unwrap() <= 1 && at_start[3].as_u64().unwrap() >= 1, "{at_start}");
    let (row, col) = ((start.y - scy * 64) / 8, (start.x - scx * 64) / 8);
    let mask = at_start[4].as_str().unwrap();
    let byte = u8::from_str_radix(&mask[2 * row as usize..2 * row as usize + 2], 16).unwrap();
    assert_eq!(byte >> col & 1, 1, "block ({col}, {row}) of {mask}");
    // What changed since a version; a version from the future gets everything.
    let version = d["version"].as_u64().unwrap();
    let (_, since) = w.get(&format!("/v1/map/discovered?since={version}")).await;
    assert!(since["full"] == false && since["chunks"].as_array().unwrap().is_empty(), "{since}");
    assert_eq!((&since["version"], &since["bounds"]), (&d["version"], &d["bounds"]));
    let (_, all) = w.get("/v1/map/discovered?since=0").await;
    assert!(all["full"] == false && all["chunks"] == d["chunks"]);
    let (_, future) = w.get(&format!("/v1/map/discovered?since={}", version + 1)).await;
    assert!(future["full"] == true && future["chunks"] == d["chunks"]);
    // Paging: what comes after a chunk, in map order.
    let (_, rest) = w.get(&format!("/v1/map/discovered?after={}:{}", keys[0].1, keys[0].0)).await;
    assert_eq!(seen_keys(&rest), keys[1..]);

    // ---- /v1/map/chunk
    let path = format!("/v1/map/chunk/{scx}/{scy}");
    let (code, headers, bytes) = w.get_raw(&path).await;
    assert_eq!((code, bytes.len()), (StatusCode::OK, 16 + 10 * 4096));
    assert_eq!(headers["content-type"], "application/octet-stream");
    assert_eq!(headers["cache-control"], "no-cache");
    assert_eq!(&bytes[..4], b"GNCK");
    assert_eq!((u16_at(&bytes, 4), u16_at(&bytes, 6), i32_at(&bytes, 8), i32_at(&bytes, 12)), (1, 64, scx, scy));
    // The planes are the world's own ground, row by row.
    let base =
        source_of(&config.terrain, config.seed).unwrap().generate(ChunkPos { cy: scy, cx: scx }, &config.catalog);
    let n = 4096;
    for li in [0, 63, 64, 2000, n - 1] {
        assert_eq!(i32_at(&bytes, 16 + 4 * li), base.elevation[li], "height of patch {li}");
    }
    let plane = |k: usize| &bytes[16 + 4 * n + k * n..16 + 4 * n + (k + 1) * n];
    assert_eq!((plane(0), plane(1), plane(4)), (&base.basin[..], &base.rugged[..], &base.richness[..]));
    let species: Vec<u8> =
        base.species.iter().map(|s| if *s == genesis_core::NO_SPECIES { 255 } else { *s as u8 }).collect();
    assert_eq!(plane(3), &species[..]);
    // The same chunk again costs a question, not 41 KB.
    let (_, world) = w.get("/v1/world").await;
    let etag = headers["etag"].to_str().unwrap().to_string();
    assert_eq!(etag, format!("\"{}-{scx}-{scy}\"", &world["manifest_hash"].as_str().unwrap()[..12]));
    let (code, again, body) = w.get_as(&path, &[("if-none-match", &etag)]).await;
    assert_eq!((code, body.len()), (StatusCode::NOT_MODIFIED, 0));
    assert_eq!((again["etag"].to_str().unwrap(), &again["cache-control"]), (etag.as_str(), &headers["cache-control"]));
    assert_eq!(w.get_as(&path, &[("if-none-match", "\"other\"")]).await.0, StatusCode::OK);

    // ---- /v1/map/live
    let (code, _, bytes) = w.get_raw(&format!("/v1/map/live?chunks={scx}:{scy}")).await;
    assert_eq!(code, StatusCode::OK);
    let live = parse_live(&bytes);
    assert_eq!((live.tick, live.chunks.len()), (tick, 1));
    assert_eq!(u64::from(live.water_version), f["water"]["version"].as_u64().unwrap());
    let (cx, cy, planes) = &live.chunks[0];
    assert_eq!((*cx, *cy), (scx, scy));
    let drop = f["water"]["drop"].as_u64().unwrap() as u8;
    for li in 0..n {
        assert_eq!(planes[n + li], base.basin[li].saturating_sub(drop), "water depth of patch {li}");
        assert_eq!(planes[2 * n + li] & 0b101, 0, "no ice and no snow in April");
    }
    assert!(planes[..n].iter().any(|v| *v > 0), "the start has food");
    // Trails: every agent of the chunk stands on a patch somebody walked.
    let here: Vec<usize> = f["agents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| (a["x"].as_i64().unwrap() as i32, a["y"].as_i64().unwrap() as i32))
        .filter(|(x, y)| (chunk(*x), chunk(*y)) == (scx, scy))
        .map(|(x, y)| ((y - scy * 64) * 64 + x - scx * 64) as usize)
        .collect();
    assert!(!here.is_empty() && here.iter().all(|li| planes[3 * n + li] >= 1), "{here:?}");
    assert!(planes[3 * n..].iter().filter(|v| **v > 0).count() < 2000, "only where somebody walked");
    // Sixteen chunks at most: 24 + 16 × 16 392 bytes.
    let sixteen: Vec<String> = (0..16).map(|i| format!("{}:{scy}", scx + i)).collect();
    let (code, _, bytes) = w.get_owner(&format!("/v1/map/live?chunks={}&reveal=1", sixteen.join(","))).await;
    assert_eq!((code, bytes.len()), (StatusCode::OK, 262_296));
    let order: Vec<i32> = parse_live(&bytes).chunks.iter().map(|c| c.0).collect();
    assert_eq!(order, (scx..scx + 16).collect::<Vec<_>>(), "in the order asked");

    // ---- /v1/map/coarse
    let (code, _, bytes) = w.get_raw(&format!("/v1/map/coarse?cx0={}&cy0={}&w=3&h=2", scx - 1, scy - 1)).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(
        (i32_at(&bytes, 8), i32_at(&bytes, 12), u16_at(&bytes, 16), u16_at(&bytes, 18)),
        (scx - 1, scy - 1, 3, 2)
    );
    let coarse = parse_coarse(&bytes);
    assert_eq!(coarse.len(), 6);
    for (cx, cy, presence, blocks) in &coarse {
        let seen = keys.contains(&(i64::from(*cy), i64::from(*cx)));
        assert_eq!((*presence, blocks.len()), if seen { (1, 256) } else { (0, 0) }, "chunk {cx}:{cy}");
    }
    // A full tile is the chunk reduced to 8 × 8 blocks: mean height in
    // metres, basin patches (0..=64), the commonest plant.
    let tile = CoarseTile::reduce(&base);
    let (_, _, _, blocks) = coarse.iter().find(|c| (c.0, c.1) == (scx, scy)).unwrap();
    for (b, block) in tile.0.iter().enumerate() {
        assert_eq!(i16::from_le_bytes([blocks[4 * b], blocks[4 * b + 1]]), block.elevation_m);
        assert_eq!((blocks[4 * b + 2], blocks[4 * b + 3]), (block.water, block.species));
        assert!(block.water <= 64);
    }
    // The largest rectangle, all of it shown to the owner: 20 + 256 × 257 bytes.
    let (code, _, bytes) = w.get_owner(&format!("/v1/map/coarse?cx0={scx}&cy0={scy}&w=16&h=16&reveal=1")).await;
    assert_eq!((code, bytes.len()), (StatusCode::OK, 20 + 256 * 257));
    assert!(parse_coarse(&bytes).iter().all(|c| c.2 == 1 || c.2 == 2));

    // ---- what is not a request of the contract is 400, in words
    let seventeen: Vec<String> = (0..17).map(|i| format!("{i}:0")).collect();
    let bad = [
        "/v1/map/live".to_string(),
        "/v1/map/live?chunks=".to_string(),
        "/v1/map/live?chunks=1".to_string(),
        "/v1/map/live?chunks=1:2,".to_string(),
        "/v1/map/live?chunks=1:2;3:4".to_string(),
        "/v1/map/live?chunks=a:b".to_string(),
        "/v1/map/live?chunks=1.5:2".to_string(),
        "/v1/map/live?chunks=%2B1:2".to_string(),
        format!("/v1/map/live?chunks={}", seventeen.join(",")),
        "/v1/map/live?chunks=0:0,262145:0".to_string(),
        "/v1/map/chunk/x/0".to_string(),
        "/v1/map/chunk/0/1.5".to_string(),
        "/v1/map/chunk/262145/0".to_string(),
        "/v1/map/chunk/0/-262146".to_string(),
        "/v1/map/chunk/99999999999999999999/0".to_string(),
        "/v1/map/coarse".to_string(),
        "/v1/map/coarse?cx0=0&cy0=0&w=17&h=1".to_string(),
        "/v1/map/coarse?cx0=0&cy0=0&w=1&h=0".to_string(),
        "/v1/map/coarse?cx0=0&cy0=0&w=1".to_string(),
        "/v1/map/coarse?cx0=a&cy0=0&w=1&h=1".to_string(),
        "/v1/map/coarse?cx0=262144&cy0=0&w=2&h=1".to_string(),
        "/v1/map/coarse?cx0=0&cy0=-262150&w=1&h=1".to_string(),
        "/v1/map/discovered?since=-1".to_string(),
        "/v1/map/discovered?since=abc".to_string(),
        "/v1/map/discovered?after=1".to_string(),
        "/v1/map/discovered?after=1:b".to_string(),
    ];
    for path in &bad {
        let (code, v) = w.get(path).await;
        assert_eq!(code, StatusCode::BAD_REQUEST, "{path}");
        assert!(v["error"].as_str().is_some_and(|e| !e.is_empty()), "{path}: {v}");
    }
    assert_eq!(w.get("/v1/map/live?chunks=0:0,262145:0").await.1["error"], "square too far from the start");
    // The furthest chunk there is: the ground goes on to the limit of coordinates.
    let (code, _, bytes) = w.get_owner("/v1/map/chunk/262144/-262144?reveal=1").await;
    assert_eq!((code, bytes.len()), (StatusCode::OK, 40_976));
    let (code, _, bytes) = w.get_owner("/v1/map/coarse?cx0=262144&cy0=-262144&w=1&h=1&reveal=1").await;
    assert_eq!((code, bytes.len()), (StatusCode::OK, 20 + 257));
    // West and north of the limit: an agent on x = -2^24 sees into chunk
    // -262145, and the core discovers it, so the page may ask for it.
    let (code, _, bytes) = w.get_owner("/v1/map/chunk/-262145/-262145?reveal=1").await;
    assert_eq!((code, bytes.len()), (StatusCode::OK, 40_976));
    let (code, _, bytes) = w.get_owner("/v1/map/coarse?cx0=-262145&cy0=0&w=1&h=1&reveal=1").await;
    assert_eq!((code, bytes.len()), (StatusCode::OK, 20 + 257));

    // ---- new ground in the feed: out of the default list
    let (_, e) = w.get("/v1/events?min_importance=0&limit=1000").await;
    let found: Vec<&Value> =
        e["events"].as_array().unwrap().iter().filter(|e| e["kind"] == "chunk_discovered").collect();
    assert_eq!(found.len(), chunks.len(), "one event for each chunk seen");
    for e in &found {
        assert_eq!(e["importance"], 0, "{e}");
        assert!(e["agent"].is_u64() && e["cx"].is_i64() && e["cy"].is_i64(), "{e}");
        assert!(keys.contains(&(e["cy"].as_i64().unwrap(), e["cx"].as_i64().unwrap())), "{e}");
        let text = e["text"].as_str().unwrap();
        assert!(
            text.contains("new ground") && (text.contains("of the start") || text.contains("at the start")),
            "{text}"
        );
    }
    let (_, e) = w.get("/v1/events?limit=1000").await;
    let listed = e["events"].as_array().unwrap();
    assert!(!listed.is_empty() && listed.iter().all(|e| e["kind"] != "chunk_discovered" && e.get("cx").is_none()));
    // The camp of brain v16: there from the first decision, told from
    // the start and never by the numbers of its patch.
    let (_, a) = w.get(&format!("/v1/agents/{}", f["agents"][0]["id"])).await;
    let camp = &a["camp"];
    assert!(camp["x"].is_i64() && camp["y"].is_i64() && camp["nights"].is_u64() && camp["lean_nights"].is_u64(), "{a}");
    let text = camp["text"].as_str().unwrap();
    assert!(text.starts_with("camp: ") && (text.contains("of the start") || text.contains("at the start")), "{text}");
    assert!(text.contains("nights there: ") && !text.contains("patch ("), "{text}");
    assert!(a["recent_events"].as_array().unwrap().iter().all(|e| e["kind"] != "chunk_discovered"));
    w.finish();
}

/// What the three map routes give of a chunk nobody has seen (`far`) and
/// of the start chunk, to a caller with these headers: the status and the
/// error type of the chunk route, the chunks of the live answer, and the
/// presence bytes of the coarse answer.
async fn fog<B: Brain + Send + 'static>(
    w: &World<B>,
    far: (i32, i32),
    reveal: bool,
    with: &[(&str, &str)],
) -> (StatusCode, Option<String>, Vec<(i32, i32)>, Vec<u8>) {
    let (scx, scy) = (chunk(w.shared.start.x), chunk(w.shared.start.y));
    let ask = if reveal { "reveal=1" } else { "reveal=0" };
    let (code, _, bytes) = w.get_as(&format!("/v1/map/chunk/{}/{}?{ask}", far.0, far.1), with).await;
    let kind = serde_json::from_slice::<Value>(&bytes).ok().and_then(|v| v["type"].as_str().map(str::to_string));
    assert!(code != StatusCode::OK || bytes.len() == 40_976);
    // The start chunk is seen: it is served whoever asks.
    let (seen, _, bytes) = w.get_as(&format!("/v1/map/chunk/{scx}/{scy}?{ask}"), with).await;
    assert_eq!((seen, bytes.len()), (StatusCode::OK, 40_976));
    let path = format!("/v1/map/live?chunks={}:{},{scx}:{scy}&{ask}", far.0, far.1);
    let (ok, _, bytes) = w.get_as(&path, with).await;
    assert_eq!(ok, StatusCode::OK);
    let live = parse_live(&bytes).chunks.iter().map(|c| (c.0, c.1)).collect();
    for (cx, cy) in [far, (scx, scy)] {
        let (ok, _, bytes) = w.get_as(&format!("/v1/map/coarse?cx0={cx}&cy0={cy}&w=1&h=1&{ask}"), with).await;
        assert_eq!(ok, StatusCode::OK);
        if (cx, cy) == (scx, scy) {
            assert_eq!(parse_coarse(&bytes)[0].2, 1, "seen ground is full");
        }
    }
    let path = format!("/v1/map/coarse?cx0={}&cy0={}&w=2&h=2&{ask}", far.0, far.1);
    let (_, _, bytes) = w.get_as(&path, with).await;
    (code, kind, live, parse_coarse(&bytes).iter().map(|c| c.2).collect())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_fog_rule_is_the_same_on_the_three_map_routes() {
    let owner: &[(&str, &str)] = &[("x-genesis-token", TOKEN)];
    let undiscovered = Some("undiscovered".to_string());
    let by_profile = Some("disabled-by-publication-profile".to_string());
    for public in [true, false] {
        let profile = if public { Profile::public() } else { Profile::personal() };
        let w = start_with(profile, BrainV0::new(5, 0), Pace::Speed(600.0), None);
        w.wait_for("ticks", |v| v["tick"].as_u64().unwrap_or(0) > 2, "/v1/state").await;
        w.pause().await;
        let start = (chunk(w.shared.start.x), chunk(w.shared.start.y));
        let far = (start.0 + 40, start.1 - 40);
        let before = w.get("/v1/map/discovered").await.1;
        assert!(seen_keys(&before).iter().all(|k| (k.1 - i64::from(far.0)).abs() > 2), "nobody has been there");

        // Without the key: no ground nobody has seen, asked or not.
        for reveal in [false, true] {
            let (code, kind, live, coarse) = fog(&w, far, reveal, &[]).await;
            if reveal {
                // Asking needs the key of the launch.
                assert_eq!((code, kind), (StatusCode::UNAUTHORIZED, None));
            } else {
                assert_eq!((code, kind), (StatusCode::FORBIDDEN, undiscovered.clone()));
            }
            assert_eq!((live, coarse), (vec![start], vec![0, 0, 0, 0]), "public {public}, reveal {reveal}");
        }
        assert_eq!(w.get("/v1/world").await.1["map"]["reveal"], false);
        // The owner who does not ask sees what everyone sees.
        let (code, kind, live, coarse) = fog(&w, far, false, owner).await;
        assert_eq!((code, kind), (StatusCode::FORBIDDEN, undiscovered.clone()));
        assert_eq!((live, coarse), (vec![start], vec![0, 0, 0, 0]));

        let (code, kind, live, coarse) = fog(&w, far, true, owner).await;
        let (_, _, world) = w.get_owner("/v1/world").await;
        let world: Value = serde_json::from_slice(&world).unwrap();
        if public {
            // «Show all terrain» is off in a public world, for its owner too.
            assert_eq!((code, kind), (StatusCode::FORBIDDEN, by_profile.clone()));
            assert_eq!((live, coarse), (vec![start], vec![0, 0, 0, 0]));
            assert_eq!(world["map"]["reveal"], false);
            assert_eq!(world["profile"]["class"], "public");
        } else {
            // A personal world shows its owner everything: the chunk, its
            // live planes, and relief without plants in the coarse map.
            assert_eq!((code, kind), (StatusCode::OK, None));
            assert_eq!((live, coarse), (vec![far, start], vec![2, 2, 2, 2]));
            assert_eq!(world["map"]["reveal"], true);
        }
        // Looking is not seeing: the discovery map did not change.
        let after = w.get("/v1/map/discovered").await.1;
        assert_eq!((&after["version"], &after["chunks"]), (&before["version"], &before["chunks"]));
        let (root, _guard) = w.finish();
        assert!(verify(&root).unwrap().ok());
    }
}

/// Acceptance item 18: a page that keeps asking for ground (seen and
/// unseen, near and far, with `reveal=1`) changes no hash of the run.
#[tokio::test(flavor = "multi_thread")]
async fn a_page_looking_at_the_map_changes_no_hash() {
    let until = 2 * TICKS_PER_DAY;
    let opts = || Options { durability: Durability::Hour, ..Options::default() };
    // Without a page: the runtime alone.
    let alone = tempfile::tempdir().unwrap();
    let mut rt =
        Runtime::create(alone.path(), "test", genesis_pack::mvp(5), Profile::personal(), BrainV0::new(5, 0), opts())
            .unwrap();
    let mut plain: Vec<StateHash> = Vec::new();
    while rt.world().tick() < until {
        rt.step().unwrap();
        plain.push(rt.world().state_hash());
    }
    rt.close().unwrap();

    // With a page.
    let dir = tempfile::tempdir().unwrap();
    let rt = Runtime::create(dir.path(), "test", genesis_pack::mvp(5), Profile::personal(), BrainV0::new(5, 0), opts())
        .unwrap();
    let hashes: Arc<Mutex<Vec<StateHash>>> = Arc::default();
    let sink = hashes.clone();
    let w = serve_watched(dir, rt, Pace::Speed(30_000.0), Some(until), move |rt| {
        sink.lock().unwrap().push(rt.world().state_hash())
    });
    let (mut rounds, mut bytes) = (0i32, 0usize);
    loop {
        let f = w.get("/v1/state").await.1;
        if f["tick"].as_u64().unwrap_or(0) >= until {
            break;
        }
        // Around an agent, and further away with every round.
        let agents = f["agents"].as_array().unwrap();
        let Some(a) = agents.get(rounds as usize % agents.len().max(1)) else { continue };
        let (cx, cy) = (chunk(a["x"].as_i64().unwrap() as i32), chunk(a["y"].as_i64().unwrap() as i32));
        let reach = rounds % 7;
        let (code, _, b) = w.get_owner(&format!("/v1/map/chunk/{}/{}?reveal=1", cx + reach, cy - reach)).await;
        assert_eq!(code, StatusCode::OK);
        bytes += b.len();
        let list: Vec<String> = (0..16).map(|i| format!("{}:{}", cx - 2 + i % 4 + reach, cy - 2 + i / 4)).collect();
        let (code, _, b) = w.get_owner(&format!("/v1/map/live?chunks={}&reveal=1", list.join(","))).await;
        assert_eq!((code, b.len()), (StatusCode::OK, 262_296));
        bytes += b.len();
        let path = format!("/v1/map/coarse?cx0={}&cy0={}&w=16&h=16&reveal=1", cx - 8 - reach, cy - 8 + reach);
        let (code, _, b) = w.get_owner(&path).await;
        assert_eq!((code, b.len()), (StatusCode::OK, 20 + 256 * 257));
        bytes += b.len();
        assert_eq!(w.get("/v1/map/discovered").await.0, StatusCode::OK);
        rounds += 1;
    }
    assert!(rounds >= 3, "the page asked {rounds} times ({bytes} bytes) while the world ran");
    let (root, _guard) = w.finish();
    let seen = hashes.lock().unwrap().clone();
    assert_eq!(seen.len(), plain.len());
    assert!(seen == plain, "a hash differs at tick {:?}", seen.iter().zip(&plain).position(|(a, b)| a != b));
    assert!(verify(&root).unwrap().ok() && verify(alone.path()).unwrap().ok());
}

async fn card_age_years<B: Brain + Send + 'static>(w: &World<B>, id: u64) -> Option<u64> {
    w.get(&format!("/v1/agents/{id}")).await.1["age_years"].as_u64()
}

/// The runs of a decisions answer, as (tick, rule) for every tick.
fn rules_by_tick(v: &Value) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    for r in v["runs"].as_array().unwrap() {
        let rule = r["cause"]["rule"].as_str().unwrap_or("none").to_string();
        for t in r["from_tick"].as_u64().unwrap()..=r["to_tick"].as_u64().unwrap() {
            out.push((t, rule.clone()));
        }
    }
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn why_an_agent_did_what_it_did_and_its_dossier() {
    let until = 2 * TICKS_PER_DAY + 100;
    let w = start(BrainV0::new(5, 0), Pace::Max, Some(until));
    w.wait_for("two days", |v| v["tick"].as_u64() == Some(until), "/v1/state").await;
    // The last hour, from memory: one run after another, each with a cause.
    let (s, recent) = w.get("/v1/agents/1/decisions").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!((recent["from"].as_u64(), recent["to"].as_u64()), (Some(until - 60), Some(until - 1)));
    let ticks = rules_by_tick(&recent);
    assert_eq!(ticks.iter().map(|t| t.0).collect::<Vec<_>>(), (until - 60..until).collect::<Vec<_>>());
    for r in recent["runs"].as_array().unwrap() {
        assert!(r["cause"]["rule_text"].is_string(), "{r}");
        assert!(r["text"].as_str().unwrap().contains(r["cause"]["rule_text"].as_str().unwrap()), "{r}");
    }
    // Older than a day: from the log on disk; at most a day per answer.
    let (_, old) = w.get("/v1/agents/1/decisions?from=100&to=2000").await;
    assert_eq!((old["from"].as_u64(), old["to"].as_u64()), (Some(2000 - 1439), Some(2000)));
    let (_, late) = w.get("/v1/agents/1/decisions?from=2970&to=99999").await;
    assert_eq!((late["from"].as_u64(), late["to"].as_u64()), (Some(2970), Some(until - 1)));
    let (_, old) = w.get("/v1/agents/1/decisions?from=100&to=400").await;
    let old_ticks = rules_by_tick(&old);
    assert_eq!(old_ticks.len(), 301);
    assert!(old_ticks.iter().all(|(_, r)| r != "none" && r != "unknown"));
    // A window across the edge of the memory is one trail.
    let (_, edge) = w.get(&format!("/v1/agents/1/decisions?from={}&to={}", until - 1540, until - 101)).await;
    let edge_ticks = rules_by_tick(&edge);
    assert_eq!(edge_ticks.iter().map(|t| t.0).collect::<Vec<_>>(), (until - 1540..until - 100).collect::<Vec<_>>());
    // The dossier.
    let (s, d) = w.get("/v1/agents/1/dossier").await;
    assert_eq!(s, StatusCode::OK);
    let (_, card) = w.get("/v1/agents/1").await;
    assert_eq!((d["sex"].as_str(), d["alive"].as_bool()), (card["sex"].as_str(), Some(true)));
    assert_eq!((d["origin"].as_str(), d["label"].as_str()), (Some("founder"), Some("A1")));
    assert_eq!(d["age_years"], card["age_years"]);
    assert_eq!(d["born_tick"].as_i64().unwrap(), -(d["age_ticks"].as_i64().unwrap() - until as i64));
    assert!(d["now"]["text"].as_str().unwrap().starts_with("hunger "), "{}", d["now"]);
    assert!(d["doing"]["cause"]["rule"].is_string(), "{}", d["doing"]);
    assert!(d["places"]["water_places"].is_u64() && d["learned"]["foods"].is_array(), "{d}");
    assert!(d["summary"][0].as_str().unwrap().starts_with("A1, "), "{}", d["summary"]);
    let (root, _guard) = w.finish();
    // What the API told is what the log on disk says, and a replay of the
    // world gives the same causes.
    let rows = genesis_runtime::read_decisions(&root, 100, 400, Some(EntityId(1)), &[]).unwrap();
    let logged: Vec<(u64, String)> = rows.iter().map(|r| (r.tick, r.cause.unwrap().rule.id().to_string())).collect();
    assert_eq!(logged, old_ticks);
    let rows = genesis_runtime::read_decisions(&root, until - 1540, until - 101, Some(EntityId(1)), &[]).unwrap();
    let logged: Vec<(u64, String)> = rows.iter().map(|r| (r.tick, r.cause.unwrap().rule.id().to_string())).collect();
    assert_eq!(logged, edge_ticks);
    assert!(verify(&root).unwrap().ok());
}

/// The band's founders: the dossier names the kin they came with, and
/// what it cannot know of their past.
#[tokio::test(flavor = "multi_thread")]
async fn a_band_founder_dossier_shows_its_kin() {
    use genesis_core::Preset;
    let config = genesis_pack::mvp(5).with_preset(Preset::Band);
    let (world, _) = genesis_core::World::genesis(config.clone()).unwrap();
    let s = world.state();
    // A founder with both parents in the band.
    let (child, life) = s.life.iter().find(|(_, l)| l.mother.is_some() && l.father.is_some()).unwrap();
    let (mother, father) = (life.mother.unwrap().0, life.father.unwrap().0);
    let lone = s.life.iter().find(|(_, l)| l.mother.is_none()).map(|(id, _)| id.0).unwrap();
    let w = start_config(config, Profile::personal(), IdleBrain, Pace::Max, Some(10));
    let path = format!("/v1/agents/{}/dossier", child.0);
    let d = w.wait_for("the founder's dossier", |v| v["mother"]["agent"].as_u64() == Some(mother), &path).await;
    assert_eq!(d["origin"], "founder");
    assert_eq!(d["father"]["agent"].as_u64(), Some(father));
    assert!(d["born_tick"].as_i64().unwrap() < 0);
    let (_, m) = w.get(&format!("/v1/agents/{mother}/dossier")).await;
    assert!(m["children"].as_array().unwrap().iter().any(|c| c["agent"].as_u64() == Some(child.0)), "{m}");
    let partner = m["partners"].as_array().unwrap().iter().find(|p| p["agent"].as_u64() == Some(father)).unwrap();
    assert!(partner["children"].as_u64().unwrap() >= 1 && partner["mated"] == 0, "{partner}");
    let (_, l) = w.get(&format!("/v1/agents/{lone}/dossier")).await;
    let untracked: Vec<&str> =
        l["untracked"].as_array().unwrap().iter().map(|u| u["field"].as_str().unwrap()).collect();
    assert!(untracked.contains(&"mother") && untracked.contains(&"partners"), "{untracked:?}");
    w.finish();
}
