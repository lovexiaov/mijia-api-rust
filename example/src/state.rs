//! Shared application state and the small error type used by every handler.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use mijia::Mijia;
use serde_json::{json, Value};

use crate::ai_config::AiConfigStore;

#[derive(Clone)]
pub struct AppState {
    pub mijia: Arc<Mijia>,
    /// Persisted AI provider settings (file overrides env, hot-reloaded).
    pub ai_config: Arc<AiConfigStore>,
    /// Last values seen per device/property.
    ///
    /// The Xiaomi cloud round-trip is ~0.5s per property, so a cold page would
    /// otherwise show "—" until the sequential refresh reaches each device.
    /// This in-memory cache lets the list and detail pages paint immediately
    /// with the last known state, then refresh in the background.
    cache: Arc<RwLock<HashMap<String, HashMap<String, Value>>>>,
    /// `prop` name -> `siid.piid`, used by the history endpoints.
    keys: Arc<RwLock<HashMap<String, HashMap<String, String>>>>,
}

impl AppState {
    pub fn new(mijia: Mijia, auth_path: Option<&str>) -> Self {
        Self {
            mijia: Arc::new(mijia),
            ai_config: Arc::new(AiConfigStore::new(auth_path)),
            cache: Arc::new(RwLock::new(HashMap::new())),
            keys: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn remember(&self, device: &str, prop: &str, value: Value) {
        if let Ok(mut cache) = self.cache.write() {
            cache
                .entry(device.to_string())
                .or_default()
                .insert(prop.to_string(), value);
        }
    }

    pub fn snapshot(&self, device: &str) -> Value {
        self.cache
            .read()
            .ok()
            .and_then(|cache| cache.get(device).cloned())
            .map(|values| json!(values))
            .unwrap_or(Value::Null)
    }

    pub fn remember_keys(&self, device: &str, info: &Value) {
        let mut map = HashMap::new();
        for prop in info["properties"].as_array().into_iter().flatten() {
            let name = prop["name"].as_str().unwrap_or("");
            let siid = prop["method"]["siid"].as_i64();
            let piid = prop["method"]["piid"].as_i64();
            if let (false, Some(siid), Some(piid)) = (name.is_empty(), siid, piid) {
                map.insert(name.to_string(), format!("{siid}.{piid}"));
            }
        }
        if !map.is_empty() {
            if let Ok(mut keys) = self.keys.write() {
                keys.insert(device.to_string(), map);
            }
        }
    }

    pub fn key_for(&self, device: &str, prop: &str) -> Option<String> {
        self.keys
            .read()
            .ok()
            .and_then(|keys| keys.get(device).and_then(|map| map.get(prop).cloned()))
    }
}

pub type ApiResult = Result<Json<Value>, ApiError>;

/// Unified handler error: keeps the HTTP status next to the human-readable
/// message so the UI can show `{"error": "..."}` for every failure.
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }

    /// A failure returned by the Xiaomi cloud or the Rust core.
    pub fn upstream(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_GATEWAY,
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: message.into(),
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

/// Run a core call on the blocking pool; the core does synchronous HTTP.
pub async fn call(state: &AppState, method: &str, params: Value) -> Result<Value, ApiError> {
    let mijia = Arc::clone(&state.mijia);
    let method = method.to_string();
    tokio::task::spawn_blocking(move || mijia.call(&method, &params))
        .await
        .map_err(|error| ApiError::internal(format!("后台任务失败: {error}")))?
        .map_err(ApiError::upstream)
}
