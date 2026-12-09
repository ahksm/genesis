//! HTTP API v1 and the embedded page. See docs/api-v1.md and
//! docs/openapi-v1.json.
//!
//! Every handler names its [`Action`] and asks [`authorize`]: the owner is
//! whoever sends the key of this launch, everyone else is a viewer.

use crate::live::{
    CHRONICLE_DEFAULT, CHRONICLE_LIMIT, Confirmed, LAYER_DAYS, LAYER_INFECTIONS, LAYER_MAX_DAYS, Live, MAX_STATS_DAYS,
    MAX_STEP_TICKS, PROPOSALS_KEPT, Shared, TRACK_ABSENT,
};
use crate::map::{COARSE_ABSENT, COARSE_FULL, COARSE_MAX_SIDE, COARSE_RELIEF, LIVE_MAX_CHUNKS, Reader, chunk_in_world};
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
use genesis_core::chunk::chunk_of;
use genesis_core::{
    ChunkPos, DEATH_BANDS, DayStats, DeathCause, EntityId, Health, LifeStage, MAX_AGENTS, MAX_COORD, Now,
    PYRAMID_BANDS, RejectReason, SimTime, Stage, TICKS_PER_DAY, WorldCommand,
};
use genesis_runtime::Pace;
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};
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
        ("/v1/map/discovered", Method::GET, get(map_discovered)),
        ("/v1/map/chunk/{cx}/{cy}", Method::GET, get(map_chunk)),
        ("/v1/map/live", Method::GET, get(map_live)),
        ("/v1/map/coarse", Method::GET, get(map_coarse)),
        ("/v1/layers/disease", Method::GET, get(layer_disease)),
        ("/v1/state", Method::GET, get(state)),
        ("/v1/stream", Method::GET, get(stream_handler)),
        ("/v1/events", Method::GET, get(events)),
        ("/v1/events/{id}/why", Method::GET, get(why)),
        ("/v1/agents/{id}", Method::GET, get(agent)),
        ("/v1/agents/{id}/story", Method::GET, get(story)),
        ("/v1/agents/{id}/tree", Method::GET, get(tree)),
        ("/v1/agents/{id}/dossier", Method::GET, get(dossier)),
        ("/v1/agents/{id}/decisions", Method::GET, get(decisions)),
        ("/v1/lineages", Method::GET, get(lineages)),
        ("/v1/track", Method::GET, get(track)),
        ("/v1/stats", Method::GET, get(stats)),
        ("/v1/chronicle", Method::GET, get(chronicle)),
        ("/v1/species", Method::GET, get(species)),
        ("/v1/fauna/at", Method::GET, get(fauna_at)),
        ("/v1/fauna/map", Method::GET, get(fauna_map)),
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
    app.fallback(|| async { Fail::new(StatusCode::NOT_FOUND, "no such address") })
        .method_not_allowed_fallback(|| async {
            Fail::new(StatusCode::METHOD_NOT_ALLOWED, "this address does not take such a request")
        })
        .layer(middleware::from_fn_with_state(shared.clone(), guard))
        .with_state(shared)
}

/// An error answer: `{"error": "<text>"}`; a refusal by the publication
/// profile also says `"type": "disabled-by-publication-profile"`, and a
/// chunk nobody has seen `"type": "undiscovered"`.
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

    /// A wrong address or query parameter.
    fn request(message: impl Into<String>) -> Self {
        Fail::new(StatusCode::BAD_REQUEST, message)
    }

    /// A handler's worker stopped before it answered.
    fn broken() -> Self {
        Fail::new(StatusCode::INTERNAL_SERVER_ERROR, "could not build the answer")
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
        return Fail::new(StatusCode::FORBIDDEN, "access only from this computer at 127.0.0.1").into_response();
    }
    let mut resp = next.run(req).await;
    // The body limit answers in plain English text; errors are JSON.
    if resp.status() == StatusCode::PAYLOAD_TOO_LARGE {
        resp = Fail::new(StatusCode::PAYLOAD_TOO_LARGE, "request body over 2 MB").into_response();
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

/// Does the caller take a gzip answer (`Accept-Encoding`)? Every browser
/// does; a tool that does not say so gets the plain file.
fn accepts_gzip(headers: &HeaderMap) -> bool {
    let listed = headers.get_all(header::ACCEPT_ENCODING).iter().filter_map(|v| v.to_str().ok());
    listed.flat_map(|v| v.split(',')).any(|item| {
        let mut parts = item.split(';').map(str::trim);
        let name = parts.next().unwrap_or("");
        // `gzip;q=0` refuses it.
        let refused = parts.any(|p| {
            p.strip_prefix("q=").or_else(|| p.strip_prefix("Q=")).and_then(|q| q.trim().parse::<f32>().ok())
                == Some(0.0)
        });
        (name.eq_ignore_ascii_case("gzip") || name.eq_ignore_ascii_case("x-gzip")) && !refused
    })
}

/// A file of the page. `packed` is the same file compressed with gzip,
/// for a caller that accepts it.
fn asset(content_type: &'static str, bytes: &'static [u8], packed: Option<(&'static [u8], &HeaderMap)>) -> Response {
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
    let mut body = bytes;
    if let Some((gz, asked)) = packed {
        headers.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
        if accepts_gzip(asked) {
            headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
            body = gz;
        }
    }
    (headers, Body::from(body)).into_response()
}

async fn index(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(asset("text/html; charset=utf-8", crate::assets::INDEX_HTML, None))
}

async fn app_js(State(s): State<AppState>, who: Caller, headers: HeaderMap) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let packed = Some((crate::assets::APP_JS_GZ, &headers));
    Ok(asset("text/javascript; charset=utf-8", crate::assets::APP_JS, packed))
}

async fn app_css(State(s): State<AppState>, who: Caller, headers: HeaderMap) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let packed = Some((crate::assets::APP_CSS_GZ, &headers));
    Ok(asset("text/css; charset=utf-8", crate::assets::APP_CSS, packed))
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
    // `map.reveal` is this caller's own: the owner, where the profile
    // leaves «Показать всю местность» on.
    let mut info = s.info.clone();
    info.map.reveal = who.may(&s, &Action::RevealTerrain).is_ok();
    Ok(Json(info).into_response())
}

async fn manifest(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(Json(s.manifest.clone()).into_response())
}

async fn openapi(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(([(header::CONTENT_TYPE, "application/json")], OPENAPI).into_response())
}

/// An integer as addresses and queries of the map write it: `-?\d+`.
/// One too long for a number is as far away as a number can be.
fn int(text: &str) -> Option<i64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(text.parse().unwrap_or(if text.starts_with('-') { i64::MIN } else { i64::MAX }))
}

/// `cx:cy`.
fn chunk_pair(text: &str) -> Option<(i64, i64)> {
    let (cx, cy) = text.split_once(':')?;
    Some((int(cx)?, int(cy)?))
}

