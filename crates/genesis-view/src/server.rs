//! HTTP API v1 and the embedded page. See docs/api-v1.md and
//! docs/openapi-v1.json.
//!
//! Every handler names its [`Action`] and asks [`authorize`]: the owner is
//! whoever sends the key of this launch, everyone else is a viewer.

use crate::live::{
    CHRONICLE_DEFAULT, CHRONICLE_LIMIT, Confirmed, LAYER_DAYS, LAYER_INFECTIONS, LAYER_MAX_DAYS, Live, MAX_STATS_DAYS,
    MAX_STEP_TICKS, PROPOSALS_KEPT, Shared, TRACK_ABSENT,
};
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
use genesis_core::{
    DEATH_BANDS, DayStats, DeathCause, EntityId, Health, LifeStage, MAX_AGENTS, PYRAMID_BANDS, RejectReason, SimTime,
    Stage, TICKS_PER_DAY, WorldCommand,
};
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
        ("/v1/layers/water", Method::GET, get(layer_water)),
        ("/v1/layers/plants", Method::GET, get(layer_plants)),
        ("/v1/layers/trail", Method::GET, get(layer_trail)),
        ("/v1/layers/disease", Method::GET, get(layer_disease)),
        ("/v1/state", Method::GET, get(state)),
        ("/v1/stream", Method::GET, get(stream_handler)),
        ("/v1/events", Method::GET, get(events)),
        ("/v1/events/{id}/why", Method::GET, get(why)),
        ("/v1/agents/{id}", Method::GET, get(agent)),
        ("/v1/agents/{id}/story", Method::GET, get(story)),
        ("/v1/agents/{id}/tree", Method::GET, get(tree)),
        ("/v1/lineages", Method::GET, get(lineages)),
        ("/v1/track", Method::GET, get(track)),
        ("/v1/stats", Method::GET, get(stats)),
        ("/v1/chronicle", Method::GET, get(chronicle)),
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

/// A layer with a number that tells which state of the world it shows.
fn binary_with(bytes: Vec<u8>, name: &'static str, value: u64) -> Response {
    let mut resp = binary(bytes);
    resp.headers_mut().insert(name, HeaderValue::from(value));
    resp
}

async fn layer_food(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let (bytes, tick) = {
        let live = s.live();
        (live.food.clone(), live.food_tick)
    };
    Ok(binary_with(bytes, "x-genesis-tick", tick))
}

async fn layer_water(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let (bytes, version) = {
        let live = s.live();
        (live.water.clone(), live.frame.water.version)
    };
    Ok(binary_with(bytes, "x-genesis-water-version", version))
}

async fn layer_plants(State(s): State<AppState>, who: Caller) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    Ok(binary(s.plants_bin.clone()))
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
    detail.family = live.history.families.family(id, live.frame.tick, &s.catalog.life.stages);
    Ok(Json(detail).into_response())
}

async fn story(State(s): State<AppState>, who: Caller, id: Result<Path<u64>, PathRejection>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let id = path_id(id)?;
    let out = s.live().history.story_out(id);
    out.map(|o| Json(o).into_response()).ok_or_else(|| Fail::new(StatusCode::NOT_FOUND, "такого агента не было"))
}

