use std::{convert::Infallible, time::Duration};

use async_stream::stream;
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderValue, Request, StatusCode},
    middleware::{self, Next},
    response::{
        sse::{Event, Sse},
        IntoResponse, Response,
    },
    routing::{delete, get, post},
    Json, Router,
};
use serde::Deserialize;

use crate::{cards, config, manager::AppState, risk::OrderRequest};

#[derive(Deserialize)]
struct AddMarket {
    source: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    symbols: Vec<String>,
    #[serde(default = "default_interval")]
    interval: String,
    #[serde(default)]
    intervals: Vec<String>,
}
#[derive(Deserialize)]
struct PnlQuery {
    account: Option<String>,
    force: Option<u8>,
}
#[derive(Deserialize)]
struct CardsQuery {
    cycle: Option<String>,
    page: Option<usize>,
}
#[derive(Deserialize)]
struct OrderBody {
    kind: String,
    side: String,
    entry: f64,
    sl: f64,
    tp1: f64,
    tp2: f64,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/markets", get(markets).post(add_markets))
        .route("/api/markets/:id/select", post(select))
        .route("/api/markets/:id", delete(remove))
        .route("/api/markets/:id/toggle", post(toggle))
        .route("/api/markets/:id/analyze", post(analyze))
        .route("/api/markets/:id/order", post(order))
        .route("/api/markets/:id/cancel", post(cancel))
        .route("/api/markets/:id/close", post(close))
        .route("/api/markets/:id/detail", get(detail))
        .route("/api/markets/:id/bars", get(bars))
        .route("/api/markets/:id/stream", get(stream_route))
        .route("/api/portfolio-risk", get(risk_get).post(risk_post))
        .route("/api/pnl", get(pnl))
        .route("/api/cards", get(cards_get))
        .route("/api/config", get(config_get).post(config_post))
        .fallback(static_handler)
        .layer(middleware::from_fn(host_guard))
        .with_state(state)
}

async fn host_guard(request: Request<Body>, next: Next) -> Response {
    let allowed = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .map(host_name)
        .map(|host| {
            matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]" | "::1")
                || std::env::var("TRADER_ALLOWED_HOSTS")
                    .unwrap_or_default()
                    .split(',')
                    .any(|item| item.trim() == host)
        })
        .unwrap_or(true);
    if allowed {
        next.run(request).await
    } else {
        (StatusCode::BAD_REQUEST, "host is not allowed").into_response()
    }
}

async fn health() -> Response {
    json(serde_json::json!({ "ok": true, "version": config::VERSION, "backend": "rust" }))
}

async fn markets(State(state): State<AppState>) -> Response {
    json(state.manager.read().await.summaries().await)
}

async fn add_markets(State(state): State<AppState>, Json(body): Json<AddMarket>) -> Response {
    let mut symbols = body.symbols;
    if !body.symbol.is_empty() {
        symbols.push(body.symbol);
    }
    if symbols.is_empty() {
        return error(StatusCode::BAD_REQUEST, "请提供品种代码");
    }
    let interval = body.intervals.first().cloned().unwrap_or(body.interval);
    let mut manager = state.manager.write().await;
    match manager.add_markets(&body.source, symbols, &interval).await {
        Ok(added) => {
            let mut value = manager.summaries().await;
            if let Some(object) = value.as_object_mut() {
                object.insert("added".into(), serde_json::json!(added));
            }
            json(value)
        }
        Err(message) => error(StatusCode::BAD_REQUEST, &message),
    }
}

async fn select(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let mut manager = state.manager.write().await;
    match manager.select(&id).await {
        Ok(()) => json(manager.summaries().await),
        Err(message) => error(StatusCode::NOT_FOUND, &message),
    }
}

async fn remove(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let mut manager = state.manager.write().await;
    match manager.remove(&id).await {
        Ok(()) => json(manager.summaries().await),
        Err(message) => error(StatusCode::BAD_REQUEST, &message),
    }
}

async fn toggle(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let manager = state.manager.read().await;
    match manager.toggle(&id).await {
        Ok(paused) => json(serde_json::json!({ "ok": true, "id": id, "paused": paused })),
        Err(message) => error(StatusCode::NOT_FOUND, &message),
    }
}