/// A chunk of the world, or 400: chunks further than `MAX_COORD` patches
/// from the origin do not exist.
fn chunk_at(cx: i64, cy: i64) -> Result<ChunkPos, Fail> {
    if !chunk_in_world(cx, cy) {
        return Err(Fail::request("square too far from the start"));
    }
    Ok(ChunkPos { cy: cy as i32, cx: cx as i32 })
}

/// The caller asked for ground nobody has seen yet (`reveal=1`).
fn asked_reveal(q: &HashMap<String, String>) -> bool {
    q.get("reveal").is_some_and(|v| v == "1")
}

/// The fog rule of the live and coarse routes: ground nobody has seen is
/// served to a caller who asks `reveal=1` and may ([`Action::RevealTerrain`]).
/// Asking without the right is not an error there: the chunk is left out.
fn reveals(s: &Shared, who: &Caller, q: &HashMap<String, String>) -> bool {
    asked_reveal(q) && who.may(s, &Action::RevealTerrain).is_ok()
}

/// Runs `f` where making a chunk (about a millisecond each) does not hold
/// up other requests.
async fn off_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, Fail> {
    tokio::task::spawn_blocking(f).await.map_err(|_| Fail::broken())
}

/// `GET /v1/map/discovered`: what has been seen, by chunk.
async fn map_discovered(State(s): State<AppState>, who: Caller, Query(q): Query<HashMap<String, String>>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let since = match q.get("since") {
        None => None,
        // A version too long for a number is a version from the future.
        Some(v) if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) => Some(v.parse().unwrap_or(u64::MAX)),
        Some(_) => return Err(Fail::request("invalid parameter since")),
    };
    let after = match q.get("after") {
        None => None,
        Some(v) => {
            let (cx, cy) = chunk_pair(v).ok_or_else(|| Fail::request("invalid parameter after"))?;
            let near = |v: i64| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
            Some(ChunkPos { cy: near(cy), cx: near(cx) })
        }
    };
    let out = s.live().ground.discovered(since, after);
    Ok(Json(out).into_response())
}

/// `GET /v1/map/chunk/{cx}/{cy}`: the untouched ground of one chunk.
async fn map_chunk(
    State(s): State<AppState>,
    who: Caller,
    at: Result<Path<(String, String)>, PathRejection>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let (cx, cy) = at
        .ok()
        .and_then(|Path((cx, cy))| Some((int(&cx)?, int(&cy)?)))
        .ok_or_else(|| Fail::request("the square number must be a whole number"))?;
    let pos = chunk_at(cx, cy)?;
    // The fog rule: a chunk nobody has seen is for a caller who asks
    // `reveal=1` and may see it.
    if !s.live().discovered(pos) {
        if !asked_reveal(&q) {
            let message = "nobody has seen this ground yet".to_string();
            return Err(Fail { status: StatusCode::FORBIDDEN, message, kind: Some("undiscovered") });
        }
        who.may(&s, &Action::RevealTerrain)?;
    }
    // The untouched ground of a world never changes: a page that has the
    // chunk asks only whether it is still the same.
    let etag = s.ground.etag(pos);
    let tag = HeaderValue::from_str(&etag).map_err(|_| Fail::broken())?;
    let no_cache = HeaderValue::from_static("no-cache");
    let same = headers.get_all(header::IF_NONE_MATCH).iter().filter_map(|v| v.to_str().ok()).any(|v| {
        v.split(',').map(str::trim).any(|t| t == etag || t.strip_prefix("W/") == Some(etag.as_str()) || t == "*")
    });
    if same {
        return Ok((StatusCode::NOT_MODIFIED, [(header::ETAG, tag), (header::CACHE_CONTROL, no_cache)]).into_response());
    }
    let ground = s.clone();
    let mut resp = binary(off_thread(move || ground.ground.encode_chunk(pos)).await?);
    resp.headers_mut().insert(header::ETAG, tag);
    resp.headers_mut().insert(header::CACHE_CONTROL, no_cache);
    Ok(resp)
}

/// `GET /v1/map/live?chunks=cx:cy,…`: food, water and trails of up to 16
/// chunks at one tick.
async fn map_live(State(s): State<AppState>, who: Caller, Query(q): Query<HashMap<String, String>>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let wrong = || Fail::request(format!("chunks: 1 to {LIVE_MAX_CHUNKS} squares as cx:cy, separated by commas"));
    let raw = q.get("chunks").map_or("", String::as_str);
    let items: Vec<&str> = raw.split(',').collect();
    if raw.is_empty() || items.len() > LIVE_MAX_CHUNKS {
        return Err(wrong());
    }
    let pairs = items.into_iter().map(chunk_pair).collect::<Option<Vec<_>>>().ok_or_else(wrong)?;
    let asked = pairs.into_iter().map(|(cx, cy)| chunk_at(cx, cy)).collect::<Result<Vec<_>, _>>()?;
    let reveal = reveals(&s, &who, &q);
    // One tick for the whole answer: the handed-over state is read once.
    let ask = {
        let live = s.live();
        let served: Vec<ChunkPos> = asked.into_iter().filter(|pos| reveal || live.discovered(*pos)).collect();
        live.live_ask(&served)
    };
    let ground = s.clone();
    Ok(binary(off_thread(move || ground.ground.encode_live(&ask)).await?))
}

/// `GET /v1/map/coarse?cx0=&cy0=&w=&h=`: relief, water and plants of a
/// rectangle of chunks by blocks of 8 × 8 patches.
async fn map_coarse(State(s): State<AppState>, who: Caller, Query(q): Query<HashMap<String, String>>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let wrong = || Fail::request(format!("cx0, cy0 and w, h from 1 to {COARSE_MAX_SIDE} are needed"));
    let num = |key: &str| q.get(key).and_then(|v| int(v));
    let (Some(cx0), Some(cy0), Some(w), Some(h)) = (num("cx0"), num("cy0"), num("w"), num("h")) else {
        return Err(wrong());
    };
    if !(1..=COARSE_MAX_SIDE).contains(&w) || !(1..=COARSE_MAX_SIDE).contains(&h) {
        return Err(wrong());
    }
    // Both corners: every chunk of the rectangle exists.
    let first = chunk_at(cx0, cy0)?;
    chunk_at(cx0.saturating_add(w - 1), cy0.saturating_add(h - 1))?;
    let reveal = reveals(&s, &who, &q);
    let (w, h) = (w as u16, h as u16);
    let seen: BTreeSet<ChunkPos> = {
        let live = s.live();
        let rows = first.cy..first.cy + i32::from(h);
        rows.flat_map(|cy| (first.cx..first.cx + i32::from(w)).map(move |cx| ChunkPos { cy, cx }))
            .filter(|pos| live.discovered(*pos))
            .collect()
    };
    let ground = s.clone();
    let presence = move |pos: ChunkPos| match (seen.contains(&pos), reveal) {
        (true, _) => COARSE_FULL,
        (false, true) => COARSE_RELIEF,
        (false, false) => COARSE_ABSENT,
    };
    Ok(binary(off_thread(move || ground.ground.encode_coarse(first.cx, first.cy, w, h, presence)).await?))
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
        Some(v) => v.parse().map_err(|_| Fail::new(StatusCode::BAD_REQUEST, format!("invalid parameter {key}"))),
    }
}

