//! API v1 end to end: a real world runs on a thread while requests go
//! through the router, guard included.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use genesis_access::Profile;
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
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let opts = Options { durability: Durability::Hour, ..Options::default() };
    let rt = Runtime::create(&root, "test", WorldConfig::mvp(5), Profile::personal(), brain, opts).unwrap();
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

    async fn get(&self, path: &str) -> (StatusCode, Value) {
        let (s, b) = self.call("GET", path, Some(HOST), None, "").await;
        (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }

    async fn post(&self, path: &str, body: &str) -> (StatusCode, Value) {
        let (s, b) = self.call("POST", path, Some(HOST), Some(TOKEN), body).await;
        (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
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