async fn analyze(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let manager = state.manager.read().await;
    match manager.analyze(&id).await {
        Ok(()) => json(serde_json::json!({ "ok": true, "id": id })),
        Err(message) => error(StatusCode::NOT_FOUND, &message),
    }
}

async fn order(State(state): State<AppState>, Path(id): Path<String>, Json(body): Json<OrderBody>) -> Response {
    let request = OrderRequest {
        kind: body.kind,
        side: body.side,
        entry: body.entry,
        sl: body.sl,
        tp1: body.tp1,
        tp2: body.tp2,
    };
    let manager = state.manager.read().await;
    match manager.order(&id, request).await {
        Ok(eval) => json(serde_json::json!({ "ok": true, "id": id, "error": "", "risk": eval })),
        Err((message, eval)) => json_status(
            StatusCode::BAD_REQUEST,
            serde_json::json!({ "ok": false, "error": message, "risk": eval }),
        ),
    }
}

async fn cancel(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let manager = state.manager.read().await;
    match manager.cancel(&id).await {
        Ok(()) => json(serde_json::json!({ "ok": true, "id": id, "error": "" })),
        Err(message) => error(StatusCode::NOT_FOUND, &message),
    }
}

async fn close(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let manager = state.manager.read().await;
    match manager.close(&id).await {
        Ok(()) => json(serde_json::json!({ "ok": true, "id": id, "error": "" })),
        Err(message) => error(StatusCode::BAD_REQUEST, &message),
    }
}

async fn detail(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    match state.manager.read().await.detail(&id).await {
        Ok(value) => json(value),
        Err(message) => error(StatusCode::NOT_FOUND, &message),
    }
}

async fn bars(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    match state.manager.read().await.bars(&id).await {
        Ok(value) => json(value),
        Err(message) => error(StatusCode::NOT_FOUND, &message),
    }
}