fn path_id(id: Result<Path<u64>, PathRejection>) -> Result<u64, Fail> {
    id.map(|Path(id)| id).map_err(|_| Fail::new(StatusCode::BAD_REQUEST, "the number must be a whole number"))
}

async fn events(State(s): State<AppState>, who: Caller, Query(q): Query<HashMap<String, String>>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let after: u64 = param(&q, "after", 0)?;
    let min: u8 = param(&q, "min_importance", 1)?;
    let limit: usize = param(&q, "limit", 200)?.clamp(1, 1000);
    let live = s.live();
    // Deaths that the feed no longer holds come first: their ids are older.
    let old = live.deaths_before_feed(after).filter(|e| e.importance >= min);
    let picked: Vec<EventOut> =
        old.chain(live.events.iter().filter(|e| e.id > after && e.importance >= min)).cloned().collect();
    let skip = picked.len().saturating_sub(limit);
    Ok(Json(serde_json::json!({ "events": &picked[skip..] })).into_response())
}

async fn why(State(s): State<AppState>, who: Caller, id: Result<Path<u64>, PathRejection>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let id = path_id(id)?;
    let live = s.live();
    let Some(event) = live.event(id).cloned() else {
        return Err(Fail::new(StatusCode::NOT_FOUND, "this event is not in the program’s memory"));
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
        return Err(Fail::new(StatusCode::NOT_FOUND, "no such agent has lived"));
    };
    detail.recent_events = live.by_agent.get(&id).map(|l| l.iter().cloned().collect()).unwrap_or_default();
    detail.family = live.history.families.family(id, live.frame.tick, &s.catalog.life.stages);
    Ok(Json(detail).into_response())
}

async fn story(State(s): State<AppState>, who: Caller, id: Result<Path<u64>, PathRejection>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let id = path_id(id)?;
    let out = s.live().history.story_out(id);
    out.map(|o| Json(o).into_response()).ok_or_else(|| Fail::new(StatusCode::NOT_FOUND, "no such agent has lived"))
}

async fn dossier(State(s): State<AppState>, who: Caller, id: Result<Path<u64>, PathRejection>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let id = path_id(id)?;
    let out = crate::why::dossier(&s.live(), &s.catalog, id);
    out.map(|o| Json(o).into_response()).ok_or_else(|| Fail::new(StatusCode::NOT_FOUND, "no such agent"))
}

/// What an agent did and why, for ticks `from..=to` (at most a day; by
/// default the last hour). The last day comes from memory, older ticks
/// from the input log on disk.
async fn decisions(
    State(s): State<AppState>,
    who: Caller,
    id: Result<Path<u64>, PathRejection>,
    Query(q): Query<HashMap<String, String>>,
) -> Reply {
    use crate::why::{DECISIONS_MAX_TICKS, DecisionsOut, run_out, runs_of};
    who.may(&s, &Action::ViewWorld)?;
    let id = path_id(id)?;
    let (cal, last, kept_from, mut runs, marks) = {
        let live = s.live();
        if live.history.families.get(id).is_none() {
            return Err(Fail::new(StatusCode::NOT_FOUND, "no such agent"));
        }
        let Some(last) = live.decisions.last else {
            return Ok(Json(DecisionsOut { agent: id, from: 0, to: 0, runs: Vec::new() }).into_response());
        };
        let to: u64 = param(&q, "to", last)?.min(last);
        let from: u64 =
            param(&q, "from", to.saturating_sub(59))?.min(to).max(to.saturating_sub(DECISIONS_MAX_TICKS - 1));
        let kept_from = live.decisions.since.unwrap_or(last);
        let runs = live.decisions.runs(id, from.max(kept_from), to);
        (live.history.calendar(), (from, to), kept_from, runs, live.day_marks.clone())
    };
    let (from, to) = last;
    if from < kept_from {
        // Older than the memory: from the log on disk, without the lock.
        let upto = to.min(kept_from - 1);
        let rows = genesis_runtime::read_decisions(&s.root, from, upto, Some(EntityId(id)), &marks)
            .map_err(|e| Fail::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        let mut old = runs_of(rows.iter().map(|r| (r.tick, r.action, r.cause)));
        // A run that goes on past the memory's start is one run.
        if let (Some(a), Some(b)) = (old.last_mut(), runs.first())
            && a.to + 1 == b.from
            && a.cause == b.cause
            && crate::why::runs_of([(a.to, a.action, a.cause), (b.from, b.action, b.cause)]).len() == 1
        {
            a.to = b.to;
            runs.remove(0);
        }
        old.append(&mut runs);
        runs = old;
    }
    let runs = runs.iter().map(|r| run_out(&cal, r)).collect();
    Ok(Json(DecisionsOut { agent: id, from, to, runs }).into_response())
}

async fn tree(State(s): State<AppState>, who: Caller, id: Result<Path<u64>, PathRejection>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let id = path_id(id)?;
    let out = {
        let live = s.live();
        let cal = live.history.calendar();
        live.history.families.tree(id, live.frame.tick, &cal, &s.catalog.life.stages)
    };
    out.map(|o| Json(o).into_response()).ok_or_else(|| Fail::new(StatusCode::NOT_FOUND, "no such agent has lived"))
}

async fn lineages(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let out = {
        let live = s.live();
        let cal = live.history.calendar();
        live.history.families.lineages(live.frame.tick, &cal, &s.catalog.life.stages)
    };
    Ok(Json(out).into_response())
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
                        let (_, x, y, flags) = t.agents[i];
                        [x, y, i32::from(flags)]
                    }
                    Err(_) => [0, 0, i32::from(TRACK_ABSENT)],
                })
                .collect()
        })
        .collect();
    // The simulation needs the lock every tick: megabytes of JSON are
    // written without it.
    drop(live);
    Ok(Json(TrackOut { from, to, agents, frames }).into_response())
}

/// Which days `/v1/stats` answers with: by default the newest
/// [`MAX_STATS_DAYS`]; a range longer than that is cut after `from_day`
/// days.
fn stats_range(first: u64, last: u64, from: Option<u64>, to: Option<u64>) -> Result<(u64, u64), Fail> {
    let cap = MAX_STATS_DAYS - 1;
    let (from, to) = match (from, to) {
        (None, None) => (last.saturating_sub(cap).max(first), last),
        (None, Some(to)) => (to.saturating_sub(cap), to),
        (Some(from), None) => (from, from.saturating_add(cap)),
        (Some(from), Some(to)) => (from, to.min(from.saturating_add(cap))),
    };
    if from > to {
        return Err(Fail::new(StatusCode::BAD_REQUEST, "from_day cannot be greater than to_day"));
    }
    Ok((from, to))
}

