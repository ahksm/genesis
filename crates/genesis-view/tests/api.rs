//! API v1 end to end: a real world runs on a thread while requests go
//! through the router, guard included.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use genesis_access::{FeatureState, Profile, hash_hex};
use genesis_brain::v0::BrainV0;
use genesis_brain::{Brain, BrainError, BrainInfo};
use genesis_core::{
    Action, CalendarStart, Decision, EntityId, Need, Observation, TICKS_PER_DAY, Tick, WorldCommand, WorldConfig,
};
use genesis_runtime::{Durability, Options, Pace, Runtime, verify};
use genesis_view::{Shared, live, server};
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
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
    mut rt: Runtime<B>,
    pace: Pace,
    until: Option<Tick>,
) -> World<B> {
    let root = dir.path().to_path_buf();
    let shared = Arc::new(Shared::new(&rt, "test".into(), pace, TOKEN.into(), 7878));
    let app = server::router(shared.clone());
    let stop = Arc::new(AtomicBool::new(false));
    let (s, st) = (shared.clone(), stop.clone());
    let thread = std::thread::spawn(move || {
        live::run_loop(&mut rt, &s, until, &st, false, |_, _| {}).unwrap();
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
        let req = Request::builder().method("GET").uri(path).header("host", HOST).body(Body::empty()).unwrap();
        let resp = self.app.clone().oneshot(req).await.unwrap();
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
        // Up to 30 s: debug builds on a busy machine are slow.
        for _ in 0..600 {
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
    assert!(!v["error"].as_str().unwrap().is_ascii());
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
    assert_eq!(p["summary"], format!("Добавить 5 ед. еды на клетку ({x}, {y})"));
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
    let (_, terrain) = w.call("GET", "/v1/terrain", Some(HOST), None, "").await;
    assert_eq!(&terrain[..4], b"GNTR");
    assert_eq!(terrain.len(), 10 + 5 * 128 * 128);
    w.wait_for("a frame with agents", |v| v["tick"].as_u64().unwrap_or(0) > 100, "/v1/state").await;
    let (_, food) = w.call("GET", "/v1/layers/food", Some(HOST), None, "").await;
    assert_eq!(food.len(), 128 * 128);
    assert!(food.iter().any(|v| *v > 0));
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let (_, trail) = w.call("GET", "/v1/layers/trail", Some(HOST), None, "").await;
    assert_eq!(trail.len(), 128 * 128);
    assert!(trail.contains(&255));
    let (_, world) = w.get("/v1/world").await;
    assert_eq!(world["width"], 128);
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
    assert!(applied["text"].as_str().unwrap().contains(&format!("№{command_id}")));
    let (_, list) = w.get("/v1/proposals").await;
    let list = list["proposals"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    let done = list.iter().find(|p| p["id"] == id).unwrap();
    assert_eq!(done["result"]["applied"], true);
    assert_eq!(done["result"]["event"], applied["id"]);
    assert!(list.iter().find(|p| p["id"] == rid).unwrap()["result"].is_null());
    let off_map = r#"{"command":{"type":"add_food","x":500,"y":1,"radius":1,"units":5}}"#;
    assert_eq!(w.post("/v1/proposals", off_map).await.0, StatusCode::UNPROCESSABLE_ENTITY);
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
    assert!(facts.iter().any(|f| f.starts_with("Оператор напоил агента: 1 апреля, 1-й год, 06:00, за ")), "{facts:?}");
    // Watched since its birth.
    assert!(facts.contains(&"Не пила ни разу за всю жизнь."), "{facts:?}");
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
    assert!(facts.iter().any(|f| f.contains("воды")), "{facts:?}");
    assert!(facts.iter().any(|f| f.contains("Возраст")), "{facts:?}");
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

/// A cell with water today, as `/v1/layers/water` shows it.
fn water_cell(w: &Shared) -> (i32, i32) {
    let t = &w.terrain;
    let water = w.live().water.clone();
    (0..t.height() as i32)
        .flat_map(|y| (0..t.width() as i32).map(move |x| (x, y)))
        .find(|(x, y)| water[t.idx(*x, *y)] > 0)
        .unwrap()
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
            assert_eq!(v["error"], "нет ключа доступа: откройте ссылку из окна программы genesis");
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
    assert_eq!(v["error"], "профиль публикации «public-strict» не разрешает команду «новый агент»");
    let (code, v) = w.post("/v1/control", r#"{"action":"pause"}"#).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    assert_eq!(v["type"], "disabled-by-publication-profile");
    assert_eq!(v["error"], "профиль публикации «public-strict» не разрешает управлять ходом времени");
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
    assert_eq!(v["error"], "шаг возможен только на паузе");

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

    let t = &w.shared.terrain;
    let water = w.shared.live().water.clone();
    let land = (y - 2..=y + 2)
        .flat_map(|cy| (x - 2..=x + 2).map(move |cx| (cx as i32, cy as i32)))
        .filter(|(cx, cy)| t.in_bounds(*cx, *cy) && water[t.idx(*cx, *cy)] == 0)
        .count();
    let cells = if land % 10 == 1 && land % 100 != 11 { "клетки" } else { "клеток" };
    let commands = [
        (
            format!(r#"{{"type":"clear_food","x":{x},"y":{y},"radius":2}}"#),
            format!("Убрать еду с {land} {cells} суши вокруг ({x}, {y})"),
        ),
        (format!(r#"{{"type":"clear_food","x":{x},"y":{y},"radius":0}}"#), format!("Убрать еду с клетки ({x}, {y})")),
        (format!(r#"{{"type":"spawn_agent","x":{x},"y":{y}}}"#), format!("Новый агент в клетке ({x}, {y})")),
        (
            format!(r#"{{"type":"spawn_agent","x":{x},"y":{y},"sex":"female","age_years":27}}"#),
            format!("Новый агент в клетке ({x}, {y}): женщина, 27 лет"),
        ),
        (
            format!(r#"{{"type":"spawn_agent","x":{x},"y":{y},"sex":"male","age_years":4}}"#),
            format!("Новый агент в клетке ({x}, {y}): мальчик, 4 года"),
        ),
        (
            format!(r#"{{"type":"spawn_agent","x":{x},"y":{y},"sex":"female","age_years":0}}"#),
            format!("Новый агент в клетке ({x}, {y}): новорождённая девочка"),
        ),
        (format!(r#"{{"type":"tend_agent","agent":{agent},"need":"hunger"}}"#), format!("Накормить агента A{agent}")),
        (format!(r#"{{"type":"tend_agent","agent":{agent},"need":"thirst"}}"#), format!("Напоить агента A{agent}")),
        (
            format!(r#"{{"type":"tend_agent","agent":{agent},"need":"energy"}}"#),
            format!("Дать отдохнуть агенту A{agent}"),
        ),
        (format!(r#"{{"type":"tend_agent","agent":{agent},"need":"cold"}}"#), format!("Согреть агента A{agent}")),
        (format!(r#"{{"type":"tend_agent","agent":{agent},"need":"heat"}}"#), format!("Охладить агента A{agent}")),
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
        (format!(r#"{{"type":"spawn_agent","x":{wx},"y":{wy}}}"#), "на этом месте вода"),
        (r#"{"type":"spawn_agent","x":-1,"y":3}"#.to_string(), "место (-1, 3) вне карты 128×128"),
        (format!(r#"{{"type":"spawn_agent","x":{x},"y":{y},"age_years":101}}"#), "возраст — от 0 до 100 лет"),
        (r#"{"type":"tend_agent","agent":999,"need":"thirst"}"#.to_string(), "такого живого агента нет"),
        (r#"{"type":"tend_agent","agent":-4,"need":"thirst"}"#.to_string(), "такого живого агента нет"),
        (format!(r#"{{"type":"clear_food","x":{x},"y":{y},"radius":17}}"#), "радиус должен быть от 0 до 16 клеток"),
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
    assert_eq!(texts[0], format!("команда №{} выполнена, клеток: {land}", ids[0]));
    assert_eq!(texts[2], format!("команда №{} выполнена", ids[2]));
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
    assert_eq!(cal["start"], serde_json::json!({"calendar_day": 90, "hour": 6, "text": "1 апреля, 1-й год, 06:00"}));
    assert_eq!(cal["days_per_year"], 365);
    let months = cal["months"].as_array().unwrap();
    assert_eq!(months.len(), 12);
    assert_eq!(months[3], serde_json::json!({"name": "апрель", "genitive": "апреля", "days": 30, "season": "spring"}));
    assert_eq!(months.iter().map(|m| m["days"].as_u64().unwrap()).sum::<u64>(), 365);
    assert_eq!(cal["seasons"][3], serde_json::json!({"id": "winter", "name": "зима", "months": [1, 2, 12]}));
    assert_eq!(world["climate"]["id"], "warm_dry_summer");
    assert_eq!(world["climate"]["name"], "тёплый, сухое лето");
    assert_eq!(world["climate"]["monthly_mean"].as_array().unwrap().len(), 12);
    let plants = world["plants"].as_array().unwrap();
    let catalog = genesis_pack::base();
    assert_eq!(plants.len(), catalog.plants.len());
    for (i, (p, c)) in plants.iter().zip(&catalog.plants).enumerate() {
        assert_eq!(
            (p["index"].as_u64(), p["id"].as_str(), p["name"].as_str()),
            (Some(i as u64), Some(&*c.id), Some(&*c.name))
        );
        assert_eq!(p["hunger_relief"], c.food.hunger_relief);
    }
    let kinds: Vec<&str> = plants.iter().map(|p| p["kind"].as_str().unwrap()).collect();
    assert!(kinds.contains(&"fruiting") && kinds.contains(&"vegetative") && kinds.contains(&"none"), "{kinds:?}");
    assert_eq!(world["weather_kinds"].as_array().unwrap().len(), 7);
    assert_eq!(world["weather_kinds"][4], serde_json::json!({"id": "snow", "name": "снег"}));
    assert_eq!(
        world["temperature"],
        serde_json::json!({"lapse_per_km": 65, "comfort_low": 150, "comfort_high": 280, "shade_light": 600, "shade_air": 200})
    );
    assert_eq!(world["water"]["wade_depth"], 3);
    assert_eq!(world["stats_max_days"], 730);
    assert_eq!(world["rules_version"], 4);
    // The richest cell, as in the terrain.
    let (_, terrain) = w.call("GET", "/v1/terrain", Some(HOST), None, "").await;
    let cap = terrain[10 + 4 * 128 * 128..].iter().max().unwrap();
    assert_eq!(world["max_food_cap"], *cap);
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
    assert_eq!((&d["season"], &d["season_text"]), (&Value::from("spring"), &Value::from("весна")));
    assert_eq!(d["text"], f["time_text"]);
    assert!(d["text"].as_str().unwrap().starts_with("1 апреля, 1-й год, 06:"), "{d}");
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
async fn water_and_plant_layers_follow_the_world() {
    // 1 September: the ponds are low.
    let w = start_config(dated(243, 12, "warm_dry_summer"), Profile::personal(), BrainV0::new(5, 0), Pace::Max, None);
    let f = w.wait_for("ticks", |v| v["tick"].as_u64().unwrap_or(0) > 10, "/v1/state").await;
    let drop = f["water"]["drop"].as_u64().unwrap() as u8;
    assert!(drop > 0, "late summer lowers the water: {f}");
    let t = &w.shared.terrain;
    let n = t.cells();
    let (code, headers, water) = w.get_raw("/v1/layers/water").await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(water.len(), 2 * n);
    let version: u64 = headers["x-genesis-water-version"].to_str().unwrap().parse().unwrap();
    let frame_version = w.get("/v1/state").await.1["water"]["version"].as_u64().unwrap();
    assert_eq!(version, frame_version);
    let drop = w.get("/v1/state").await.1["water"]["drop"].as_u64().unwrap() as u8;
    for i in 0..n {
        assert_eq!(water[i], t.basin_depth_at(i).saturating_sub(drop), "cell {i}");
        assert_eq!(water[n + i] & 0b001, 0, "no ice in September");
    }
    let dried = (0..n).filter(|i| t.is_basin_at(*i) && water[*i] == 0).count();
    assert!(dried > 0, "some ponds are dry");
    let (_, plants) = w.call("GET", "/v1/layers/plants", Some(HOST), None, "").await;
    assert_eq!(plants.len(), 2 * n);
    for i in 0..n {
        let sp = t.species_at(i);
        assert_eq!(plants[i], if sp == genesis_core::NO_SPECIES { 255 } else { sp as u8 });
        assert_eq!(plants[n + i], t.richness_at(i));
    }
    assert!(plants[..n].contains(&0) && plants[..n].contains(&255));
    let (_, headers, food) = w.get_raw("/v1/layers/food").await;
    assert_eq!(food.len(), n);
    assert!(headers["x-genesis-tick"].to_str().unwrap().parse::<u64>().is_ok());
    // Late summer: berries are ripe.
    let berries = (0..n).filter(|i| t.species_at(*i) == 0 && food[*i] > 0).count();
    assert!(berries > 0);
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
    let t = &w.shared.terrain;
    let water = w.shared.live().water.clone();
    let cell = |i: usize| ((i % 128) as i32, (i / 128) as i32);
    // A pond cell that is dry today is land; a wet one is not.
    let (dx, dy) = cell((0..t.cells()).find(|i| t.is_basin_at(*i) && water[*i] == 0).expect("a dry pond cell"));
    let (wx, wy) = cell((0..t.cells()).find(|i| water[*i] > 0).expect("a wet cell"));
    let spawn = |x: i32, y: i32| format!(r#"{{"command":{{"type":"spawn_agent","x":{x},"y":{y}}}}}"#);
    let (code, v) = w.post("/v1/proposals", &spawn(wx, wy)).await;
    assert_eq!((code, v["error"].as_str()), (StatusCode::UNPROCESSABLE_ENTITY, Some("на этом месте вода")));
    let (code, p) = w.post("/v1/proposals", &spawn(dx, dy)).await;
    assert_eq!(code, StatusCode::CREATED, "{p}");
    // Food on the dry pond bed counts it as land.
    let land = (dy - 1..=dy + 1)
        .flat_map(|y| (dx - 1..=dx + 1).map(move |x| (x, y)))
        .filter(|(x, y)| t.in_bounds(*x, *y) && water[t.idx(*x, *y)] == 0)
        .count();
    let add = format!(r#"{{"command":{{"type":"add_food","x":{dx},"y":{dy},"radius":1,"units":7}}}}"#);
    let (code, a) = w.post("/v1/proposals", &add).await;
    assert_eq!(code, StatusCode::CREATED, "{a}");
    let cells = if land % 10 == 1 && land != 11 {
        "клетку"
    } else if (2..=4).contains(&(land % 10)) {
        "клетки"
    } else {
        "клеток"
    };
    assert_eq!(a["summary"], format!("Добавить по 7 ед. еды на {land} {cells} суши вокруг ({dx}, {dy})"));
    // Only water all around: nothing to put food on.
    let deep = (0..t.cells()).find(|i| {
        let (x, y) = cell(*i);
        (y - 1..=y + 1).all(|cy| (x - 1..=x + 1).all(|cx| t.in_bounds(cx, cy) && water[t.idx(cx, cy)] > 0))
    });
    if let Some(i) = deep {
        let (x, y) = cell(i);
        let body = format!(r#"{{"command":{{"type":"add_food","x":{x},"y":{y},"radius":1,"units":7}}}}"#);
        let (code, v) = w.post("/v1/proposals", &body).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(v["error"], "в этом месте нет суши: еда бывает только на суше");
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
    for key in ["rain_mm", "weather"] {
        assert_eq!(v[key].as_array().unwrap().len(), len, "{key}");
    }
    for key in ["hunger", "thirst", "energy", "health", "core_temp"] {
        for part in ["mean", "min", "max"] {
            assert_eq!(v[key][part].as_array().unwrap().len(), len, "{key}.{part}");
        }
    }
    assert_eq!(v["date_text"][0], "1 апреля, 1-й год");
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
    let words = ["мёрзнет", "прохладно", "комфортно", "жарко", "перегрев"];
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
    let death = v["events"].as_array().unwrap().iter().find(|e| e["text"].as_str().unwrap().contains("переохлаждения"));
    let death = death.expect("a death from cold").clone();
    let (_, why) = w.get(&format!("/v1/events/{}/why", death["id"])).await;
    assert_eq!(why["chain"][0]["kind"], "need_critical");
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert!(
        facts.iter().any(|f| f.starts_with("Воздух в момент смерти: −") && f.contains("; с начала суток от −")),
        "{facts:?}"
    );
    assert!(facts.iter().any(|f| f.starts_with("Перед смертью: тело +2")), "{facts:?}");
    assert!(facts.iter().any(|f| f.starts_with("Других агентов в соседних клетках: ")), "{facts:?}");
    assert!(facts.iter().any(|f| f.starts_with("Переохлаждение длилось ")), "{facts:?}");
    assert!(facts.iter().any(|f| f.starts_with("Возраст: ")), "{facts:?}");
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
        (&"простуда".into(), &"infection".into(), &true.into())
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
    assert_eq!(world["life_stages"][4]["name"], "пожилой");

    // A healthy adult founder.
    let (_, a) = w.get(&format!("/v1/agents/{agent}")).await;
    let years = a["age_years"].as_u64().unwrap();
    assert!((16..=35).contains(&years), "{a}");
    assert_eq!(a["age_days"].as_u64().unwrap() / 365, years);
    assert_eq!((&a["life_stage"], &a["life_stage_text"]), (&"adult".into(), &"взрослый".into()));
    assert_eq!(a["life_text"], format!("женщина, {}", a["age_text"].as_str().unwrap()));
    let c = &a["condition"];
    assert_eq!(c["text"], "здоров");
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
        (infect("plague"), "такой болезни нет"),
        (infect("wound_infection"), "у агента нет раны, воспалиться нечему"),
        (heal.clone(), "агент здоров: лечить нечего"),
        (r#"{"type":"infect_agent","agent":999,"disease":"cold"}"#.to_string(), "такого живого агента нет"),
        (r#"{"type":"heal_agent","agent":-1}"#.to_string(), "такого живого агента нет"),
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
    assert_eq!(p["summary"], format!("Заразить агента A{agent}: отравление"));
    assert_eq!(p["command"], serde_json::from_str::<Value>(&infect("poisoning")).unwrap());
    assert_eq!(applied["kind"], "command_applied", "{applied}");
    let (_, a) = w.get(&format!("/v1/agents/{agent}")).await;
    let ill = &a["condition"]["illnesses"][0];
    assert_eq!(
        (&ill["id"], &ill["name"], &ill["stage"]),
        (&"poisoning".into(), &"отравление".into(), &"incubating".into())
    );
    assert_eq!(ill["text"], "скрытый период");
    assert!(ill["onset_tick"].as_u64().unwrap() > applied["tick"].as_u64().unwrap(), "{ill}");
    assert!(ill["severity"].is_null() && ill["fell_ill_event"].is_null() && ill["infectious"] == false, "{ill}");
    assert_eq!(a["condition"]["text"], "заражён: отравление, признаков ещё нет");
    assert_eq!(frame_agent(&w.get("/v1/state").await.1, agent)["marks"], 16);
    assert_eq!(w.refused(&infect("poisoning")).await.1, "агент уже заражён этой болезнью или болен ею");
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
    assert_eq!(ill["text"], format!("болеет, 1-й день из ~{days}"));
    assert!(ill["severity"].as_u64().unwrap() >= 150 && ill["fell_ill_event"].is_u64(), "{ill}");
    assert_eq!(a["condition"]["text"], "болен: отравление");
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
        (&"1-spring".into(), &"Весна, 1-й год".into(), &"spring".into())
    );
    let first = season["entries"].as_array().unwrap().iter().find(|e| e["kind"] == "first_case").cloned().unwrap();
    let fell = if agent % 2 == 1 { "Заболела" } else { "Заболел" };
    assert_eq!(first["text"], format!("Впервые в мире: отравление. {fell} агент A{agent} (по команде оператора)."));
    assert_eq!(
        (&first["agent"], &first["disease"], &first["event"]),
        (&agent.into(), &3.into(), &ill["fell_ill_event"])
    );
    assert_eq!(first["date_text"], "1 апреля, 1-й год");

    // Healing ends it; poisoning leaves no immunity.
    let (p, applied) = w.command(&heal).await;
    assert_eq!(p["summary"], format!("Вылечить агента A{agent}: отравление"));
    assert_eq!(applied["kind"], "command_applied");
    let (_, a) = w.get(&format!("/v1/agents/{agent}")).await;
    assert_eq!(a["condition"]["text"], "здоров", "{a}");
    assert!(a["condition"]["immunities"].as_array().unwrap().is_empty());
    // A cold healed in its hidden stage leaves immunity, as a recovery would.
    w.command(&infect("cold")).await;
    let (p, _) = w.command(&heal).await;
    assert_eq!(p["summary"], format!("Вылечить агента A{agent}: простуда"));
    let (_, a) = w.get(&format!("/v1/agents/{agent}")).await;
    let immune = &a["condition"]["immunities"][0];
    assert_eq!((&immune["id"], &immune["name"]), (&"cold".into(), &"простуда".into()));
    assert!(immune["text"].as_str().unwrap().starts_with("иммунитет до "), "{immune}");
    assert!(immune["until_tick"].as_u64().unwrap() > w.tick().await + 59 * TICKS_PER_DAY / 2, "{immune}");
    assert_eq!(w.refused(&infect("cold")).await.1, "у агента иммунитет к этой болезни");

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
    assert!(death["text"].as_str().unwrap().starts_with("агент A1 умерла от болезни в возрасте "), "{death}");
    let (_, why) = w.get(&format!("/v1/events/{}/why", death["id"])).await;
    let chain: Vec<&str> = why["chain"].as_array().unwrap().iter().map(|e| e["kind"].as_str().unwrap()).collect();
    assert_eq!(chain, ["fell_ill", "infected"], "{why}");
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert!(
        facts
            .iter()
            .any(|f| f.starts_with("Болезнь: отравление, тяжесть ") && f.contains("; заболела 1 апреля, 1-й год, ")),
        "{facts:?}"
    );
    assert!(facts.contains(&"Заразилась 1 апреля, 1-й год, 06:00: по команде оператора."), "{facts:?}");
    assert!(facts.iter().any(|f| f.starts_with("Не ела ни разу")), "{facts:?}");
    assert!(facts.last().unwrap().starts_with("Возраст: "), "{facts:?}");
    let (_, a) = w.get("/v1/agents/1").await;
    assert_eq!((&a["death"]["cause"], &a["alive"]), (&"illness".into(), &false.into()));
    assert!(a["condition"].is_null(), "{a}");
    assert_eq!(a["life_stage"], "adult");
    assert!(a["life_text"].as_str().unwrap().starts_with("женщина, "), "{a}");
    // The chronicle names the disease and the age.
    // Both day records are in, so the chronicle is complete: the first case,
    // ten deaths (thirst kills the idle agents on the second day, before
    // hunger is critical for many of them: no famine), the last of the
    // first agents and an empty world.
    w.wait_for("two days", |v| v["day"].as_array().is_some_and(|d| d.len() >= 2), "/v1/stats").await;
    let (_, v) = w.get("/v1/chronicle").await;
    assert_eq!(v["total"], 13, "{v}");
    let entries: Vec<&Value> =
        v["seasons"].as_array().unwrap().iter().flat_map(|s| s["entries"].as_array().unwrap()).collect();
    let years = a["age_years"].as_u64().unwrap();
    let word = if years % 10 == 1 && years % 100 != 11 { "года" } else { "лет" };
    let entry = entries.iter().find(|e| e["kind"] == "death" && e["agent"] == 1).unwrap();
    assert_eq!(entry["text"], format!("Агент A1 умерла от болезни (отравление) в возрасте {years} {word}."));
    assert_eq!(entry["event"], death["id"]);
    // Newest first, and paged by `before`.
    let ids: Vec<u64> = entries.iter().map(|e| e["id"].as_u64().unwrap()).collect();
    assert!(ids.windows(2).all(|p| p[0] > p[1]), "{ids:?}");
    assert!(entries.iter().filter(|e| e["kind"] == "death").count() == 10);
    assert_eq!(
        (entries[0]["kind"].as_str(), entries[1]["kind"].as_str()),
        (Some("extinct"), Some("last_founder_died"))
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

/// «Почему?» on the end of an epidemic in the chronicle still answers when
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
    let mut rt = Runtime::create(dir.path(), "test", c, Profile::personal(), FlipBrain, Options::default()).unwrap();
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
        "title": "Весна, 1-й год",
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
        v["events"].as_array().is_some_and(|l| l.iter().any(|e| e["text"].as_str().unwrap().contains("от старости")))
    };
    let v = w.wait_for("a death of old age", old, "/v1/events?min_importance=3").await;
    let death = v["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["text"].as_str().unwrap().contains("от старости"))
        .unwrap()
        .clone();
    assert!(death["text"].as_str().unwrap().ends_with("от старости в возрасте 110 лет"), "{death}");
    let (_, why) = w.get(&format!("/v1/events/{}/why", death["id"])).await;
    assert!(why["chain"].as_array().unwrap().is_empty(), "{why}");
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert_eq!(
        facts,
        [
            "Смерть от старости: с 45 лет шанс умереть растёт с каждым годом.",
            "В 110 лет шанс умереть от старости — больше 99\u{a0}% в год.",
            "Наибольшее здоровье в этом возрасте: 50\u{a0}%.",
            "Возраст: 110 лет.",
        ]
    );
    let (_, a) = w.get(&format!("/v1/agents/{}", death["agent"])).await;
    assert_eq!(
        (&a["death"]["cause"], &a["life_stage"], &a["age_years"]),
        (&"old_age".into(), &"elder".into(), &110.into())
    );
    let elder = if a["sex"] == "female" {
        "пожилая женщина, 110 лет"
    } else {
        "пожилой мужчина, 110 лет"
    };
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
        assert_eq!(text, "рана, скоро заживёт");
    } else {
        assert!(text.starts_with("рана, заживёт примерно через ") && text.contains(&days.to_string()), "{text}");
    }
    assert!(d["condition"]["pain"].as_u64().unwrap() > 0 && d["condition"]["looks_ill"] == true, "{d}");
    assert!(d["condition"]["text"].as_str().unwrap().ends_with("ранен"), "{d}");
    // A wound can be infected on purpose, and healed with its infection.
    let infect = format!(r#"{{"type":"infect_agent","agent":{agent},"disease":"wound_infection"}}"#);
    let (p, applied) = w.command(&infect).await;
    assert_eq!(p["summary"], format!("Заразить агента A{agent}: воспаление раны"));
    assert_eq!(applied["kind"], "command_applied", "{applied}");
    let (_, d) = w.get(&format!("/v1/agents/{agent}")).await;
    assert_eq!(d["condition"]["illnesses"][0]["id"], "wound_infection", "{d}");
    assert_eq!(d["condition"]["injury"]["infected"], true);
    // Still hidden: the wound is not inflamed yet.
    assert_eq!(d["condition"]["illnesses"][0]["stage"], "incubating", "{d}");
    assert!(d["condition"]["injury"]["text"].as_str().unwrap().starts_with("в рану попала зараза, "), "{d}");
    let (p, _) = w.command(&format!(r#"{{"type":"heal_agent","agent":{agent}}}"#)).await;
    assert_eq!(p["summary"], format!("Вылечить агента A{agent}: воспаление раны, рана"));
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
    assert_eq!(v["error"], "профиль публикации «public» не разрешает команду «заразить агента»");
    assert_eq!(w.post_as(None, "/v1/proposals", &infect).await.0, StatusCode::UNAUTHORIZED);
    // Healing is allowed: the answer is about the agent, not the profile.
    let heal = format!(r#"{{"command":{{"type":"heal_agent","agent":{agent}}}}}"#);
    let (code, v) = w.post("/v1/proposals", &heal).await;
    assert_eq!((code, v["error"].as_str()), (StatusCode::UNPROCESSABLE_ENTITY, Some("агент здоров: лечить нечего")));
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
    assert_eq!(
        texts,
        ["скрытый период, уже заразен", "болеет, 3-й день из ~8", "болеет, 1-й день; пройдёт, когда заживёт рана"]
    );
    assert_eq!(c.illnesses[1].severity, Some(456));
    assert_eq!(c.illnesses[2].until_tick, None);
    assert_eq!(c.immunities[0].text, "иммунитет до 1 мая, 1-й год");
    let injury = c.injury.as_ref().unwrap();
    assert_eq!(injury.text, "рана воспалилась, заживёт примерно через 5 дней");
    assert_eq!(injury.days_left, 5);
    // While the wound infection is hidden, the wound is not inflamed yet.
    let mut hidden = h.clone();
    let wound = hidden.illnesses.iter_mut().find(|i| i.disease == d("wound_infection")).unwrap();
    wound.stage = Stage::Incubating { infectious_at: Tick::MAX, onset_at: t + 60, dose: 1 };
    let text = live::condition_out(&hidden, &catalog, &cal, t).injury.unwrap().text;
    assert_eq!(text, "в рану попала зараза, заживёт примерно через 5 дней");
    assert_eq!(c.text, "болен: лихорадка, воспаление раны; заражён: простуда, признаков ещё нет; ранен");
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
    let mut history = genesis_view::history::History::new(catalog.clone(), cal, 1000);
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
    assert_eq!(m.aversions[0].text, "не ест: ядовитые ягоды — после отравления 3 апреля, 1-й год");
    assert_eq!(m.aversions[0].illness.as_deref(), Some("poisoning"));
    assert_eq!((m.aversions[0].meals, m.aversions[0].sick), (4, 2));
    assert_eq!(m.aversions[1].text, "не ест: съедобные грибы — после того как ему стало плохо 21 апреля, 1-й год");
    assert_eq!(m.aversions[1].illness, None);
    assert_eq!(m.bad_water[0].text, "не пьёт воду у (12, 40) — после отравления 3 апреля, 1-й год");
    assert_eq!(m.avoiding, [7]);
}

#[test]
fn partners_kin_and_care_are_told_in_words() {
    use genesis_brain::{CareKind, CareNow, KinCue, KinMemory, MemorySummary, PartnerPreference};
    use genesis_core::{Calendar, CalendarStart, Sex};
    let catalog = genesis_pack::base();
    let cal = Calendar::new(CalendarStart { day_of_year: 90, hour: 6 });
    let history = genesis_view::history::History::new(catalog.clone(), cal, 1000);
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
    assert_eq!(m.partners[0].text, "A7 — рядом 121 час, образовывали пару 12 раз");
    assert_eq!(m.partners[1].text, "A9 — недавно выглядела больной, росли рядом");
    assert_eq!(m.kin[0].cues, ["nursed", "carried"]);
    assert_eq!(m.kin[0].text, "кормила грудью A14; носила на руках A14");
    assert_eq!(m.kin[1].text, "впервые видела A15 младенцем у A7, с которым образовывала пару");
    assert_eq!(m.kin[2].text, "A2 кормила её грудью; A2 носила её на руках");
    let care = m.care.unwrap();
    assert_eq!((care.kind, care.agent, care.text.as_str()), ("waiting", 14, "ждёт, пока A14 догонит"));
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
    let l = &mut c.catalog.life;
    l.female_fertility = vec![1000; l.female_fertility.len()];
    l.male_fertility = vec![1000; l.male_fertility.len()];
    l.conception = 1000;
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
        start_config(fertile_pair(false, false), Profile::personal(), PairBrain, Pace::Max, Some(12 * TICKS_PER_DAY));
    w.wait_for("12 days", |v| v["tick"] == 12 * TICKS_PER_DAY, "/v1/state").await;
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
    // Day 12: others do not see it yet (they do from day 20); founders are adults.
    assert_eq!(m["pregnancy_visible"], false);
    assert!(m["age_days"].as_u64().unwrap() >= 16 * 365, "{m}");
    // Pregnant: the observer knows from the start, she feels it from day 5,
    // others see it from day 20.
    let (_, card) = w.get(&format!("/v1/agents/{mother}")).await;
    assert_eq!(card["sex"], "female");
    assert!(card["life_text"].as_str().unwrap().starts_with("женщина, "), "{}", card["life_text"]);
    let p = &card["reproduction"]["pregnancy"];
    let due = p["due_tick"].as_u64().unwrap();
    let day = p["day"].as_u64().unwrap();
    assert!((10..=12).contains(&day), "{day}");
    assert_eq!(
        (p["father"].as_u64(), p["felt"].as_bool(), p["visible"].as_bool()),
        (Some(father), Some(true), Some(false))
    );
    assert_eq!(p["text"], format!("беременна, срок {day} дней; другим пока не видно"));
    assert_eq!(card["reproduction"]["texts"][0], p["text"]);
    let fam = &card["family"];
    assert_eq!((fam["generation"].as_u64(), fam["founder"].as_bool()), (Some(0), Some(true)));
    assert_eq!(fam["generation_text"], "поколение 0, из первых агентов мира");
    assert_eq!(fam["partners"][0]["agent"].as_u64(), Some(father));
    assert!(fam["partners"][0]["mated"].as_u64().unwrap() >= 1);
    assert_eq!(fam["partners"][0]["relation"], "партнёр");
    assert!(fam["mother"].is_null() && fam["children"].as_array().unwrap().is_empty());
    let (_, ev) = w.get("/v1/events?min_importance=1&limit=1000").await;
    let noticed = ev["events"].as_array().unwrap().iter().find(|e| e["kind"] == "pregnancy_noticed").unwrap().clone();
    assert_eq!(noticed["agent"].as_u64(), Some(mother));
    let mated = ev["events"].as_array().unwrap().iter().find(|e| e["kind"] == "mated").unwrap().clone();
    assert_eq!(mated["related"].as_array().unwrap().len(), 1);
    let (_, guard) = w.finish();

    // After a restart the pairing is still known; the birth comes on day 30.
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
    assert!(texts.contains(&format!("кормит грудью A{child}").as_str()), "{texts:?}");
    assert!(texts.contains(&format!("несёт на руках A{child}").as_str()), "{texts:?}");
    let fam = &card["family"];
    assert_eq!(fam["children"][0]["agent"].as_u64(), Some(child));
    assert_eq!(fam["children"][0]["relation"], if girl { "дочь" } else { "сын" });
    assert_eq!(fam["partners"][0]["children"], 1);
    assert_eq!((fam["descendants"].as_u64(), fam["living_descendants"].as_u64()), (Some(1), Some(1)));
    // The birth is in the mother's and the father's events too.
    for parent in [mother, father] {
        let (_, card) = w.get(&format!("/v1/agents/{parent}")).await;
        assert!(card["recent_events"].as_array().unwrap().iter().any(|e| e["kind"] == "born"), "{parent}");
    }
    let (_, card) = w.get(&format!("/v1/agents/{child}")).await;
    assert_eq!(card["life_text"], if girl { "новорождённая девочка" } else { "новорождённый мальчик" });
    assert_eq!((card["generation"].as_u64(), card["sex"].as_str()), (Some(1), Some(csex.as_str())));
    assert_eq!(card["reproduction"]["carried_by"].as_u64(), Some(mother));
    assert!(card["reproduction"]["texts"].as_array().unwrap().iter().any(|t| *t == format!("на руках у A{mother}")));
    let fam = &card["family"];
    assert_eq!((fam["mother"]["agent"].as_u64(), fam["father"]["agent"].as_u64()), (Some(mother), Some(father)));
    assert_eq!(fam["mother"]["relation"], "мать");
    assert!(fam["mother"]["text"].as_str().unwrap().starts_with(&format!("мать — A{mother}, женщина, ")));
    assert_eq!((fam["born_here"].as_bool(), fam["generation_text"].as_str()), (Some(true), Some("поколение 1")));

    // The life story.
    let (s, story) = w.get(&format!("/v1/agents/{child}/story")).await;
    assert_eq!(s, StatusCode::OK);
    let first = &story["entries"][0];
    assert_eq!(first["kind"], "born");
    let word = if girl { "Родилась" } else { "Родился" };
    assert_eq!(first["text"], format!("{word}; мать — A{mother}, отец — A{father}"));
    assert_eq!((first["event"].as_u64(), first["agent"].as_u64()), (born["id"].as_u64(), Some(mother)));
    assert_eq!(story["max_entries"], 150);
    let (_, story) = w.get(&format!("/v1/agents/{mother}/story")).await;
    assert_eq!(kinds(&story["entries"]), ["appeared", "paired", "child_born"]);
    assert!(story["entries"][0]["text"].as_str().unwrap().starts_with("Появилась в мире вместе с первыми агентами"));
    assert_eq!(story["entries"][1]["text"], format!("Впервые образовала пару с A{father}"));
    let child_word = if girl { "Родилась дочь" } else { "Родился сын" };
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
    assert_eq!(tree["people"][1]["relation"], "партнёр");
    assert_eq!(tree["people"][2]["mother"].as_u64(), Some(mother));
    assert_eq!(tree["people"][0]["years_text"], "с 1-го года");
    let (_, tree) = w.get(&format!("/v1/agents/{child}/tree")).await;
    let up: Vec<i64> = tree["people"].as_array().unwrap().iter().map(|p| p["depth"].as_i64().unwrap()).collect();
    assert_eq!(up, [0, -1, -1]);
    let (_, lin) = w.get("/v1/lineages").await;
    assert_eq!((lin["complete"].as_bool(), lin["total"].as_u64()), (Some(true), Some(3)));
    assert_eq!(lin["founders"].as_array().unwrap().len(), 2);
    assert_eq!(lin["founders"][0]["descendants"], 1);
    assert_eq!(lin["people"].as_array().unwrap().len(), 3);
    for path in ["/v1/agents/999/story", "/v1/agents/999/tree"] {
        assert_eq!(w.get(path).await.0, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(w.get("/v1/agents/x/story").await.0, StatusCode::BAD_REQUEST);

    // «Почему?» of the birth: the chain back to the pairing, and facts.
    let (_, why) = w.get(&format!("/v1/events/{}/why", born["id"])).await;
    assert_eq!(kinds(&why["chain"]), ["conceived", "mated"]);
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert!(
        facts[0].starts_with(&format!("Мать — агент A{mother}, "))
            && facts[0].contains(&format!("; отец — агент A{father}, ")),
        "{facts:?}"
    );
    assert!(facts[1].starts_with("Беременность длилась 30 дней: зачатие — "), "{facts:?}");
    assert!(facts.contains(&"Это первые роды матери."), "{facts:?}");
    assert_eq!(facts.last(), Some(&"Поколение: 1 (у первых агентов мира — 0)."));
    // The chronicle.
    let (_, chron) = w.get("/v1/chronicle").await;
    let entries: Vec<Value> =
        chron["seasons"].as_array().unwrap().iter().flat_map(|s| s["entries"].as_array().unwrap().clone()).collect();
    let first = entries.iter().find(|e| e["kind"] == "first_birth").unwrap();
    assert_eq!(first["event"], born["id"]);
    let girl_text = format!("Впервые в мире родился ребёнок: у A{mother} родилась дочь A{child}, отец — A{father}.");
    let boy_text = format!("Впервые в мире родился ребёнок: у A{mother} родился сын A{child}, отец — A{father}.");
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
    let until = 31 * TICKS_PER_DAY;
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
    assert!(died["text"].as_str().unwrap().starts_with(&format!("агент A{mother} умерла при родах в возрасте ")));
    let (_, why) = w.get(&format!("/v1/events/{}/why", died["id"])).await;
    assert_eq!(kinds(&why["chain"]), ["born", "conceived", "mated"]);
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert!(facts[0].starts_with("Роды двойней: ") && facts[0].contains(&format!("агент A{}", twins[1])), "{facts:?}");
    assert!(facts.contains(&"Двойня: роды двойней опаснее."), "{facts:?}");
    assert!(facts.contains(&"Шанс умереть при таких родах — около 100\u{a0}%."), "{facts:?}");
    let (_, why) = w.get(&format!("/v1/events/{}/why", born[1]["id"])).await;
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert!(
        facts.iter().any(|f| f.starts_with("Двойня: вместе с ") && f.ends_with(&format!("агент A{}.", twins[0]))),
        "{facts:?}"
    );
    assert!(facts.contains(&"Мать умерла при родах."), "{facts:?}");
    // The chronicle, the story and the family of a twin.
    let (_, chron) = w.get("/v1/chronicle").await;
    let entries: Vec<Value> =
        chron["seasons"].as_array().unwrap().iter().flat_map(|s| s["entries"].as_array().unwrap().clone()).collect();
    let kinds_: Vec<&str> = entries.iter().rev().map(|e| e["kind"].as_str().unwrap()).collect();
    // Three alive at the end of the day: more than ever.
    assert_eq!(kinds_, ["first_birth", "first_twins", "maternal_death", "population_record"]);
    let twins_text = entries.iter().find(|e| e["kind"] == "first_twins").unwrap()["text"].as_str().unwrap().to_string();
    assert!(
        twins_text.contains(&format!("A{} и ", twins[0])) && twins_text.contains(&format!(" A{}, отец", twins[1])),
        "{twins_text}"
    );
    let maternal = entries.iter().find(|e| e["kind"] == "maternal_death").unwrap();
    assert!(maternal["text"].as_str().unwrap().ends_with(&format!("; дети — A{} и A{}.", twins[0], twins[1])));
    let (_, story) = w.get(&format!("/v1/agents/{}/story", twins[0])).await;
    assert_eq!(kinds(&story["entries"]), ["born", "relative_died"]);
    assert_eq!(story["entries"][1]["text"], format!("Умерла мать — A{mother} (при родах)"));
    let (_, card) = w.get(&format!("/v1/agents/{}", twins[0])).await;
    let fam = &card["family"];
    assert_eq!(fam["siblings"][0]["kind"], "twin");
    assert_eq!(fam["mother"]["alive"], false);
    assert!(fam["mother"]["death_text"].as_str().unwrap().starts_with("умерла при родах в возрасте "));
    let (_, card) = w.get(&format!("/v1/agents/{mother}")).await;
    assert!(card["reproduction"].is_null() && card["family"]["children"].as_array().unwrap().len() == 2);
    assert_eq!(card["sex"], "female");
    w.finish();
}
