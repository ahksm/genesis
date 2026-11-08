//! HTTP API v1 and the embedded page. See docs/api-v1.md.

use crate::live::{Confirmed, PROPOSALS_KEPT, Shared};
use crate::model::*;
use crate::text;
use axum::body::{Body, Bytes};
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::stream::{self, Stream, StreamExt};
use genesis_core::WorldCommand;
use genesis_runtime::Pace;
use serde::Deserialize;
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

type AppState = Arc<Shared>;

pub fn router(shared: AppState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/index.html", get(index))
        .route("/app.js", get(app_js))
        .route("/app.css", get(app_css))
        .route("/favicon.ico", get(|| async { StatusCode::NO_CONTENT }))
        .route("/v1/health", get(|| async { Json(serde_json::json!({"ok": true})) }))
        .route("/v1/world", get(world))
        .route("/v1/terrain", get(terrain))
        .route("/v1/layers/food", get(layer_food))
        .route("/v1/layers/trail", get(layer_trail))
        .route("/v1/state", get(state))
        .route("/v1/stream", get(stream_handler))
        .route("/v1/events", get(events))
        .route("/v1/events/{id}/why", get(why))
        .route("/v1/agents/{id}", get(agent))
        .route("/v1/track", get(track))
        .route("/v1/control", post(control))
        .route("/v1/proposals", get(list_proposals).post(create_proposal))
        .route("/v1/proposals/{id}/confirm", post(confirm))
        .route("/v1/proposals/{id}/reject", post(reject))
        .fallback(|| async { error(StatusCode::NOT_FOUND, "нет такого адреса") })
        .method_not_allowed_fallback(|| async {
            error(StatusCode::METHOD_NOT_ALLOWED, "этот адрес не принимает такой запрос")
        })
        .layer(middleware::from_fn_with_state(shared.clone(), guard))
        .with_state(shared)
}