/// Columns of daily records; `before` is the record of the day before
/// the first one (what was eaten until then), if any.
pub fn stats_out(
    species: Vec<PlantOut>,
    diseases: Vec<DiseaseOut>,
    weather_kinds: Vec<KindOut>,
    days: &[DayStats],
    before: Option<&DayStats>,
    first: Option<u64>,
    last: Option<u64>,
) -> StatsOut {
    let per_disease = vec![Vec::with_capacity(days.len()); diseases.len()];
    let columns = |n: usize| (0..n).map(|_| Vec::with_capacity(days.len())).collect::<Vec<_>>();
    let mut out = StatsOut {
        first_day: first,
        last_day: last,
        from_day: days.first().map(|d| d.day),
        to_day: days.last().map(|d| d.day),
        max_days: MAX_STATS_DAYS,
        food: vec![Vec::with_capacity(days.len()); species.len()],
        eaten: vec![Vec::with_capacity(days.len()); species.len()],
        species,
        weather_kinds,
        sick: per_disease.clone(),
        incubating: per_disease.clone(),
        immune: per_disease.clone(),
        infections: per_disease.clone(),
        recoveries: per_disease,
        diseases,
        deaths: DeathCause::ALL.iter().map(|c| (text::death_cause(*c).0, Vec::new())).collect(),
        stages: LifeStage::ALL
            .iter()
            .map(|s| KindOut { id: text::life_stage(*s).0, name: text::life_stage(*s).1 })
            .collect(),
        stage_female: columns(LifeStage::ALL.len()),
        stage_male: columns(LifeStage::ALL.len()),
        pyramid_bands: (0..PYRAMID_BANDS).map(text::pyramid_band).collect(),
        pyramid_female: columns(PYRAMID_BANDS),
        pyramid_male: columns(PYRAMID_BANDS),
        death_bands: (0..DEATH_BANDS).map(text::death_band).collect(),
        deaths_by_age: columns(DEATH_BANDS),
        ..StatsOut::default()
    };
    let spread = |o: &mut SpreadOut, v: &genesis_core::Spread| {
        o.mean.push(v.mean);
        o.min.push(v.min);
        o.max.push(v.max);
    };
    let mut prev = before.map(|d| d.eaten.clone());
    for d in days {
        let date: SimTime = d.date;
        out.day.push(d.day);
        out.date_text.push(text::day(&date));
        out.year.push(date.year);
        out.month.push(date.month);
        out.day_of_month.push(date.day);
        out.alive.push(d.alive);
        out.births.push(d.births);
        for (cause, list) in out.deaths.iter_mut() {
            let n = d.deaths.iter().filter(|(c, _)| text::death_cause(*c).0 == *cause).map(|(_, n)| *n).sum();
            list.push(n);
        }
        out.critical.push(d.critical);
        spread(&mut out.hunger, &d.hunger);
        spread(&mut out.thirst, &d.thirst);
        spread(&mut out.energy, &d.energy);
        spread(&mut out.health, &d.health);
        spread(&mut out.core_temp, &d.core_temp);
        for (i, list) in out.food.iter_mut().enumerate() {
            list.push(d.food.get(i).copied().unwrap_or(0));
        }
        out.food_operator.push(d.food_extra);
        // Counters run from the start of the world; a day gets the difference.
        let then = |i: usize| prev.as_ref().and_then(|p| p.get(i)).copied().unwrap_or(0);
        for (i, list) in out.eaten.iter_mut().enumerate() {
            list.push(d.eaten.get(i).copied().unwrap_or(0).saturating_sub(then(i)));
        }
        let op = d.eaten.len().saturating_sub(1);
        out.eaten_operator.push(d.eaten.get(op).copied().unwrap_or(0).saturating_sub(then(op)));
        prev = Some(d.eaten.clone());
        out.water_cells.push(d.water_cells);
        out.frozen_cells.push(d.frozen_cells);
        // The census window of the day and the shares that do not jump
        // when it moves.
        let permille = |part: u64, whole: u64| (part * 1000).checked_div(whole).unwrap_or(0) as u32;
        let peak: u64 = d.food_peak.iter().sum();
        out.area.push([d.area.cx, d.area.cy]);
        out.food_peak.push(peak);
        out.basin_cells.push(d.basin_cells);
        out.food_share.push(permille(d.food.iter().sum(), peak));
        out.water_share.push(permille(u64::from(d.water_cells), u64::from(d.basin_cells)));
        out.stored_chunks.push(d.stored_chunks);
        out.discovered_chunks.push(d.discovered_chunks);
        out.records.push(d.records);
        out.snow_cover.push(d.snow_cover);
        out.temp_min.push(d.temp_min);
        out.temp_mean.push(d.temp_mean);
        out.temp_max.push(d.temp_max);
        out.rain_mm.push(d.rain_mm);
        out.weather.push(text::weather_id(d.weather));
        let by_disease = |lists: &mut Vec<Vec<u32>>, values: &[u32]| {
            for (i, list) in lists.iter_mut().enumerate() {
                list.push(values.get(i).copied().unwrap_or(0));
            }
        };
        by_disease(&mut out.sick, &d.sick);
        by_disease(&mut out.incubating, &d.incubating);
        by_disease(&mut out.immune, &d.immune);
        by_disease(&mut out.infections, &d.infections);
        by_disease(&mut out.recoveries, &d.recoveries);
        out.sick_agents.push(d.sick_agents);
        out.injured.push(d.injured);
        out.injuries.push(d.injuries);
        spread(&mut out.age_days, &d.age_days);
        out.elders.push(d.elders);
        out.births_female.push(d.births_by_sex[0]);
        out.births_male.push(d.births_by_sex[1]);
        out.twin_births.push(d.twin_births);
        out.miscarriages.push(d.miscarriages);
        out.maternal_deaths.push(d.maternal_deaths);
        out.pregnant.push(d.pregnant);
        out.nursing_mothers.push(d.nursing_mothers);
        let by_sex = |f: &mut Vec<Vec<u32>>, m: &mut Vec<Vec<u32>>, values: &[[u32; 2]]| {
            for (i, (lf, lm)) in f.iter_mut().zip(m.iter_mut()).enumerate() {
                let [a, b] = values.get(i).copied().unwrap_or_default();
                lf.push(a);
                lm.push(b);
            }
        };
        by_sex(&mut out.stage_female, &mut out.stage_male, &d.stages);
        by_sex(&mut out.pyramid_female, &mut out.pyramid_male, &d.pyramid);
        out.max_generation.push(d.max_generation);
        for (band, list) in out.deaths_by_age.iter_mut().enumerate() {
            list.push(d.death_ages.iter().filter(|a| usize::from(a.1) == band).map(|a| a.2).sum());
        }
        out.death_ages.push(
            d.death_ages
                .iter()
                .map(|&(cause, band, count)| DeathAgeOut { cause: text::death_cause(cause).0, band, count })
                .collect(),
        );
        out.first_births.push(d.first_births);
        out.first_birth_age_days.push(d.first_birth_age_days);
        out.birth_intervals.push(d.birth_intervals);
        out.birth_interval_days.push(d.birth_interval_days);
    }
    out
}

