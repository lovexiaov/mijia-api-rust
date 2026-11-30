//! Minimal web console for `mijia-core`.
//!
//! The Rust core owns the protocol; this binary only exposes it over HTTP and
//! serves one static page. Everything is JSON in / JSON out, the same shape as
//! the C ABI, so the endpoints map 1:1 to core methods.
//!
//! Run: `cargo run -p mijia-web -- /path/to/auth.json`

use std::collections::HashMap;
use std::env;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, RwLock};

use axum::extract::{Path as UrlPath, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use mijia::Mijia;
use serde::Deserialize;
use serde_json::{json, Value};

const INDEX: &str = include_str!("../index.html");
const APP_CSS: &str = include_str!("../assets/app.css");
const CORE_JS: &str = include_str!("../assets/core.js");
const HEROES_JS: &str = include_str!("../assets/heroes.js");
const VIEWS_JS: &str = include_str!("../assets/views.js");
const APP_JS: &str = include_str!("../assets/app.js");

#[derive(Clone)]
struct AppState {
    mijia: Arc<Mijia>,
    /// Last values seen per device/property.
    ///
    /// The Xiaomi cloud round-trip is ~0.5s per property, so a cold page would
    /// otherwise show "—" until the sequential refresh reaches each device.
    /// This in-memory cache lets the list and detail pages paint immediately
    /// with the last known state, then refresh in the background.
    cache: Arc<RwLock<HashMap<String, HashMap<String, Value>>>>,
}

impl AppState {
    fn remember(&self, device: &str, prop: &str, value: Value) {
        if let Ok(mut cache) = self.cache.write() {
            cache
                .entry(device.to_string())
                .or_default()
                .insert(prop.to_string(), value);
        }
    }

    fn snapshot(&self, device: &str) -> Value {
        self.cache
            .read()
            .ok()
            .and_then(|cache| cache.get(device).cloned())
            .map(|values| json!(values))
            .unwrap_or(Value::Null)
    }
}

type ApiResult = Result<Json<Value>, ApiError>;

struct ApiError(String);

impl ApiError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (StatusCode::BAD_REQUEST, Json(json!({ "error": self.0 }))).into_response()
    }
}

/// Run a core call on the blocking pool; the core does synchronous HTTP.
async fn call(state: &AppState, method: &str, params: Value) -> Result<Value, ApiError> {
    let mijia = Arc::clone(&state.mijia);
    let method = method.to_string();
    tokio::task::spawn_blocking(move || mijia.call(&method, &params))
        .await
        .map_err(|e| ApiError::new(format!("后台任务失败: {e}")))?
        .map_err(ApiError::new)
}

async fn index() -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Html(INDEX)).into_response()
}

async fn asset(UrlPath(file): UrlPath<String>) -> Response {
    let (body, content_type) = match file.as_str() {
        "app.css" => (APP_CSS, "text/css; charset=utf-8"),
        "core.js" => (CORE_JS, "text/javascript; charset=utf-8"),
        "heroes.js" => (HEROES_JS, "text/javascript; charset=utf-8"),
        "views.js" => (VIEWS_JS, "text/javascript; charset=utf-8"),
        "app.js" => (APP_JS, "text/javascript; charset=utf-8"),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };

    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}

/// Coarse device category derived from the MIoT spec type.
///
/// The UI uses this to pick a template without having to fetch the full spec
/// for every device up front. Unknown devices fall back to `generic` and are
/// still fully usable through the property list.
fn device_kind(spec_type: &str, model: &str) -> &'static str {
    let category = spec_type.split(':').nth(3).unwrap_or("");

    match category {
        "light" => "light",
        "switch" => "switch",
        "outlet" | "plug" => "plug",
        "temperature-humidity-sensor" => "climate-sensor",
        "air-conditioner" => "air-conditioner",
        "hood" => "hood",
        "air-fryer" => "air-fryer",
        "scale" => "scale",
        "speaker" => "speaker",
        "television" => "tv",
        "video-doorbell" => "doorbell",
        _ => {
            let model = model.to_ascii_lowercase();
            if model.contains("light") {
                "light"
            } else if model.contains("aircondition") {
                "air-conditioner"
            } else if model.contains("sensor_ht") {
                "climate-sensor"
            } else if model.contains("plug") {
                "plug"
            } else if model.contains("switch") {
                "switch"
            } else if model.contains("fryer") {
                "air-fryer"
            } else if model.contains("hood") {
                "hood"
            } else if model.contains("scale") {
                "scale"
            } else if model.contains("speaker") {
                "speaker"
            } else if model.starts_with("xiaomi.tv") {
                "tv"
            } else if model.contains("cateye") || model.contains("doorbell") {
                "doorbell"
            } else {
                "generic"
            }
        }
    }
}

async fn health(State(state): State<AppState>) -> ApiResult {
    let info = call(&state, "build_info", json!({})).await?;
    let available = call(&state, "available", json!({})).await?;
    Ok(Json(json!({
        "ok": true,
        "available": available["available"],
        "version": info["version"],
        "abi": info["abi"],
        "upstream_commit": info["upstream_commit"],
    })))
}

