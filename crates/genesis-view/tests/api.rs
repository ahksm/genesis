//! API v1 end to end: a real world runs on a thread while requests go
//! through the router, guard included.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use genesis_access::{FeatureState, Profile, hash_hex};
use genesis_brain::v0::BrainV0;
use genesis_brain::{Brain, BrainError, BrainInfo};
use genesis_core::{Action, Decision, EntityId, Need, Observation, TICKS_PER_DAY, Tick, WorldCommand, WorldConfig};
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
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let opts = Options { durability: Durability::Hour, ..Options::default() };
    let rt = Runtime::create(&root, "test", WorldConfig::mvp(5), profile, brain, opts).unwrap();
    serve(dir, rt, pace, until)
}

/// Opens a world again, as after a restart of the program.
fn reopen<B: Brain + Send + 'static>(dir: tempfile::TempDir, brain: B, pace: Pace) -> World<B> {
    let opts = Options { durability: Durability::Hour, ..Options::default() };
    let (rt, _) = Runtime::open(dir.path(), brain, opts).unwrap();
    serve(dir, rt, pace, None)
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
        for _ in 0..200 {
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
        Runtime::create(dir.path(), "test", WorldConfig::mvp(5), Profile::personal(), IdleBrain, opts).unwrap();
    rt.queue_command(WorldCommand::TendAgent { agent: EntityId(1), need: Need::Thirst });
    let w = serve(dir, rt, Pace::Max, Some(3 * TICKS_PER_DAY));
    let v = w
        .wait_for("deaths", |v| v["events"].as_array().is_some_and(|l| l.len() == 10), "/v1/events?min_importance=3")
        .await;
    let death = v["events"].as_array().unwrap().iter().find(|e| e["agent"] == 1).unwrap().clone();
    let (_, why) = w.get(&format!("/v1/events/{}/why", death["id"])).await;
    let facts: Vec<&str> = why["facts"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert!(facts.iter().any(|f| f.starts_with("Оператор напоил агента: год 1, день 1, 00:00, за ")), "{facts:?}");
    // Watched since its birth.
    assert!(facts.contains(&"Не пил ни разу за всю жизнь."), "{facts:?}");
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
    let (_, s) = w.get("/v1/state").await;
    assert_eq!(s["alive"], 0);
    assert_eq!(s["dead"], 10);
    assert_eq!(w.get("/v1/events/999999999/why").await.0, StatusCode::NOT_FOUND);
    let (_, guard) = w.finish();

    // After a restart: the same death, its cause, and nothing made up.
    let w = reopen(guard, IdleBrain, Pace::Max);
    let a = w.wait_for("the dead agent", |v| v["alive"] == false, &format!("/v1/agents/{agent}")).await;
    assert!(a["hunger"].is_null() && a["generation"].is_null(), "{a}");
    assert_eq!(a["death"]["cause"], "dehydration");
    let (_, why) = w.get(&format!("/v1/events/{id}/why")).await;
    assert_eq!(why["chain"][0]["kind"], "need_critical");
    w.finish();
}

/// The first living agent of the frame and where it stands.
async fn first_agent<B: Brain + Send + 'static>(w: &World<B>) -> (u64, i64, i64) {
    let f = w.wait_for("agents", |v| v["agents"].as_array().is_some_and(|a| !a.is_empty()), "/v1/state").await;
    let a = &f["agents"][0];
    (a["id"].as_u64().unwrap(), a["x"].as_i64().unwrap(), a["y"].as_i64().unwrap())
}

fn water_cell(w: &Shared) -> (i32, i32) {
    let t = &w.terrain;
    (0..t.height() as i32)
        .flat_map(|y| (0..t.width() as i32).map(move |x| (x, y)))
        .find(|(x, y)| t.is_water(*x, *y))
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
    let land = (y - 2..=y + 2)
        .flat_map(|cy| (x - 2..=x + 2).map(move |cx| (cx as i32, cy as i32)))
        .filter(|(cx, cy)| t.in_bounds(*cx, *cy) && !t.is_water(*cx, *cy))
        .count();
    let cells = if land % 10 == 1 && land % 100 != 11 { "клетки" } else { "клеток" };
    let commands = [
        (
            format!(r#"{{"type":"clear_food","x":{x},"y":{y},"radius":2}}"#),
            format!("Убрать еду с {land} {cells} суши вокруг ({x}, {y})"),
        ),
        (format!(r#"{{"type":"clear_food","x":{x},"y":{y},"radius":0}}"#), format!("Убрать еду с клетки ({x}, {y})")),
        (format!(r#"{{"type":"spawn_agent","x":{x},"y":{y}}}"#), format!("Новый агент в клетке ({x}, {y})")),
        (format!(r#"{{"type":"tend_agent","agent":{agent},"need":"hunger"}}"#), format!("Накормить агента A{agent}")),
        (format!(r#"{{"type":"tend_agent","agent":{agent},"need":"thirst"}}"#), format!("Напоить агента A{agent}")),
        (
            format!(r#"{{"type":"tend_agent","agent":{agent},"need":"energy"}}"#),
            format!("Дать отдохнуть агенту A{agent}"),
        ),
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
    let f = w.wait_for("the new agent", |v| v["alive"].as_u64() == Some(alive + 1), "/v1/state").await;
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
    assert_eq!(rt.world().alive() as u64, alive + 1);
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