async fn stats(State(s): State<AppState>, who: Caller, Query(q): Query<HashMap<String, String>>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let opt = |key: &str| q.get(key).map(|_| param(&q, key, 0u64)).transpose();
    let (from, to) = (opt("from_day")?, opt("to_day")?);
    // The simulation needs the lock every tick: the records are copied out.
    let (days, before, first, last) = {
        let live = s.live();
        let all = &live.stats;
        let (first, last) = (all.first().map(|d| d.day), all.last().map(|d| d.day));
        let (from, to) = stats_range(first.unwrap_or(0), last.unwrap_or(0), from, to)?;
        let a = all.partition_point(|d| d.day < from);
        let b = all.partition_point(|d| d.day <= to).max(a);
        let before = a.checked_sub(1).map(|i| all[i].clone());
        (all[a..b].to_vec(), before, first, last)
    };
    let (plants, diseases, kinds) = (s.info.plants.clone(), s.info.diseases.clone(), s.info.weather_kinds.clone());
    let out = stats_out(plants, diseases, kinds, &days, before.as_ref(), first, last);
    Ok(Json(out).into_response())
}

/// `/v1/layers/disease`: who is ill now and who infected whom lately.
async fn layer_disease(State(s): State<AppState>, who: Caller, Query(q): Query<HashMap<String, String>>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let days: u64 = param(&q, "days", LAYER_DAYS)?;
    if !(1..=LAYER_MAX_DAYS).contains(&days) {
        return Err(Fail::new(StatusCode::BAD_REQUEST, format!("days must be from 1 to {LAYER_MAX_DAYS}")));
    }
    let live = s.live();
    let tick = live.frame.tick;
    let from_tick = tick.saturating_sub(days * TICKS_PER_DAY);
    let mut infections: Vec<InfectionOut> =
        live.history.infections.since(from_tick).rev().take(LAYER_INFECTIONS).map(|i| i.out()).collect();
    infections.reverse();
    let catalog = &s.catalog;
    let mut ids: std::collections::BTreeSet<u64> =
        live.health.iter().filter(|(_, h)| h.needs_healing()).map(|(id, _)| *id).collect();
    ids.extend(infections.iter().flat_map(|i| [Some(i.agent), i.from]).flatten());
    let none = Health::default();
    let agents = ids
        .into_iter()
        .filter_map(|id| {
            let a = live.agents.get(&id)?;
            let h = live.health.get(&id).filter(|_| a.alive).unwrap_or(&none);
            let illnesses = h
                .illnesses
                .iter()
                .filter_map(|i| {
                    let (stage, severity) = match i.stage {
                        Stage::Incubating { .. } => ("incubating", None),
                        Stage::Sick { severity, .. } => ("sick", Some(severity)),
                        Stage::Immune { .. } => return None,
                    };
                    let infectious = catalog.disease(i.disease).is_some_and(genesis_core::Disease::contagious)
                        && h.infectious(i.disease, tick);
                    Some(LayerIllnessOut { disease: i.disease, stage, severity, infectious })
                })
                .collect();
            let marks = crate::live::marks(h, catalog, tick);
            Some(DiseaseAgentOut { id, alive: a.alive, x: a.x, y: a.y, marks, illnesses })
        })
        .collect();
    drop(live);
    Ok(Json(DiseaseLayerOut { tick, days, from_tick, agents, infections }).into_response())
}

/// `/v1/species`: the living things of the world for people: the plants of
/// the catalog with where their numbers come from and, for a world on the
/// lower Omo content, the mammals whose ranges cover the region. Agents are
/// told none of it (mode C).
async fn species(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let content = s.catalog.packs.first().map(|p| p.id.clone()).unwrap_or_default();
    let earth = content == genesis_pack::EARTH_LOWER_OMO_ID;
    let notes: HashMap<String, String> = if earth {
        serde_json::from_str::<genesis_pack::earth::HabitatsJson>(genesis_pack::OMO_HABITATS)
            .map(|h| h.species.into_iter().map(|x| (x.id, x.note)).collect())
            .unwrap_or_default()
    } else {
        HashMap::new()
    };
    let plants: Vec<serde_json::Value> = s
        .catalog
        .plants
        .iter()
        .enumerate()
        .map(|(i, p)| {
            use genesis_core::catalog::Growth;
            let (kind, cap, ripe) = match &p.growth {
                Growth::None => ("none", 0, None),
                Growth::Fruiting(f) => {
                    let full: Vec<u16> = f.ripe.iter().filter(|c| c.permille == 1000).map(|c| c.day).collect();
                    let ripe = match (full.first(), full.last()) {
                        (Some(a), Some(b)) => Some([(f.season_start + a) % 365, (f.season_start + b) % 365]),
                        _ => None,
                    };
                    ("fruiting", f.cap, ripe)
                }
                Growth::Vegetative(v) => ("vegetative", v.cap, None),
            };
            serde_json::json!({
                "index": i,
                "id": p.id,
                "name": p.name,
                "kind": kind,
                "cap": cap,
                "ripe_days": ripe,
                "gather_permille": p.food.gather,
                "hunger_relief": p.food.hunger_relief,
                "thirst_relief": p.food.thirst_relief,
                "shade": p.shade,
                "note": notes.get(&p.id),
            })
        })
        .collect();
    let animals: serde_json::Value = if earth {
        serde_json::from_str(genesis_pack::OMO_FAUNA).unwrap_or(serde_json::Value::Null)
    } else {
        serde_json::Value::Null
    };
    let fauna = s.fauna.as_ref().map(|f| f.species_out());
    Ok(Json(serde_json::json!({ "content": content, "plants": plants, "animals": animals, "fauna": fauna }))
        .into_response())
}

/// The fauna of the world, or 404 when it has none.
fn fauna_of(s: &Shared) -> Result<&crate::fauna::Fauna, Fail> {
    s.fauna.as_ref().ok_or_else(|| {
        Fail::new(StatusCode::NOT_FOUND, "this world has no animal cells (not an Earth pack built with them)")
    })
}

/// `GET /v1/fauna/at?x=&y=`: the animals expected in the 1.2 km cell of a
/// patch. Ground nobody has seen is for a caller who may reveal it.
async fn fauna_at(State(s): State<AppState>, who: Caller, Query(q): Query<HashMap<String, String>>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let x: i32 = param(&q, "x", i32::MIN)?;
    let y: i32 = param(&q, "y", i32::MIN)?;
    if x == i32::MIN || y == i32::MIN {
        return Err(Fail::request("x and y are needed"));
    }
    let fauna = fauna_of(&s)?;
    let (pos, _) = chunk_of(genesis_core::Pos { x, y });
    if !s.live().discovered(pos) {
        who.may(&s, &Action::RevealTerrain)?;
    }
    let out = fauna.at(x, y).ok_or_else(|| Fail::new(StatusCode::NOT_FOUND, "outside the cells of the pack"))?;
    Ok(Json(out).into_response())
}