async fn list_devices(State(state): State<AppState>) -> ApiResult {
    let devices = call(&state, "list_devices", json!({})).await?;
    let devices = devices
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|d| {
            // Only expose what the page needs; the raw record also contains
            // tokens, MAC addresses and other account metadata.
            let spec_type = d["spec_type"].as_str().unwrap_or("");
            let model = d["model"].as_str().unwrap_or("");
            let did = d["did"].as_str().unwrap_or("");
            json!({
                "did": d["did"],
                "name": d["name"],
                "model": d["model"],
                "online": d["isOnline"],
                "home": d["home"],
                "room": d["room"],
                "spec_type": d["spec_type"],
                "kind": device_kind(spec_type, model),
                "state": state.snapshot(did),
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(Value::Array(devices)))
}

async fn device_info(State(state): State<AppState>, UrlPath(device): UrlPath<String>) -> ApiResult {
    let mut info = call(&state, "device_info", json!({ "device": &device })).await?;
    let spec_type = info["spec_type"].as_str().unwrap_or("");
    let model = info["model"].as_str().unwrap_or("");
    info["kind"] = json!(device_kind(spec_type, model));
    info["values"] = state.snapshot(&device);
    Ok(Json(info))
}

async fn get_prop(
    State(state): State<AppState>,
    UrlPath((device, prop)): UrlPath<(String, String)>,
) -> ApiResult {
    let result = call(
        &state,
        "get_prop",
        json!({ "device": &device, "prop": &prop }),
    )
    .await?;
    if let Some(value) = result.get("value") {
        if !value.is_null() {
            state.remember(&device, &prop, value.clone());
        }
    }
    Ok(Json(result))
}

#[derive(Deserialize)]
struct SetBody {
    value: Value,
}

async fn set_prop(
    State(state): State<AppState>,
    UrlPath((device, prop)): UrlPath<(String, String)>,
    Json(body): Json<SetBody>,
) -> ApiResult {
    let result = call(
        &state,
        "set_prop",
        json!({ "device": &device, "prop": &prop, "value": &body.value }),
    )
    .await?;
    if result.get("code").and_then(Value::as_i64) == Some(1) {
        state.remember(&device, &prop, body.value);
    }
    Ok(Json(result))
}

#[derive(Deserialize)]
struct ActionBody {
    params: Option<Value>,
}

async fn run_action(
    State(state): State<AppState>,
    UrlPath((device, action)): UrlPath<(String, String)>,
    body: Option<Json<ActionBody>>,
) -> ApiResult {
    let mut payload = json!({ "device": device, "action": action });
    if let Some(Json(body)) = body {
        if let Some(params) = body.params {
            payload["params"] = params;
        }
    }
    Ok(Json(call(&state, "run_action", payload).await?))
}

async fn list_scenes(State(state): State<AppState>) -> ApiResult {
    let scenes = call(&state, "list_scenes", json!({})).await?;
    let scenes = scenes
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|s| {
            json!({
                "scene_id": s["scene_id"],
                "name": s["name"],
                "home_id": s["home_id"],
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(Value::Array(scenes)))
}

async fn run_scene(State(state): State<AppState>, UrlPath(scene): UrlPath<String>) -> ApiResult {
    let result = call(&state, "run_scene", json!({ "scene": scene })).await?;
    Ok(Json(result))
}

#[tokio::main]
async fn main() {
    if env::args().any(|arg| arg == "-h" || arg == "--help") {
        println!(
            "用法: cargo run -p mijia-web -- [auth.json]\n\n\
             环境变量:\n  MIJIA_AUTH       auth.json 路径（优先级低于命令行参数）\n  \
             MIJIA_WEB_ADDR   监听地址，默认 127.0.0.1:8787\n  \
             MIJIA_SLEEP      设备操作间隔秒数，默认 0.5"
        );
        return;
    }

    let auth = resolve_auth_path();
    let addr: SocketAddr = env::var("MIJIA_WEB_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:8787".to_string())
        .parse()
        .expect("MIJIA_WEB_ADDR 不是合法的 host:port");

    let mijia = Mijia::new(auth.as_deref()).expect("初始化 mijia 失败");
    let state = AppState {
        mijia: Arc::new(mijia),
        cache: Arc::new(RwLock::new(HashMap::new())),
    };

    let app = Router::new()
        .route("/", get(index))
        .route("/assets/{file}", get(asset))
        .route("/api/health", get(health))
        .route("/api/devices", get(list_devices))
        .route("/api/devices/{device}", get(device_info))
        .route(
            "/api/devices/{device}/props/{prop}",
            get(get_prop).put(set_prop),
        )
        .route("/api/devices/{device}/actions/{action}", post(run_action))
        .route("/api/scenes", get(list_scenes))
        .route("/api/scenes/{scene}/run", post(run_scene))
        .with_state(state);

    match &auth {
        Some(path) => println!("凭证: {path}"),
        None => println!("凭证: 默认路径 ~/.config/mijia-api/auth.json"),
    }
    println!("米家控制台: http://{addr}");
    println!("提示: 默认只监听本机，不要在未加鉴权的情况下暴露到公网。");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .unwrap_or_else(|e| panic!("监听 {addr} 失败: {e}"));
    axum::serve(listener, app).await.expect("web server 退出");
}

fn resolve_auth_path() -> Option<String> {
    if let Some(arg) = env::args().nth(1) {
        if !arg.starts_with('-') {
            return Some(arg);
        }
    }
    if let Ok(path) = env::var("MIJIA_AUTH") {
        if !path.trim().is_empty() {
            return Some(path);
        }
    }
    if Path::new("auth.json").exists() {
        return Some("auth.json".to_string());
    }
    None
}
