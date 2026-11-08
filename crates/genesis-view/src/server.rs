//! HTTP API v1 and the embedded page. See docs/api-v1.md and
//! docs/openapi-v1.json.
//!
//! Every handler names its [`Action`] and asks [`authorize`]: the owner is
//! whoever sends the key of this launch, everyone else is a viewer.

use crate::live::{Confirmed, Live, MAX_STEP_TICKS, PROPOSALS_KEPT, Shared};
use crate::model::*;
use crate::text;
use axum::body::{Body, Bytes};
use axum::extract::rejection::PathRejection;
use axum::extract::{FromRequestParts, Path, Query, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, get, post};
use axum::{Json, Router};
use futures_util::stream::{self, StreamExt};
use genesis_access::{Action, Actor, Denied, DenyCode, authorize};
use genesis_core::{MAX_AGENTS, RejectReason, WorldCommand};
use genesis_runtime::Pace;
use serde::Deserialize;
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

type AppState = Arc<Shared>;

/// The OpenAPI 3.1 description of this API, served at `/v1/openapi.json`.
pub const OPENAPI: &str = include_str!("../../../docs/openapi-v1.json");

/// Every address with its method and handler: the router is built from
/// this list, and a test checks it against [`OPENAPI`].
fn routes() -> Vec<(&'static str, Method, MethodRouter<AppState>)> {
    vec![
        ("/", Method::GET, get(index)),
        ("/index.html", Method::GET, get(index)),
        ("/app.js", Method::GET, get(app_js)),
        ("/app.css", Method::GET, get(app_css)),
        ("/favicon.ico", Method::GET, get(favicon)),
        ("/v1/health", Method::GET, get(health)),
        ("/v1/world", Method::GET, get(world)),
        ("/v1/manifest", Method::GET, get(manifest)),
        ("/v1/openapi.json", Method::GET, get(openapi)),
        ("/v1/terrain", Method::GET, get(terrain)),
        ("/v1/layers/food", Method::GET, get(layer_food)),
        ("/v1/layers/trail", Method::GET, get(layer_trail)),
        ("/v1/state", Method::GET, get(state)),
        ("/v1/stream", Method::GET, get(stream_handler)),
        ("/v1/events", Method::GET, get(events)),
        ("/v1/events/{id}/why", Method::GET, get(why)),
        ("/v1/agents/{id}", Method::GET, get(agent)),
        ("/v1/track", Method::GET, get(track)),
        ("/v1/control", Method::POST, post(control)),
        ("/v1/proposals", Method::GET, get(list_proposals)),
        ("/v1/proposals", Method::POST, post(create_proposal)),
        ("/v1/proposals/{id}/confirm", Method::POST, post(confirm)),
        ("/v1/proposals/{id}/reject", Method::POST, post(reject)),
    ]
}

/// Paths and methods of the router, as in [`OPENAPI`].
pub fn route_list() -> Vec<(&'static str, Method)> {
    routes().into_iter().map(|(path, method, _)| (path, method)).collect()
}

pub fn router(shared: AppState) -> Router {
    let mut app = Router::new();
    // Two methods on one path are merged by the router.
    for (path, _, handler) in routes() {
        app = app.route(path, handler);
    }
    app.fallback(|| async { Fail::new(StatusCode::NOT_FOUND, "нет такого адреса") })
        .method_not_allowed_fallback(|| async {
            Fail::new(StatusCode::METHOD_NOT_ALLOWED, "этот адрес не принимает такой запрос")
        })
        .layer(middleware::from_fn_with_state(shared.clone(), guard))
        .with_state(shared)
}

/// An error answer: `{"error": "<text>"}`; a refusal by the publication
/// profile also says `"type": "disabled-by-publication-profile"`.
#[derive(Debug)]
struct Fail {
    status: StatusCode,
    message: String,
    kind: Option<&'static str>,
}