/// `GET /v1/fauna/map?species=<id>`: the species' expected density in
/// every cell of the pack; cells of unseen ground are −1 unless the
/// caller may reveal it.
async fn fauna_map(State(s): State<AppState>, who: Caller, Query(q): Query<HashMap<String, String>>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let fauna = fauna_of(&s)?;
    let id = q.get("species").ok_or_else(|| Fail::request("species is needed"))?;
    let sp = fauna
        .model
        .table
        .species
        .iter()
        .position(|a| &a.id == id)
        .ok_or_else(|| Fail::new(StatusCode::NOT_FOUND, "no such animal"))?;
    let all = who.may(&s, &Action::RevealTerrain).is_ok();
    let seen: BTreeSet<ChunkPos> = if all {
        Default::default()
    } else {
        let live = s.live();
        (0..fauna.cells.cells.len())
            .map(|i| {
                let (x, y) = fauna.cells.centre(i);
                chunk_of(genesis_core::Pos { x, y }).0
            })
            .filter(|p| live.discovered(*p))
            .collect()
    };
    let out = fauna.map(sp, |i| {
        all || {
            let (x, y) = fauna.cells.centre(i);
            seen.contains(&chunk_of(genesis_core::Pos { x, y }).0)
        }
    });
    Ok(Json(out).into_response())
}

/// `/v1/chronicle`: entries older than `before`, newest first, by season.
async fn chronicle(State(s): State<AppState>, who: Caller, Query(q): Query<HashMap<String, String>>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let before: u64 = param(&q, "before", u64::MAX)?;
    let limit: usize = param(&q, "limit", CHRONICLE_DEFAULT)?;
    if !(1..=CHRONICLE_LIMIT).contains(&limit) {
        return Err(Fail::new(StatusCode::BAD_REQUEST, format!("limit must be from 1 to {CHRONICLE_LIMIT}")));
    }
    let (picked, older, total) = {
        let live = s.live();
        let all = live.history.chronicle.entries();
        let end = all.partition_point(|e| e.id < before);
        let start = end.saturating_sub(limit);
        let picked: Vec<ChronicleEntry> = all.range(start..end).rev().cloned().collect();
        (picked, start > 0, all.len())
    };
    let next_before = if older { picked.last().map(|e| e.id) } else { None };
    let mut seasons: Vec<ChronicleSeason> = Vec::new();
    for e in picked {
        let t = SimTime::from_calendar_day(e.day);
        // A winter belongs to the year of its January.
        let year = if t.month == 12 { t.year + 1 } else { t.year };
        let key = format!("{year}-{}", text::season_id(t.season));
        if seasons.last().is_none_or(|g| g.key != key) {
            let name = text::season(t.season);
            let mut title: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
            title.push_str(&name.chars().skip(1).collect::<String>());
            let title = match t.season {
                genesis_core::Season::Winter if year > 1 => format!("{title}, years {}–{year}", year - 1),
                _ => format!("{title}, year {year}"),
            };
            seasons.push(ChronicleSeason { key, year, season: text::season_id(t.season), title, entries: Vec::new() });
        }
        if let Some(g) = seasons.last_mut() {
            g.entries.push(e);
        }
    }
    Ok(Json(ChronicleOut { seasons, next_before, total }).into_response())
}

/// Not JSON at all is 400; JSON of the wrong shape (unknown type, missing
/// field, a fraction instead of an integer) is 422, like other wrong values.
fn parse_json<T: for<'de> Deserialize<'de>>(body: &Bytes) -> Result<T, Fail> {
    let v: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| Fail::new(StatusCode::BAD_REQUEST, "the request body is not JSON"))?;
    serde_json::from_value(v).map_err(|_| {
        Fail::bad("the request does not match the contract: check the fields and their types in docs/api-v1.md")
    })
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
                    _ => return Err(Fail::bad("speed must be from 0.1 to 1 000 000 or \"max\"")),
                },
                None => return Err(Fail::bad("no speed given")),
            };
            s.set_control(|c| c.pace = pace)
        }
        Some("step") => {
            let ticks = match v.get("ticks") {
                None => 1,
                Some(n) => match n.as_u64() {
                    Some(t) if (1..=MAX_STEP_TICKS).contains(&t) => t,
                    _ => return Err(Fail::bad("ticks must be a whole number from 1 to 1440")),
                },
            };
            s.add_steps(ticks).ok_or_else(|| Fail::new(StatusCode::CONFLICT, "stepping works only while paused"))?
        }
        _ => return Err(Fail::bad("action must be pause, resume, speed or step")),
    };
    let (requested, max) = match c.pace {
        Pace::Max => (0.0, true),
        Pace::Speed(x) => (x, false),
    };
    Ok(Json(ControlOut { paused: c.paused, speed: ControlSpeed { requested, max } }).into_response())
}

/// A patch of the world, or the core's refusal in words: commands are
/// accepted at any place within `MAX_COORD` patches of the origin, seen
/// by somebody or not.
fn cell(x: i64, y: i64) -> Result<(i32, i32), String> {
    let limit = u64::from(MAX_COORD.unsigned_abs());
    if x.unsigned_abs() > limit || y.unsigned_abs() > limit {
        return Err(text::reject_reason(RejectReason::OutOfBounds));
    }
    Ok((x as i32, y as i32))
}

/// What a command with a place needs to know of the ground there today.
#[derive(Clone, Copy, Debug)]
struct PlaceFacts {
    /// Patches without water today in the square of the command's radius
    /// around the place, as the core counts them.
    land: u64,
    /// Water (frozen or not) on the place itself.
    wet: bool,
}

/// Looks at the ground a command names, through the view's own cache.
/// A chunk may have to be made: handlers call this off the server's
/// threads and without the lock of the live state.
fn place_facts(s: &Shared, now: &Now, c: &CommandIn) -> Result<Option<PlaceFacts>, String> {
    let (x, y, radius) = match *c {
        CommandIn::AddFood { x, y, radius, .. } | CommandIn::ClearFood { x, y, radius } => (x, y, Some(radius)),
        CommandIn::SpawnAgent { x, y, .. } => (x, y, None),
        _ => return Ok(None),
    };
    let (x, y) = cell(x, y)?;
    let r = match radius {
        None => 0,
        Some(r) if (0..=16).contains(&r) => r as i32,
        Some(_) => return Err("the radius must be from 0 to 16 cells (up to 1.2\u{a0}km)".into()),
    };
    let mut ground = s.ground.reader();
    Ok(Some(s.ground.with_env(now.day, |env| {
        let dry = |g: &mut Reader<'_>, x: i32, y: i32| env.water_depth(now, &g.patch(x, y)) == 0;
        let wet = !dry(&mut ground, x, y);
        let square = (y - r..=y + r).flat_map(|cy| (x - r..=x + r).map(move |cx| (cx, cy)));
        let land = square.filter(|(cx, cy)| dry(&mut ground, *cx, *cy)).count() as u64;
        PlaceFacts { land, wet }
    })))
}

