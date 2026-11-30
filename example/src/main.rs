//! Minimal web console for `mijia-core`.
//!
//! The Rust core owns the protocol; this binary only exposes it over HTTP and
//! serves one static page. Everything is JSON in / JSON out, the same shape as
//! the C ABI, so the endpoints map 1:1 to core methods.
//!
//! Run: `cargo run -p mijia-web -- /path/to/auth.json`

use std::env;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use axum::extract::{Path as UrlPath, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use mijia::Mijia;
use serde::Deserialize;
use serde_json::{json, Value};

const INDEX: &str = include_str!("../index.html");

#[derive(Clone)]
struct AppState {
    mijia: Arc<Mijia>,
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

async fn index() -> Html<&'static str> {
    Html(INDEX)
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
            json!({
                "did": d["did"],
                "name": d["name"],
                "model": d["model"],
                "online": d["isOnline"],
                "home": d["home"],
                "room": d["room"],
                "spec_type": d["spec_type"],
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(Value::Array(devices)))
}

async fn device_info(State(state): State<AppState>, UrlPath(device): UrlPath<String>) -> ApiResult {
    let info = call(&state, "device_info", json!({ "device": device })).await?;
    Ok(Json(info))
}

async fn get_prop(
    State(state): State<AppState>,
    UrlPath((device, prop)): UrlPath<(String, String)>,
) -> ApiResult {
    let result = call(
        &state,
        "get_prop",
        json!({ "device": device, "prop": prop }),
    )
    .await?;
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
        json!({ "device": device, "prop": prop, "value": body.value }),
    )
    .await?;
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
    };

    let app = Router::new()
        .route("/", get(index))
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