impl Fail {
    fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Fail { status, message: message.into(), kind: None }
    }

    fn bad(message: impl Into<String>) -> Self {
        Fail::new(StatusCode::UNPROCESSABLE_ENTITY, message)
    }

    fn denied(d: Denied) -> Self {
        match d.code {
            DenyCode::NeedKey => Fail::new(StatusCode::UNAUTHORIZED, d.message),
            DenyCode::DisabledByProfile => {
                Fail { status: StatusCode::FORBIDDEN, message: d.message, kind: Some(d.code.as_str()) }
            }
        }
    }
}

impl IntoResponse for Fail {
    fn into_response(self) -> Response {
        let body = match self.kind {
            Some(kind) => serde_json::json!({ "error": self.message, "type": kind }),
            None => serde_json::json!({ "error": self.message }),
        };
        (self.status, Json(body)).into_response()
    }
}

type Reply = Result<Response, Fail>;

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Who sent the request: the owner holds the key of this launch, anyone
/// else is a viewer.
struct Caller(Actor);

impl FromRequestParts<AppState> for Caller {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, s: &AppState) -> Result<Self, Self::Rejection> {
        let token = parts.headers.get("x-genesis-token").map(|v| v.as_bytes()).unwrap_or(b"");
        Ok(Caller(if ct_eq(token, s.token.as_bytes()) { Actor::Owner } else { Actor::Viewer }))
    }
}

impl Caller {
    /// May the caller do `action` in this world? Only [`authorize`] decides.
    fn may(&self, s: &Shared, action: &Action) -> Result<(), Fail> {
        authorize(self.0, action, &s.profile).map_err(Fail::denied)
    }
}

/// Only this computer. Who may do what is up to each handler.
async fn guard(State(s): State<AppState>, req: Request, next: Next) -> Response {
    let host = req.headers().get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("");
    if !s.allowed_hosts.iter().any(|a| a == host) {
        return Fail::new(StatusCode::FORBIDDEN, "доступ только с этого компьютера по адресу 127.0.0.1")
            .into_response();
    }
    let mut resp = next.run(req).await;
    // The body limit answers in plain English text; errors are JSON.
    if resp.status() == StatusCode::PAYLOAD_TOO_LARGE {
        resp = Fail::new(StatusCode::PAYLOAD_TOO_LARGE, "тело запроса больше 2 МБ").into_response();
    }
    let h = resp.headers_mut();
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert("x-frame-options", HeaderValue::from_static("DENY"));
    if !h.contains_key(header::CACHE_CONTROL) {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    resp
}

fn asset(content_type: &'static str, bytes: &'static [u8]) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    // Pixi compiles shader helpers at run time, hence 'unsafe-eval'.
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; script-src 'self' 'unsafe-eval'; style-src 'self' 'unsafe-inline'; \
             img-src 'self' data: blob:; worker-src 'self' blob:; connect-src 'self'; frame-ancestors 'none'",
        ),
    );
    (headers, Body::from(bytes)).into_response()
}

async fn index(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(asset("text/html; charset=utf-8", crate::assets::INDEX_HTML))
}

async fn app_js(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(asset("text/javascript; charset=utf-8", crate::assets::APP_JS))
}

async fn app_css(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(asset("text/css; charset=utf-8", crate::assets::APP_CSS))
}