/// [`place_facts`] for a handler: off the server's threads.
async fn place_of(s: &AppState, c: &CommandIn) -> Result<Option<PlaceFacts>, Fail> {
    if !matches!(c, CommandIn::AddFood { .. } | CommandIn::ClearFood { .. } | CommandIn::SpawnAgent { .. }) {
        return Ok(None);
    }
    let now = s.live().ground.now;
    let (shared, command) = (s.clone(), c.clone());
    off_thread(move || place_facts(&shared, &now, &command)).await?.map_err(Fail::bad)
}

/// Land in the square of a food command: the core puts food on land only.
fn land_of(place: Option<PlaceFacts>) -> Result<u64, String> {
    match place.map_or(0, |p| p.land) {
        0 => Err("no land at this place: food exists only on land".into()),
        land => Ok(land),
    }
}

/// Checks a command against the core's limits and describes it.
///
/// `place` is what [`place_facts`] found for a command with a place.
/// Places are told in metres and kilometres from the start.
fn check_command(
    s: &Shared,
    live: &Live,
    c: &CommandIn,
    place: Option<PlaceFacts>,
) -> Result<(WorldCommand, String), String> {
    match *c {
        CommandIn::AddFood { x, y, radius, units } => {
            let (xi, yi) = cell(x, y)?;
            let land = land_of(place)?;
            if !(1..=250).contains(&units) {
                return Err("the amount of food must be from 1 to 250 units".into());
            }
            let cmd = WorldCommand::AddFood { x: xi, y: yi, radius: radius as u8, units: units as u16 };
            let at = text::place(xi, yi, s.start);
            if radius == 0 {
                return Ok((cmd, format!("Add {units} units of food to the cell: {at}")));
            }
            let cells = text::plural(land, "cell", "cells", "cells");
            Ok((cmd, format!("Add {units} units of food to each of {land} land {cells} around the place: {at}")))
        }
        CommandIn::SetRegrowth { percent } => {
            if !(0..=1000).contains(&percent) {
                return Err("plant regrowth must be from 0 to 1000 %".into());
            }
            let what = if percent == 0 { " (drought: eaten plants do not regrow)".to_string() } else { String::new() };
            let cmd = WorldCommand::SetRegrowth { percent: percent as u16 };
            let now = live.regrowth_percent;
            Ok((cmd, format!("Plant regrowth: {percent}\u{a0}% of normal, now {now}\u{a0}%{what}")))
        }
        CommandIn::ClearFood { x, y, radius } => {
            let (xi, yi) = cell(x, y)?;
            let land = land_of(place)?;
            let cmd = WorldCommand::ClearFood { x: xi, y: yi, radius: radius as u8 };
            let at = text::place(xi, yi, s.start);
            if radius == 0 {
                return Ok((cmd, format!("Remove food from the cell: {at}")));
            }
            // «с 1 участка», «с 3 участков», «с 21 участка».
            let cells = text::plural(land, "cell", "cells", "cells");
            Ok((cmd, format!("Remove food from {land} land {cells} around the place: {at}")))
        }
        CommandIn::SpawnAgent { x, y, sex, age_years } => {
            let (xi, yi) = cell(x, y)?;
            if place.is_none_or(|p| p.wet) {
                return Err(text::reject_reason(RejectReason::NotLand));
            }
            if live.frame.alive >= MAX_AGENTS {
                return Err(text::reject_reason(RejectReason::TooMany));
            }
            let max = genesis_core::systems::MAX_SPAWN_AGE;
            let age = match age_years {
                None => None,
                Some(a) if (0..=i64::from(max)).contains(&a) => Some(a as u16),
                Some(_) => return Err(format!("age must be from 0 to {max} years")),
            };
            let sex = sex.map(genesis_core::Sex::from);
            let who = match (sex, age) {
                (Some(genesis_core::Sex::Female), Some(0)) => ": newborn girl".into(),
                (Some(genesis_core::Sex::Male), Some(0)) => ": newborn boy".into(),
                (None, Some(0)) => ": newborn".into(),
                (Some(sx), Some(a)) => {
                    let stages = genesis_core::LifeStages::default();
                    format!(": {}", text::person(sx, u64::from(a) * genesis_core::TICKS_PER_YEAR, &stages))
                }
                (Some(genesis_core::Sex::Female), None) => ": woman".into(),
                (Some(genesis_core::Sex::Male), None) => ": man".into(),
                (None, Some(a)) => format!(": age {} {}", a, text::plural(u64::from(a), "year", "years", "years")),
                (None, None) => String::new(),
            };
            let cmd = WorldCommand::SpawnAgent { x: xi, y: yi, sex, age_years: age };
            Ok((cmd, format!("New agent: {}{who}", text::place(xi, yi, s.start))))
        }
        CommandIn::TendAgent { agent, need } => {
            let alive = u64::try_from(agent).ok().and_then(|id| live.agents.get(&id)).is_some_and(|a| a.alive);
            if !alive {
                return Err(text::reject_reason(RejectReason::NoSuchAgent));
            }
            let id = genesis_core::EntityId(agent as u64);
            let summary = match need {
                NeedIn::Hunger => format!("Feed agent {id}"),
                NeedIn::Thirst => format!("Give water to agent {id}"),
                NeedIn::Energy => format!("Restore the energy of agent {id}"),
                NeedIn::Cold => format!("Warm agent {id}"),
                NeedIn::Heat => format!("Cool agent {id}"),
            };
            Ok((WorldCommand::TendAgent { agent: id, need: need.into() }, summary))
        }
        CommandIn::InfectAgent { agent, ref disease } => {
            let (id, health) = living(live, agent)?;
            let index =
                s.catalog.disease_index(disease).ok_or_else(|| text::reject_reason(RejectReason::NoSuchDisease))?;
            genesis_core::health::infect_check(&s.catalog, &health, index).map_err(text::reject_reason)?;
            let summary = format!("Infect agent {id}: {}", text::disease_name(&s.catalog, index));
            Ok((WorldCommand::InfectAgent { agent: id, disease: index }, summary))
        }
        CommandIn::HealAgent { agent } => {
            let (id, health) = living(live, agent)?;
            if !health.needs_healing() {
                return Err(text::reject_reason(RejectReason::NotIll));
            }
            let mut what: Vec<&str> = health
                .illnesses
                .iter()
                .filter(|i| !matches!(i.stage, Stage::Immune { .. }))
                .map(|i| text::disease_name(&s.catalog, i.disease))
                .collect();
            if health.injury.is_some() {
                what.push("wound");
            }
            Ok((WorldCommand::HealAgent { agent: id }, format!("Cure agent {id}: {}", what.join(", "))))
        }
    }
}