async fn stream_route(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let receiver = {
        let manager = state.manager.read().await;
        let Some(market) = manager.markets.get(&id) else {
            return error(StatusCode::NOT_FOUND, "market not found");
        };
        let rx = market.read().await.stream_tx.subscribe();
        rx
    };
    let output = stream! {
        let mut receiver = receiver;
        let mut heartbeat = tokio::time::interval(Duration::from_secs(15));
        loop {
            tokio::select! {
                event = receiver.recv() => {
                    match event {
                        Ok(event) => {
                            if let Ok(data) = serde_json::to_string(&event) {
                                yield Ok::<Event, Infallible>(Event::default().data(data));
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(_) => break,
                    }
                }
                _ = heartbeat.tick() => {
                    yield Ok::<Event, Infallible>(Event::default().comment("heartbeat"));
                }
            }
        }
    };
    Sse::new(output).keep_alive(axum::response::sse::KeepAlive::new()).into_response()
}

async fn risk_get(State(state): State<AppState>) -> Response {
    json(serde_json::to_value(state.manager.read().await.risk_snapshot().await).unwrap_or_else(|_| serde_json::json!({ "ok": false })))
}

async fn risk_post(State(state): State<AppState>, Json(value): Json<serde_json::Value>) -> Response {
    let mut manager = state.manager.write().await;
    match manager.save_risk(value).await {
        Ok(()) => json(serde_json::to_value(manager.risk_snapshot().await).unwrap_or_else(|_| serde_json::json!({ "ok": false }))),
        Err(message) => error(StatusCode::BAD_REQUEST, &message),
    }
}

async fn pnl(State(state): State<AppState>, Query(query): Query<PnlQuery>) -> Response {
    let account = query.account.unwrap_or_else(|| "us_stocks".into());
    let _force = query.force.unwrap_or(0);
    json(state.manager.read().await.pnl(&account).await)
}

async fn cards_get(State(state): State<AppState>, Query(query): Query<CardsQuery>) -> Response {
    let root = state.manager.read().await.settings.root.clone();
    let all_cards = cards::load_cards(&root, None).unwrap_or_default();
    let filtered: Vec<_> = all_cards
        .iter()
        .filter(|card| query.cycle.as_deref().filter(|s| !s.is_empty()).is_none_or(|c| card.cycle == c))
        .cloned()
        .collect();
    let page = query.page.unwrap_or(1).max(1);
    let page_size = 20;
    let pages = filtered.len().div_ceil(page_size).max(1);
    let start = (page - 1).saturating_mul(page_size);
    let items: Vec<_> = filtered.into_iter().skip(start).take(page_size).collect();
    json(serde_json::json!({
        "ok": true,
        "cycles": cards::summaries(&all_cards),
        "page": page,
        "pages": pages,
        "cards": items,
    }))
}

async fn config_get(State(state): State<AppState>) -> Response {
    let manager = state.manager.read().await;
    let model = &manager.settings.model;
    let binance = &manager.settings.binance;
    json(serde_json::json!({
        "ok": true,
        "sources": [["us_stocks", "美股"], ["binance_spot", "币安现货"], ["binance", "币安合约"]],
        "presets": {
            "us_stocks": config::default_preset("us_stocks"),
            "binance_spot": config::default_preset("binance_spot"),
            "binance": config::default_preset("binance"),
        },
        "intervals": config::intervals(),
        "rules": manager.settings.rules,
        "model": {
            "base": model.base,
            "model": model.model,
            "key_mask": config::mask_key(&model.key),
            "has_key": !model.key.is_empty(),
        },
        "binance_broker": {
            "configured": !binance.api_key.is_empty() && !binance.secret_key.is_empty(),
            "mode": binance.mode,
            "enabled": binance.enabled,
            "base": binance.base,
            "symbol": binance.symbol,
            "margin_usdt": binance.margin_usdt,
            "leverage": binance.leverage,
        },
    }))
}

async fn config_post(State(state): State<AppState>, Json(value): Json<serde_json::Value>) -> Response {
    let mut manager = state.manager.write().await;
    if let Some(rules) = value.get("rules") {
        if let Ok(next) = serde_json::from_value(rules.clone()) {
            manager.settings.rules = next;
            let _ = config::save_json(&manager.settings.data_dir.join("rules.json"), &manager.settings.rules);
        }
    }
    if let Some(model) = value.get("model") {
        let old_base = manager.settings.model.base.clone();
        if let Some(base) = model.get("base").and_then(|v| v.as_str()) {
            manager.settings.model.base = base.trim().into();
        }
        if let Some(name) = model.get("model").and_then(|v| v.as_str()) {
            manager.settings.model.model = name.trim().into();
        }
        if let Some(key) = model.get("key").and_then(|v| v.as_str()) {
            let trimmed = key.trim();
            if !trimmed.is_empty() || old_base != manager.settings.model.base {
                manager.settings.model.key = trimmed.into();
            }
        }
        let _ = config::save_json(&manager.settings.data_dir.join("model_cfg.json"), &manager.settings.model);
    }
    drop(manager);
    config_get(State(state)).await
}

fn mime_for(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|ext| ext.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "json" => "application/json; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        _ => "application/octet-stream",
    }
}

async fn static_handler(uri: axum::http::Uri, State(state): State<AppState>) -> Response {
    let relative = uri.path().trim_start_matches('/');
    let root = state.manager.read().await.settings.root.join("frontend/dist");
    if !root.exists() {
        return (StatusCode::NOT_FOUND, "frontend/dist is not built yet").into_response();
    }
    let candidate = if relative.is_empty() { root.join("index.html") } else { root.join(relative) };
    let target = match (root.canonicalize(), candidate.canonicalize()) {
        (Ok(canon_root), Ok(canon_cand)) if canon_cand.starts_with(&canon_root) && canon_cand.is_file() => canon_cand,
        _ => root.join("index.html"),
    };
    match tokio::fs::read(&target).await {
        Ok(bytes) => {
            let ct = mime_for(&target);
            ([(header::CONTENT_TYPE, ct)], bytes).into_response()
        }
        Err(_) => (StatusCode::NOT_FOUND, "frontend/dist is not built yet").into_response(),
    }
}

fn json(value: serde_json::Value) -> Response {
    json_status(StatusCode::OK, value)
}

fn json_status(status: StatusCode, value: serde_json::Value) -> Response {
    let mut response = (status, Json(value)).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn error(status: StatusCode, message: &str) -> Response {
    json_status(status, serde_json::json!({ "ok": false, "error": message }))
}

fn default_interval() -> String {
    "15m".into()
}

fn host_name(value: &str) -> String {
    if value.starts_with('[') {
        value.split(']').next().unwrap_or(value).to_string()
    } else {
        value.rsplit_once(':').map(|(host, _)| host).unwrap_or(value).to_string()
    }
}