async fn favicon(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn health(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(Json(serde_json::json!({"ok": true})).into_response())
}

fn binary(bytes: Vec<u8>) -> Response {
    ([(header::CONTENT_TYPE, "application/octet-stream")], bytes).into_response()
}

async fn world(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(Json(s.info.clone()).into_response())
}

async fn manifest(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(Json(s.manifest.clone()).into_response())
}

async fn openapi(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(([(header::CONTENT_TYPE, "application/json")], OPENAPI).into_response())
}

async fn terrain(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(binary(s.terrain_bin.clone()))
}

async fn layer_food(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(binary(s.live().food.clone()))
}

async fn layer_trail(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(binary(s.live().trail.clone()))
}

async fn state(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(Json(s.live().frame.clone()).into_response())
}

/// Server-sent events: `frame` at most ten times a second, `events`
/// with everything new since the previous message.
async fn stream_handler(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let rx = s.notify.subscribe();
    let last_id = s.live().events.back().map_or(0, |e| e.id);
    let start = (rx, last_id, None::<Instant>, s);
    let messages = stream::unfold(start, |(mut rx, mut last_id, last_sent, s)| async move {
        if let Some(sent) = last_sent {
            if rx.changed().await.is_err() {
                return None;
            }
            let gap = Duration::from_millis(100).saturating_sub(sent.elapsed());
            if !gap.is_zero() {
                tokio::time::sleep(gap).await;
            }
        }
        rx.borrow_and_update();
        let (frame, events) = {
            let live = s.live();
            let new: Vec<EventOut> = live.events.iter().filter(|e| e.id > last_id).cloned().collect();
            (serde_json::to_string(&live.frame).unwrap_or_default(), new)
        };
        let mut out = vec![SseEvent::default().event("frame").data(frame)];
        if let Some(e) = events.last() {
            last_id = e.id;
            out.push(SseEvent::default().event("events").data(serde_json::to_string(&events).unwrap_or_default()));
        }
        Some((out, (rx, last_id, Some(Instant::now()), s)))
    });
    let flat = messages.flat_map(|batch| stream::iter(batch.into_iter().map(Ok::<_, Infallible>)));
    Ok(Sse::new(flat).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))).into_response())
}

fn param<T: std::str::FromStr>(q: &HashMap<String, String>, key: &str, default: T) -> Result<T, Fail> {
    match q.get(key) {
        None => Ok(default),
        Some(v) => v.parse().map_err(|_| Fail::new(StatusCode::BAD_REQUEST, format!("неверный параметр {key}"))),
    }
}

fn path_id(id: Result<Path<u64>, PathRejection>) -> Result<u64, Fail> {
    id.map(|Path(id)| id).map_err(|_| Fail::new(StatusCode::BAD_REQUEST, "номер должен быть целым числом"))
}

async fn events(State(s): State<AppState>, who: Caller, Query(q): Query<HashMap<String, String>>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let after: u64 = param(&q, "after", 0)?;
    let min: u8 = param(&q, "min_importance", 1)?;
    let limit: usize = param(&q, "limit", 200)?.clamp(1, 1000);
    let live = s.live();
    let picked: Vec<EventOut> = live.events.iter().filter(|e| e.id > after && e.importance >= min).cloned().collect();
    let skip = picked.len().saturating_sub(limit);
    Ok(Json(serde_json::json!({ "events": &picked[skip..] })).into_response())
}

async fn why(State(s): State<AppState>, who: Caller, id: Result<Path<u64>, PathRejection>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let id = path_id(id)?;
    let live = s.live();
    let Some(event) = live.event(id).cloned() else {
        return Err(Fail::new(StatusCode::NOT_FOUND, "этого события нет в памяти программы"));
    };
    let mut chain = Vec::new();
    let mut next = event.cause;
    while let Some(c) = next {
        let Some(e) = live.event(c) else { break };
        chain.push(e.clone());
        next = e.cause;
        if chain.len() >= 20 {
            break;
        }
    }
    let facts = live.facts.get(&id).cloned().unwrap_or_default();
    Ok(Json(WhyOut { event, chain, facts }).into_response())
}

async fn agent(State(s): State<AppState>, who: Caller, id: Result<Path<u64>, PathRejection>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let id = path_id(id)?;
    let live = s.live();
    let Some(mut detail) = live.agents.get(&id).cloned() else {
        return Err(Fail::new(StatusCode::NOT_FOUND, "такого агента не было"));
    };
    detail.recent_events = live.by_agent.get(&id).map(|l| l.iter().cloned().collect()).unwrap_or_default();
    Ok(Json(detail).into_response())
}