/// A living agent and its illnesses now, or the core's refusal in words.
fn living(live: &Live, agent: i64) -> Result<(EntityId, Health), String> {
    let id = u64::try_from(agent).ok().filter(|id| live.agents.get(id).is_some_and(|a| a.alive));
    let Some(id) = id else { return Err(text::reject_reason(RejectReason::NoSuchAgent)) };
    Ok((EntityId(id), live.health.get(&id).cloned().unwrap_or_default()))
}

async fn create_proposal(State(s): State<AppState>, who: Caller, body: Bytes) -> Reply {
    let p: ProposalIn = parse_json(&body)?;
    who.may(&s, &Action::Propose(p.command.kind()))?;
    let place = place_of(&s, &p.command).await?;
    let mut live = s.live();
    let (_, summary) = check_command(&s, &live, &p.command, place).map_err(Fail::bad)?;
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
    let pending = |live: &Live| -> Result<ProposalOut, Fail> {
        let Some(p) = live.proposals.iter().find(|p| p.id == id).cloned() else {
            return Err(Fail::new(StatusCode::NOT_FOUND, "no such proposal"));
        };
        who.may(&s, &Action::Confirm(p.command.kind()))?;
        if p.status != "pending" {
            return Err(Fail::new(StatusCode::CONFLICT, "the proposal is already confirmed or cancelled"));
        }
        Ok(p)
    };
    // The ground of the place is looked at without the lock; the proposal
    // is then checked again, as another request may have settled it.
    let first = pending(&s.live())?;
    let place = place_of(&s, &first.command).await?;
    let rx = {
        let mut live = s.live();
        let p = pending(&live)?;
        let (command, _) = check_command(&s, &live, &p.command, place).map_err(Fail::bad)?;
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
        return Err(Fail::new(StatusCode::NOT_FOUND, "the proposal has already been removed from the list"));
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
        return Err(Fail::new(StatusCode::NOT_FOUND, "no such proposal"));
    };
    if p.status != "pending" {
        return Err(Fail::new(StatusCode::CONFLICT, "the proposal is already confirmed or cancelled"));
    }
    p.status = "rejected";
    Ok(Json(p.clone()).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use genesis_core::{Spread, WeatherKind};

    #[test]
    fn stats_ranges_keep_answers_small() {
        let cap = MAX_STATS_DAYS;
        assert_eq!(stats_range(90, 2000, None, None).unwrap(), (2000 - cap + 1, 2000));
        assert_eq!(stats_range(90, 100, None, None).unwrap(), (90, 100));
        assert_eq!(stats_range(90, 2000, Some(100), None).unwrap(), (100, 100 + cap - 1));
        assert_eq!(stats_range(90, 2000, None, Some(800)).unwrap(), (800 - cap + 1, 800));
        assert_eq!(stats_range(90, 2000, Some(100), Some(1900)).unwrap(), (100, 100 + cap - 1));
        assert_eq!(stats_range(90, 2000, Some(100), Some(120)).unwrap(), (100, 120));
        assert!(stats_range(90, 2000, Some(121), Some(120)).is_err());
    }

    #[test]
    fn a_day_gets_what_was_eaten_that_day() {
        let catalog = genesis_pack::base();
        let species = crate::live::plants_out(&catalog);
        let kinds: Vec<KindOut> =
            WeatherKind::ALL.iter().map(|k| KindOut { id: text::weather_id(*k), name: text::weather(*k) }).collect();
        let n = species.len();
        let day = |d: u64, eaten: u64| DayStats {
            day: d,
            date: SimTime::from_calendar_day(d),
            alive: 10,
            deaths: vec![(DeathCause::Hypothermia, 2)],
            births: 0,
            hunger: Spread { mean: 300_000, min: 100_000, max: 900_000 },
            thirst: Spread::default(),
            energy: Spread::default(),
            health: Spread::default(),
            core_temp: Spread { mean: 369, min: 360, max: 372 },
            critical: 1,
            food: vec![123_456; n],
            food_extra: 0,
            eaten: vec![eaten; n + 1],
            water_cells: 1300,
            frozen_cells: 0,
            snow_cover: false,
            temp_min: -35,
            temp_mean: 120,
            temp_max: 260,
            rain_mm: 12,
            weather: WeatherKind::Storm,
            sick: vec![1, 0, 0, 0, 0],
            incubating: vec![0; 5],
            immune: vec![0; 5],
            infections: vec![0; 5],
            recoveries: vec![0; 5],
            sick_agents: 1,
            injured: 0,
            injuries: 0,
            age_days: Spread { mean: 9000, min: 6000, max: 12_000 },
            elders: 0,
            births_by_sex: [0, 0],
            twin_births: 0,
            miscarriages: 0,
            maternal_deaths: 0,
            pregnant: 0,
            nursing_mothers: 0,
            stages: vec![],
            pyramid: vec![],
            max_generation: 0,
            death_ages: vec![],
            first_births: 0,
            first_birth_age_days: 0,
            birth_intervals: 0,
            birth_interval_days: 0,
            area: ChunkPos { cy: -3, cx: 2 },
            food_peak: vec![200_000; n],
            basin_cells: 2000,
            stored_chunks: 31,
            records: 4500,
            discovered_chunks: 33,
        };
        let days: Vec<DayStats> = (0..MAX_STATS_DAYS).map(|i| day(100 + i, 1000 + 40 * i)).collect();
        let before = day(99, 990);
        let diseases = crate::live::diseases_out(&catalog);
        let out = stats_out(species, diseases, kinds, &days, Some(&before), Some(90), Some(100 + MAX_STATS_DAYS - 1));
        assert_eq!(out.eaten[2][0], 10);
        assert_eq!(out.eaten[2][1], 40);
        assert_eq!(out.eaten_operator[0], 10);
        assert_eq!(out.deaths["hypothermia"][0], 2);
        assert_eq!(out.deaths["starvation"][0], 0);
        assert_eq!(out.deaths.len(), DeathCause::ALL.len());
        assert_eq!(out.date_text[0], "11 April, year 1");
        assert_eq!(out.weather[0], "storm");
        assert_eq!((out.from_day, out.to_day), (Some(100), Some(100 + MAX_STATS_DAYS - 1)));
        // The census window, and food and water as shares of what it can hold.
        assert_eq!(out.area[0], [2, -3]);
        assert_eq!(out.food_peak[0], 200_000 * n as u64);
        assert_eq!((out.food_share[0], out.water_share[0]), (617, 650));
        assert_eq!(
            (out.basin_cells[0], out.stored_chunks[0], out.discovered_chunks[0], out.records[0]),
            (2000, 31, 33, 4500)
        );
        // The documented size of a full answer.
        let bytes = serde_json::to_vec(&out).unwrap().len();
        assert!(bytes < 420_000, "{bytes} bytes");
    }
}