fn error(code: StatusCode, message: &str) -> Response {
    (code, Json(serde_json::json!({ "error": message }))).into_response()
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Only this computer, and only with the token for changes.
async fn guard(State(s): State<AppState>, req: Request, next: Next) -> Response {
    let host = req.headers().get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("");
    if !s.allowed_hosts.iter().any(|a| a == host) {
        return error(StatusCode::FORBIDDEN, "доступ только с этого компьютера по адресу 127.0.0.1");
    }
    if req.method() != Method::GET && req.method() != Method::HEAD {
        let token = req.headers().get("x-genesis-token").map(|v| v.as_bytes()).unwrap_or(b"");
        if !ct_eq(token, s.token.as_bytes()) {
            return error(StatusCode::UNAUTHORIZED, "нет ключа доступа: откройте ссылку из окна программы genesis");
        }
    }
    let mut resp = next.run(req).await;
    // The body limit answers in plain English text; errors are JSON.
    if resp.status() == StatusCode::PAYLOAD_TOO_LARGE {
        resp = error(StatusCode::PAYLOAD_TOO_LARGE, "тело запроса больше 2 МБ");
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

async fn index() -> Response {
    asset("text/html; charset=utf-8", crate::assets::INDEX_HTML)
}

async fn app_js() -> Response {
    asset("text/javascript; charset=utf-8", crate::assets::APP_JS)
}

async fn app_css() -> Response {
    asset("text/css; charset=utf-8", crate::assets::APP_CSS)
}

fn binary(bytes: Vec<u8>) -> Response {
    ([(header::CONTENT_TYPE, "application/octet-stream")], bytes).into_response()
}

async fn world(State(s): State<AppState>) -> Json<WorldInfo> {
    Json(s.info.clone())
}

async fn terrain(State(s): State<AppState>) -> Response {
    binary(s.terrain_bin.clone())
}

async fn layer_food(State(s): State<AppState>) -> Response {
    binary(s.live().food.clone())
}

async fn layer_trail(State(s): State<AppState>) -> Response {
    binary(s.live().trail.clone())
}

async fn state(State(s): State<AppState>) -> Json<Frame> {
    Json(s.live().frame.clone())
}

/// Server-sent events: `frame` at most ten times a second, `events`
/// with everything new since the previous message.
async fn stream_handler(State(s): State<AppState>) -> Sse<impl Stream<Item = Result<SseEvent, Infallible>>> {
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
    let flat = messages.flat_map(|batch| stream::iter(batch.into_iter().map(Ok)));
    Sse::new(flat).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

#[allow(clippy::result_large_err)] // an early-return response
fn param<T: std::str::FromStr>(q: &HashMap<String, String>, key: &str, default: T) -> Result<T, Response> {
    match q.get(key) {
        None => Ok(default),
        Some(v) => v.parse().map_err(|_| error(StatusCode::BAD_REQUEST, &format!("неверный параметр {key}"))),
    }
}

async fn events(State(s): State<AppState>, Query(q): Query<HashMap<String, String>>) -> Response {
    let after: u64 = match param(&q, "after", 0) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let min: u8 = match param(&q, "min_importance", 1) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let limit: usize = match param(&q, "limit", 200) {
        Ok(v) => v.clamp(1, 1000),
        Err(r) => return r,
    };
    let live = s.live();
    let picked: Vec<EventOut> = live.events.iter().filter(|e| e.id > after && e.importance >= min).cloned().collect();
    let skip = picked.len().saturating_sub(limit);
    Json(serde_json::json!({ "events": &picked[skip..] })).into_response()
}

async fn why(State(s): State<AppState>, id: Result<Path<u64>, PathRejection>) -> Response {
    let Ok(Path(id)) = id else {
        return error(StatusCode::BAD_REQUEST, "номер должен быть целым числом");
    };
    let live = s.live();
    let Some(event) = live.event(id).cloned() else {
        return error(StatusCode::NOT_FOUND, "этого события нет в памяти программы");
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
    Json(WhyOut { event, chain, facts }).into_response()
}

async fn agent(State(s): State<AppState>, id: Result<Path<u64>, PathRejection>) -> Response {
    let Ok(Path(id)) = id else {
        return error(StatusCode::BAD_REQUEST, "номер должен быть целым числом");
    };
    let live = s.live();
    let Some(mut detail) = live.agents.get(&id).cloned() else {
        return error(StatusCode::NOT_FOUND, "такого агента не было");
    };
    detail.recent_events = live.by_agent.get(&id).map(|l| l.iter().cloned().collect()).unwrap_or_default();
    Json(detail).into_response()
}

async fn track(State(s): State<AppState>, Query(q): Query<HashMap<String, String>>) -> Response {
    let live = s.live();
    let (Some(first), Some(last)) = (live.track.front().map(|t| t.tick), live.track.back().map(|t| t.tick)) else {
        return Json(TrackOut { from: 0, to: 0, agents: vec![], frames: vec![] }).into_response();
    };
    let from: u64 = match param(&q, "from", last.saturating_sub(1439)) {
        Ok(v) => v.clamp(first, last),
        Err(r) => return r,
    };
    let to: u64 = match param(&q, "to", last) {
        Ok(v) => v.clamp(from, last).min(from + 1439),
        Err(r) => return r,
    };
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
    Json(TrackOut { from, to, agents, frames }).into_response()
}

/// Not JSON at all is 400; JSON of the wrong shape (unknown type, missing
/// field, a fraction instead of an integer) is 422, like other wrong values.
#[allow(clippy::result_large_err)] // an early-return response
fn parse_json<T: for<'de> Deserialize<'de>>(body: &Bytes) -> Result<T, Response> {
    let v: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| error(StatusCode::BAD_REQUEST, "тело запроса — не JSON"))?;
    serde_json::from_value(v).map_err(|_| {
        error(StatusCode::UNPROCESSABLE_ENTITY, "запрос не по договору: проверьте поля и их типы по docs/api-v1.md")
    })
}

async fn control(State(s): State<AppState>, body: Bytes) -> Response {
    let v: serde_json::Value = match parse_json(&body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let c = match v.get("action").and_then(|a| a.as_str()) {
        Some("pause") => s.set_control(|c| c.paused = true),
        Some("resume") => s.set_control(|c| c.paused = false),
        Some("speed") => {
            let pace = match v.get("speed") {
                Some(serde_json::Value::String(m)) if m == "max" => Pace::Max,
                Some(n) => match n.as_f64() {
                    Some(x) if x.is_finite() && (0.1..=1_000_000.0).contains(&x) => Pace::Speed(x),
                    _ => {
                        return error(
                            StatusCode::UNPROCESSABLE_ENTITY,
                            "скорость должна быть от 0,1 до 1 000 000 или \"max\"",
                        );
                    }
                },
                None => return error(StatusCode::UNPROCESSABLE_ENTITY, "не указана скорость"),
            };
            s.set_control(|c| c.pace = pace)
        }
        _ => return error(StatusCode::UNPROCESSABLE_ENTITY, "action должен быть pause, resume или speed"),
    };
    let (requested, max) = match c.pace {
        Pace::Max => (0.0, true),
        Pace::Speed(x) => (x, false),
    };
    Json(ControlOut { paused: c.paused, speed: ControlSpeed { requested, max } }).into_response()
}

/// Checks a command against the core's limits and describes it.
fn check_command(s: &Shared, c: &CommandIn, regrowth_now: u16) -> Result<(WorldCommand, String), String> {
    match *c {
        CommandIn::AddFood { x, y, radius, units } => {
            let t = &s.terrain;
            let (Ok(xi), Ok(yi)) = (i32::try_from(x), i32::try_from(y)) else {
                return Err("место вне карты".into());
            };
            if !t.in_bounds(xi, yi) {
                return Err(format!("место ({x}, {y}) вне карты {}×{}", t.width(), t.height()));
            }
            if !(0..=16).contains(&radius) {
                return Err("радиус должен быть от 0 до 16 клеток".into());
            }
            if !(1..=250).contains(&units) {
                return Err("количество еды должно быть от 1 до 250 единиц".into());
            }
            let r = radius as i32;
            let land = (yi - r..=yi + r)
                .flat_map(|cy| (xi - r..=xi + r).map(move |cx| (cx, cy)))
                .filter(|(cx, cy)| t.in_bounds(*cx, *cy) && !t.is_basin(*cx, *cy))
                .count();
            if land == 0 {
                return Err("в этом месте нет суши: еда кладётся только на сушу".into());
            }
            let cmd = WorldCommand::AddFood { x: xi, y: yi, radius: radius as u8, units: units as u16 };
            if radius == 0 {
                return Ok((cmd, format!("Добавить {units} ед. еды на клетку ({x}, {y})")));
            }
            let cells = text::plural(land as u64, "клетку", "клетки", "клеток");
            Ok((cmd, format!("Добавить по {units} ед. еды на {land} {cells} суши вокруг ({x}, {y})")))
        }
        CommandIn::SetRegrowth { percent } => {
            if !(0..=1000).contains(&percent) {
                return Err("рост растений должен быть от 0 до 1000 %".into());
            }
            let what = if percent == 0 {
                " (засуха: растения не растут)".to_string()
            } else {
                String::new()
            };
            let cmd = WorldCommand::SetRegrowth { percent: percent as u16 };
            Ok((cmd, format!("Рост растений: {percent} % от обычного, сейчас {regrowth_now} %{what}")))
        }
    }
}

async fn create_proposal(State(s): State<AppState>, body: Bytes) -> Response {
    let p: ProposalIn = match parse_json(&body) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let mut live = s.live();
    let summary = match check_command(&s, &p.command, live.regrowth_percent) {
        Ok((_, summary)) => summary,
        Err(m) => return error(StatusCode::UNPROCESSABLE_ENTITY, &m),
    };
    let id = live.next_proposal;
    live.next_proposal += 1;
    let out = ProposalOut { id, command: p.command, summary, status: "pending", command_id: None, result: None };
    live.proposals.push_back(out.clone());
    while live.proposals.len() > PROPOSALS_KEPT {
        live.proposals.pop_front();
    }
    (StatusCode::CREATED, Json(out)).into_response()
}

async fn list_proposals(State(s): State<AppState>) -> Response {
    let live = s.live();
    let list: Vec<&ProposalOut> = live.proposals.iter().collect();
    Json(serde_json::json!({ "proposals": list })).into_response()
}

async fn confirm(State(s): State<AppState>, id: Result<Path<u64>, PathRejection>) -> Response {
    let Ok(Path(id)) = id else {
        return error(StatusCode::BAD_REQUEST, "номер должен быть целым числом");
    };
    let rx = {
        let mut live = s.live();
        let regrowth = live.regrowth_percent;
        let Some(p) = live.proposals.iter().find(|p| p.id == id).cloned() else {
            return error(StatusCode::NOT_FOUND, "такого предложения нет");
        };
        if p.status != "pending" {
            return error(StatusCode::CONFLICT, "предложение уже подтверждено или отменено");
        }
        let command = match check_command(&s, &p.command, regrowth) {
            Ok((c, _)) => c,
            Err(m) => return error(StatusCode::UNPROCESSABLE_ENTITY, &m),
        };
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
        return error(StatusCode::NOT_FOUND, "предложение уже удалено из списка");
    };
    if out.command_id.is_none() {
        out.command_id = command_id;
    }
    Json(out).into_response()
}

async fn reject(State(s): State<AppState>, id: Result<Path<u64>, PathRejection>) -> Response {
    let Ok(Path(id)) = id else {
        return error(StatusCode::BAD_REQUEST, "номер должен быть целым числом");
    };
    let mut live = s.live();
    let Some(p) = live.proposals.iter_mut().find(|p| p.id == id) else {
        return error(StatusCode::NOT_FOUND, "такого предложения нет");
    };
    if p.status != "pending" {
        return error(StatusCode::CONFLICT, "предложение уже подтверждено или отменено");
    }
    p.status = "rejected";
    Json(p.clone()).into_response()
}