async fn tree(State(s): State<AppState>, who: Caller, id: Result<Path<u64>, PathRejection>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let id = path_id(id)?;
    let out = {
        let live = s.live();
        let cal = live.history.calendar();
        live.history.families.tree(id, live.frame.tick, &cal, &s.catalog.life.stages)
    };
    out.map(|o| Json(o).into_response()).ok_or_else(|| Fail::new(StatusCode::NOT_FOUND, "такого агента не было"))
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
        return Err(Fail::new(StatusCode::BAD_REQUEST, "from_day не может быть больше to_day"));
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
        return Err(Fail::new(StatusCode::BAD_REQUEST, format!("days должно быть от 1 до {LAYER_MAX_DAYS}")));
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

/// `/v1/chronicle`: entries older than `before`, newest first, by season.
async fn chronicle(State(s): State<AppState>, who: Caller, Query(q): Query<HashMap<String, String>>) -> Reply {
    who.may(&s, &Action::ViewWorld)?;
    let before: u64 = param(&q, "before", u64::MAX)?;
    let limit: usize = param(&q, "limit", CHRONICLE_DEFAULT)?;
    if !(1..=CHRONICLE_LIMIT).contains(&limit) {
        return Err(Fail::new(StatusCode::BAD_REQUEST, format!("limit должно быть от 1 до {CHRONICLE_LIMIT}")));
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
                genesis_core::Season::Winter if year > 1 => format!("{title}, {}-й — {year}-й год", year - 1),
                _ => format!("{title}, {year}-й год"),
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

/// Water on a cell today (frozen or not), as the core sees it now.
fn wet_today(s: &Shared, live: &Live, x: i32, y: i32) -> bool {
    live.water.get(s.terrain.idx(x, y)).is_some_and(|d| *d > 0)
}

/// Land cells in the square of `radius` around a cell, as the core counts
/// them: cells without water today.
fn land_around(s: &Shared, live: &Live, x: i32, y: i32, radius: i64) -> Result<u64, String> {
    if !(0..=16).contains(&radius) {
        return Err("радиус должен быть от 0 до 16 клеток".into());
    }
    let (t, r) = (&s.terrain, radius as i32);
    let land = (y - r..=y + r)
        .flat_map(|cy| (x - r..=x + r).map(move |cx| (cx, cy)))
        .filter(|(cx, cy)| t.in_bounds(*cx, *cy) && !wet_today(s, live, *cx, *cy))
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
            let land = land_around(s, live, xi, yi, radius)?;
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
            Ok((cmd, format!("Рост растений: {percent}\u{a0}% от обычного, сейчас {now}\u{a0}%{what}")))
        }
        CommandIn::ClearFood { x, y, radius } => {
            let (xi, yi) = cell(s, x, y)?;
            let land = land_around(s, live, xi, yi, radius)?;
            let cmd = WorldCommand::ClearFood { x: xi, y: yi, radius: radius as u8 };
            if radius == 0 {
                return Ok((cmd, format!("Убрать еду с клетки ({x}, {y})")));
            }
            // «с 1 клетки», «с 3 клеток», «с 21 клетки».
            let cells = text::plural(land, "клетки", "клеток", "клеток");
            Ok((cmd, format!("Убрать еду с {land} {cells} суши вокруг ({x}, {y})")))
        }
        CommandIn::SpawnAgent { x, y, sex, age_years } => {
            let (xi, yi) = cell(s, x, y)?;
            if wet_today(s, live, xi, yi) {
                return Err(text::reject_reason(RejectReason::NotLand));
            }
            if live.frame.alive >= MAX_AGENTS {
                return Err(text::reject_reason(RejectReason::TooMany));
            }
            let max = genesis_core::systems::MAX_SPAWN_AGE;
            let age = match age_years {
                None => None,
                Some(a) if (0..=i64::from(max)).contains(&a) => Some(a as u16),
                Some(_) => return Err(format!("возраст — от 0 до {max} лет")),
            };
            let sex = sex.map(genesis_core::Sex::from);
            let who = match (sex, age) {
                (Some(genesis_core::Sex::Female), Some(0)) => ": новорождённая девочка".into(),
                (Some(genesis_core::Sex::Male), Some(0)) => ": новорождённый мальчик".into(),
                (None, Some(0)) => ": новорождённый".into(),
                (Some(sx), Some(a)) => {
                    let stages = genesis_core::LifeStages::default();
                    format!(": {}", text::person(sx, u64::from(a) * genesis_core::TICKS_PER_YEAR, &stages))
                }
                (Some(genesis_core::Sex::Female), None) => ": женщина".into(),
                (Some(genesis_core::Sex::Male), None) => ": мужчина".into(),
                (None, Some(a)) => format!(": возраст {} {}", a, text::plural(u64::from(a), "год", "года", "лет")),
                (None, None) => String::new(),
            };
            let cmd = WorldCommand::SpawnAgent { x: xi, y: yi, sex, age_years: age };
            Ok((cmd, format!("Новый агент в клетке ({x}, {y}){who}")))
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
                NeedIn::Cold => format!("Согреть агента {id}"),
                NeedIn::Heat => format!("Охладить агента {id}"),
            };
            Ok((WorldCommand::TendAgent { agent: id, need: need.into() }, summary))
        }
        CommandIn::InfectAgent { agent, ref disease } => {
            let (id, health) = living(live, agent)?;
            let index =
                s.catalog.disease_index(disease).ok_or_else(|| text::reject_reason(RejectReason::NoSuchDisease))?;
            genesis_core::health::infect_check(&s.catalog, &health, index).map_err(text::reject_reason)?;
            let summary = format!("Заразить агента {id}: {}", text::disease_name(&s.catalog, index));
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
                what.push("рана");
            }
            Ok((WorldCommand::HealAgent { agent: id }, format!("Вылечить агента {id}: {}", what.join(", "))))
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
        assert_eq!(out.date_text[0], "11 апреля, 1-й год");
        assert_eq!(out.weather[0], "storm");
        assert_eq!((out.from_day, out.to_day), (Some(100), Some(100 + MAX_STATS_DAYS - 1)));
        // The documented size of a full answer.
        let bytes = serde_json::to_vec(&out).unwrap().len();
        assert!(bytes < 420_000, "{bytes} bytes");
    }
}