async fn track(State(s): State<AppState>, who: Caller, Query(q): Query<HashMap<String, String>>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let live = s.live();
    let (Some(first), Some(last)) = (live.track.front().map(|t| t.tick), live.track.back().map(|t| t.tick)) else {
        return Ok(Json(TrackOut { from: 0, to: 0, agents: vec![], frames: vec![] }).into_response());
    };
    let from: u64 = param(&q, "from", last.saturating_sub(1439))?.clamp(first, last);
    let to: u64 = param(&q, "to", last)?.clamp(from, last).min(from + 1439);
    let start = (from - first) as usize;
    let ticks: Vec<_> = live.track.iter().skip(start).take((to - from + 1) as usize).collect();
    let mut agents: Vec<u64> = ticks.iter().flat_map(|t| t.agents.iter().map(|a| a.0)).collect();
    agents.sort_unstable();
    agents.dedup();
    // Each tick lists its agents by ascending id.
    let frames = ticks
        .iter()
        .map(|t| {
            agents
                .iter()
                .map(|id| match t.agents.binary_search_by_key(id, |a| a.0) {
                    Ok(i) => {
                        let (_, x, y, asleep) = t.agents[i];
                        [x, y, i32::from(asleep)]
                    }
                    Err(_) => [0, 0, 2],
                })
                .collect()
        })
        .collect();
    // The simulation needs the lock every tick: megabytes of JSON are
    // written without it.
    drop(live);
    Ok(Json(TrackOut { from, to, agents, frames }).into_response())
}

/// Not JSON at all is 400; JSON of the wrong shape (unknown type, missing
/// field, a fraction instead of an integer) is 422, like other wrong values.
fn parse_json<T: for<'de> Deserialize<'de>>(body: &Bytes) -> Result<T, Fail> {
    let v: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| Fail::new(StatusCode::BAD_REQUEST, "тело запроса — не JSON"))?;
    serde_json::from_value(v)
        .map_err(|_| Fail::bad("запрос не по договору: проверьте поля и их типы по docs/api-v1.md"))
}

async fn control(State(s): State<AppState>, who: Caller, body: Bytes) -> Reply {
    who.may(&s, &Action::ControlClock)?;
    let v: serde_json::Value = parse_json(&body)?;
    let c = match v.get("action").and_then(|a| a.as_str()) {
        // Pause and resume also drop what is left of a step.
        Some("pause") => s.set_control(|c| {
            c.paused = true;
            c.steps = 0;
        }),
        Some("resume") => s.set_control(|c| {
            c.paused = false;
            c.steps = 0;
        }),
        Some("speed") => {
            let pace = match v.get("speed") {
                Some(serde_json::Value::String(m)) if m == "max" => Pace::Max,
                Some(n) => match n.as_f64() {
                    Some(x) if x.is_finite() && (0.1..=1_000_000.0).contains(&x) => Pace::Speed(x),
                    _ => return Err(Fail::bad("скорость должна быть от 0,1 до 1 000 000 или \"max\"")),
                },
                None => return Err(Fail::bad("не указана скорость")),
            };
            s.set_control(|c| c.pace = pace)
        }
        Some("step") => {
            let ticks = match v.get("ticks") {
                None => 1,
                Some(n) => match n.as_u64() {
                    Some(t) if (1..=MAX_STEP_TICKS).contains(&t) => t,
                    _ => return Err(Fail::bad("ticks должно быть целым числом от 1 до 1440")),
                },
            };
            s.add_steps(ticks).ok_or_else(|| Fail::new(StatusCode::CONFLICT, "шаг возможен только на паузе"))?
        }
        _ => return Err(Fail::bad("action должен быть pause, resume, speed или step")),
    };
    let (requested, max) = match c.pace {
        Pace::Max => (0.0, true),
        Pace::Speed(x) => (x, false),
    };
    Ok(Json(ControlOut { paused: c.paused, speed: ControlSpeed { requested, max } }).into_response())
}

/// A cell on the map, or a message saying it is not.
fn cell(s: &Shared, x: i64, y: i64) -> Result<(i32, i32), String> {
    let t = &s.terrain;
    match (i32::try_from(x), i32::try_from(y)) {
        (Ok(xi), Ok(yi)) if t.in_bounds(xi, yi) => Ok((xi, yi)),
        _ => Err(format!("место ({x}, {y}) вне карты {}×{}", t.width(), t.height())),
    }
}

/// Land cells in the square of `radius` around a cell, as the core counts them.
fn land_around(s: &Shared, x: i32, y: i32, radius: i64) -> Result<u64, String> {
    if !(0..=16).contains(&radius) {
        return Err("радиус должен быть от 0 до 16 клеток".into());
    }
    let (t, r) = (&s.terrain, radius as i32);
    let land = (y - r..=y + r)
        .flat_map(|cy| (x - r..=x + r).map(move |cx| (cx, cy)))
        .filter(|(cx, cy)| t.in_bounds(*cx, *cy) && !t.is_basin(*cx, *cy))
        .count();
    if land == 0 {
        return Err("в этом месте нет суши: еда бывает только на суше".into());
    }
    Ok(land as u64)
}

/// Checks a command against the core's limits and describes it.
fn check_command(s: &Shared, live: &Live, c: &CommandIn) -> Result<(WorldCommand, String), String> {
    match *c {
        CommandIn::AddFood { x, y, radius, units } => {
            let (xi, yi) = cell(s, x, y)?;
            let land = land_around(s, xi, yi, radius)?;
            if !(1..=250).contains(&units) {
                return Err("количество еды должно быть от 1 до 250 единиц".into());
            }
            let cmd = WorldCommand::AddFood { x: xi, y: yi, radius: radius as u8, units: units as u16 };
            if radius == 0 {
                return Ok((cmd, format!("Добавить {units} ед. еды на клетку ({x}, {y})")));
            }
            let cells = text::plural(land, "клетку", "клетки", "клеток");
            Ok((cmd, format!("Добавить по {units} ед. еды на {land} {cells} суши вокруг ({x}, {y})")))
        }
        CommandIn::SetRegrowth { percent } => {
            if !(0..=1000).contains(&percent) {
                return Err("рост растений должен быть от 0 до 1000 %".into());
            }
            let what = if percent == 0 {
                " (засуха: съеденные растения не отрастают)".to_string()
            } else {
                String::new()
            };
            let cmd = WorldCommand::SetRegrowth { percent: percent as u16 };
            let now = live.regrowth_percent;
            Ok((cmd, format!("Рост растений: {percent} % от обычного, сейчас {now} %{what}")))
        }
        CommandIn::ClearFood { x, y, radius } => {
            let (xi, yi) = cell(s, x, y)?;
            let land = land_around(s, xi, yi, radius)?;
            let cmd = WorldCommand::ClearFood { x: xi, y: yi, radius: radius as u8 };
            if radius == 0 {
                return Ok((cmd, format!("Убрать еду с клетки ({x}, {y})")));
            }
            // «с 1 клетки», «с 3 клеток», «с 21 клетки».
            let cells = text::plural(land, "клетки", "клеток", "клеток");
            Ok((cmd, format!("Убрать еду с {land} {cells} суши вокруг ({x}, {y})")))
        }
        CommandIn::SpawnAgent { x, y } => {
            let (xi, yi) = cell(s, x, y)?;
            if s.terrain.is_basin(xi, yi) {
                return Err(text::reject_reason(RejectReason::NotLand));
            }
            if live.frame.alive >= MAX_AGENTS {
                return Err(text::reject_reason(RejectReason::TooMany));
            }
            Ok((WorldCommand::SpawnAgent { x: xi, y: yi }, format!("Новый агент в клетке ({x}, {y})")))
        }
        CommandIn::TendAgent { agent, need } => {
            let alive = u64::try_from(agent).ok().and_then(|id| live.agents.get(&id)).is_some_and(|a| a.alive);
            if !alive {
                return Err(text::reject_reason(RejectReason::NoSuchAgent));
            }
            let id = genesis_core::EntityId(agent as u64);
            let summary = match need {
                NeedIn::Hunger => format!("Накормить агента {id}"),
                NeedIn::Thirst => format!("Напоить агента {id}"),
                NeedIn::Energy => format!("Дать отдохнуть агенту {id}"),
            };
            Ok((WorldCommand::TendAgent { agent: id, need: need.into() }, summary))
        }
    }
}

async fn create_proposal(State(s): State<AppState>, who: Caller, body: Bytes) -> Reply {
    let p: ProposalIn = parse_json(&body)?;
    who.may(&s, &Action::Propose(p.command.kind()))?;
    let mut live = s.live();
    let (_, summary) = check_command(&s, &live, &p.command).map_err(Fail::bad)?;
    let id = live.next_proposal;
    live.next_proposal += 1;
    let out = ProposalOut { id, command: p.command, summary, status: "pending", command_id: None, result: None };
    live.proposals.push_back(out.clone());
    while live.proposals.len() > PROPOSALS_KEPT {
        live.proposals.pop_front();
    }
    Ok((StatusCode::CREATED, Json(out)).into_response())
}

async fn list_proposals(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let live = s.live();
    let list: Vec<&ProposalOut> = live.proposals.iter().collect();
    Ok(Json(serde_json::json!({ "proposals": list })).into_response())
}

async fn confirm(State(s): State<AppState>, who: Caller, id: Result<Path<u64>, PathRejection>) -> Reply {
    let id = path_id(id)?;
    let rx = {
        let mut live = s.live();
        let Some(p) = live.proposals.iter().find(|p| p.id == id).cloned() else {
            return Err(Fail::new(StatusCode::NOT_FOUND, "такого предложения нет"));
        };
        who.may(&s, &Action::Confirm(p.command.kind()))?;
        if p.status != "pending" {
            return Err(Fail::new(StatusCode::CONFLICT, "предложение уже подтверждено или отменено"));
        }
        let (command, _) = check_command(&s, &live, &p.command).map_err(Fail::bad)?;
        if let Some(p) = live.proposals.iter_mut().find(|p| p.id == id) {
            p.status = "queued";
        }
        let (tx, rx) = oneshot::channel();
        live.confirmed.push(Confirmed { proposal: id, command, reply: tx });
        rx
    };
    s.wake.fetch_add(1, Ordering::SeqCst);
    // The simulation thread assigns the command number within ~50 ms.
    let command_id = tokio::time::timeout(Duration::from_secs(5), rx).await.ok().and_then(Result::ok);
    let live = s.live();
    let Some(mut out) = live.proposals.iter().find(|p| p.id == id).cloned() else {
        return Err(Fail::new(StatusCode::NOT_FOUND, "предложение уже удалено из списка"));
    };
    if out.command_id.is_none() {
        out.command_id = command_id;
    }
    Ok(Json(out).into_response())
}

async fn reject(State(s): State<AppState>, who: Caller, id: Result<Path<u64>, PathRejection>) -> Reply {
    who.may(&s, &Action::Reject)?;
    let id = path_id(id)?;
    let mut live = s.live();
    let Some(p) = live.proposals.iter_mut().find(|p| p.id == id) else {
        return Err(Fail::new(StatusCode::NOT_FOUND, "такого предложения нет"));
    };
    if p.status != "pending" {
        return Err(Fail::new(StatusCode::CONFLICT, "предложение уже подтверждено или отменено"));
    }
    p.status = "rejected";
    Ok(Json(p.clone()).into_response())
}
