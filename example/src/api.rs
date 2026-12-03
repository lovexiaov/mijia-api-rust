//! JSON API over `mijia-core`.

use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::{Path as UrlPath, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::kind::device_kind;
use crate::state::{call, ApiError, ApiResult, AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(api_index))
        .route("/health", get(health))
        .route("/devices", get(list_devices))
        .route("/devices/{device}", get(device_info))
        .route("/devices/{device}/stats", get(device_stats))
        .route("/devices/{device}/history", get(device_history))
        .route("/devices/{device}/props", get(get_props).put(set_props))
        .route(
            "/devices/{device}/props/{prop}",
            get(get_prop).put(set_prop),
        )
        .route("/devices/{device}/actions/{action}", post(run_action))
        .route("/scenes", get(list_scenes))
        .route("/scenes/{scene}/run", post(run_scene))
        .route("/login/begin", post(login_begin))
        .route("/login/poll", post(login_poll))
}

async fn api_index() -> Json<Value> {
    Json(json!({
        "name": "mijia-web",
        "version": env!("CARGO_PKG_VERSION"),
        "core": mijia::VERSION,
        "endpoints": [
            "/api/health",
            "/api/devices",
            "/api/devices/{device}",
            "/api/devices/{device}/stats",
            "/api/devices/{device}/history",
            "/api/devices/{device}/props",
            "/api/devices/{device}/props/{prop}",
            "/api/devices/{device}/actions/{action}",
            "/api/scenes",
            "/api/scenes/{scene}/run",
            "/api/login/begin",
            "/api/login/poll",
        ],
    }))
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
        "dry_run": info["dry_run"],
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
    state.remember_keys(&device, &info);
    Ok(Json(info))
}

#[derive(Deserialize)]
struct StatsQuery {
    prop: Option<String>,
    key: Option<String>,
    #[serde(rename = "type", default = "default_stats_type")]
    data_type: String,
    #[serde(default = "default_stats_days")]
    days: i64,
    limit: Option<u32>,
}

#[derive(Deserialize)]
struct HistoryQuery {
    prop: Option<String>,
    key: Option<String>,
    #[serde(default = "default_stats_days")]
    days: i64,
    limit: Option<u32>,
    mode: Option<String>,
}

fn default_stats_type() -> String {
    "stat_day_v3".to_string()
}

fn default_stats_days() -> i64 {
    7
}

fn now_secs() -> Result<i64, ApiError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .map_err(|error| ApiError::internal(format!("系统时间异常: {error}")))
}

/// Accept both `prop.5.1` (statistics) and `5.1` (raw device data).
fn bare_key(key: &str) -> &str {
    let key = key.trim();
    key.strip_prefix("prop.").unwrap_or(key)
}

async fn resolve_key(
    state: &AppState,
    device: &str,
    prop: &str,
    key: Option<String>,
) -> Result<String, ApiError> {
    if let Some(key) = key.filter(|key| !key.trim().is_empty()) {
        return Ok(bare_key(&key).to_string());
    }
    if prop.is_empty() {
        return Err(ApiError::bad_request("缺少 prop 或 key"));
    }
    if let Some(key) = state.key_for(device, prop) {
        return Ok(key);
    }
    let info = call(state, "device_info", json!({ "device": device })).await?;
    state.remember_keys(device, &info);
    state
        .key_for(device, prop)
        .ok_or_else(|| ApiError::not_found(format!("设备 {device} 没有属性 {prop}")))
}

/// The statistics API returns values as strings such as `"[12.5]"`; take the
/// first numeric token so the chart does not need to know device-specific
/// payload shapes.
fn first_number(text: &str) -> Option<f64> {
    let mut token = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() || matches!(ch, '-' | '+' | '.' | 'e' | 'E') {
            token.push(ch);
        } else if !token.is_empty() {
            if let Ok(value) = token.parse::<f64>() {
                return Some(value);
            }
            token.clear();
        }
    }
    token.parse::<f64>().ok()
}

fn history_points(raw: &Value) -> Vec<Value> {
    let mut points = raw
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let time = item["time"].as_i64()?;
            let value = item["value"].clone();
            let text = value
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| value.to_string());
            let number = first_number(&text)?;
            Some(json!({ "time": time, "value": number, "raw": value }))
        })
        .collect::<Vec<_>>();
    points.sort_by_key(|point| point["time"].as_i64().unwrap_or(0));
    points
}

fn is_energy_prop(prop: &str) -> bool {
    matches!(
        prop,
        "power-consumption"
            | "electricity"
            | "elec-count"
            | "power-cost"
            | "water-consumption"
            | "gas-consumption"
    )
}

/// Query `/v2/user/statistics` and normalize its aggregated buckets.
async fn stats_points(
    state: &AppState,
    device: &str,
    key: &str,
    days: i64,
    limit: u32,
) -> Result<(Vec<Value>, String), ApiError> {
    let now = now_secs()?;
    let mut types = if days <= 1 {
        vec!["stat_hour_v3".to_string(), "stat_day_v3".to_string()]
    } else {
        vec!["stat_day_v3".to_string()]
    };
    // Older devices use the same type without the `_v3` suffix.
    for data_type in types.clone() {
        if let Some(no_v3) = data_type.strip_suffix("_v3") {
            types.push(no_v3.to_string());
        }
    }

    let mut last_error = None;
    for data_type in types {
        let params = json!({
            "did": device,
            "key": format!("prop.{key}"),
            "data_type": &data_type,
            "limit": limit,
            "time_start": now - days * 86_400,
            "time_end": now,
        });
        match call(state, "statistics", params).await {
            Ok(raw) => return Ok((history_points(&raw), data_type)),
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error.unwrap_or_else(|| ApiError::bad_request("没有统计数据")))
}

/// Query `/user/get_user_device_data` page by page. The cloud caps each
/// response at 1000 points, so dense properties need multiple pages for
/// longer ranges.
async fn raw_points(
    state: &AppState,
    device: &str,
    key: &str,
    days: i64,
    limit: u32,
) -> Result<(Vec<Value>, bool), ApiError> {
    const MAX_PAGES: usize = 20;
    let now = now_secs()?;
    let start = now - days * 86_400;
    let mut end = now + 60;
    let mut points = Vec::new();
    let mut truncated = false;

    for page in 0..MAX_PAGES {
        let raw = call(
            state,
            "device_data",
            json!({
                "did": device,
                "key": key,
                "type": "prop",
                "time_start": start,
                "time_end": end,
                "limit": limit,
            }),
        )
        .await?;
        let items = raw.as_array().cloned().unwrap_or_default();
        if items.is_empty() {
            break;
        }

        let mut oldest = end;
        for item in &items {
            if let Some(time) = item["time"].as_i64() {
                oldest = oldest.min(time);
            }
        }
        points.extend(history_points(&Value::Array(items.clone())));

        if oldest <= start || items.len() < limit as usize {
            break;
        }
        if page + 1 == MAX_PAGES {
            truncated = true;
            break;
        }
        end = oldest - 1;
    }

    let mut by_time = std::collections::BTreeMap::new();
    for point in points {
        if let Some(time) = point["time"].as_i64() {
            by_time.insert(time, point);
        }
    }
    Ok((by_time.into_values().collect(), truncated))
}

async fn device_stats(
    State(state): State<AppState>,
    UrlPath(device): UrlPath<String>,
    Query(query): Query<StatsQuery>,
) -> ApiResult {
    let prop = query.prop.unwrap_or_default();
    let key = resolve_key(&state, &device, &prop, query.key).await?;

    let days = query.days.clamp(1, 365);
    let limit = query
        .limit
        .unwrap_or_else(|| {
            if query.data_type.contains("hour") {
                days.saturating_mul(24).min(1000) as u32
            } else {
                days as u32
            }
        })
        .clamp(1, 1000);
    let now = now_secs()?;

    let mut data_type = query.data_type;
    let params = json!({
        "did": &device,
        "key": format!("prop.{key}"),
        "data_type": &data_type,
        "limit": limit,
        "time_start": now - days * 86_400,
        "time_end": now,
    });
    let mut result = call(&state, "statistics", params).await;

    // Older devices use the same statistics type without the `_v3` suffix.
    if let Err(error) = &result {
        if error.message().starts_with("code: -8") {
            if let Some(fallback) = data_type.strip_suffix("_v3") {
                let fallback = fallback.to_string();
                let retry = json!({
                    "did": &device,
                    "key": format!("prop.{key}"),
                    "data_type": &fallback,
                    "limit": limit,
                    "time_start": now - days * 86_400,
                    "time_end": now,
                });
                result = call(&state, "statistics", retry).await;
                data_type = fallback;
            }
        }
    }

    let raw = result?;
    let points = history_points(&raw);
    Ok(Json(json!({
        "device": device,
        "prop": prop,
        "key": format!("prop.{key}"),
        "type": data_type,
        "days": days,
        "limit": limit,
        "count": points.len(),
        "points": points,
    })))
}

async fn device_history(
    State(state): State<AppState>,
    UrlPath(device): UrlPath<String>,
    Query(query): Query<HistoryQuery>,
) -> ApiResult {
    let prop = query.prop.unwrap_or_default();
    let key = resolve_key(&state, &device, &prop, query.key).await?;
    let days = query.days.clamp(1, 365);
    let page_limit = query.limit.unwrap_or(1000).clamp(1, 1000);
    let mode = query.mode.unwrap_or_else(|| "auto".to_string());

    // Energy properties have meaningful daily aggregates; everything else is
    // better served by the raw report stream.
    if mode != "raw" && (mode == "stats" || is_energy_prop(&prop)) {
        let stats_limit = if days <= 1 {
            days.saturating_mul(24).min(1000) as u32
        } else {
            days as u32
        };
        match stats_points(&state, &device, &key, days, stats_limit).await {
            Ok((points, data_type)) => {
                if !points.is_empty() || mode == "stats" {
                    return Ok(Json(json!({
                        "device": device,
                        "prop": prop,
                        "key": key,
                        "mode": "stats",
                        "type": data_type,
                        "days": days,
                        "count": points.len(),
                        "truncated": false,
                        "points": points,
                    })));
                }
            }
            Err(error) => {
                if mode == "stats" {
                    return Err(error);
                }
            }
        }
    }

    let (points, truncated) = raw_points(&state, &device, &key, days, page_limit).await?;
    Ok(Json(json!({
        "device": device,
        "prop": prop,
        "key": key,
        "mode": "raw",
        "type": "prop",
        "days": days,
        "count": points.len(),
        "truncated": truncated,
        "points": points,
    })))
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
struct PropsQuery {
    names: Option<String>,
}

/// Batch read: one cloud request for all visible properties on a detail page.
async fn get_props(
    State(state): State<AppState>,
    UrlPath(device): UrlPath<String>,
    Query(query): Query<PropsQuery>,
) -> ApiResult {
    let names = query.names.unwrap_or_default();
    let names = names
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>();
    if names.is_empty() {
        return Err(ApiError::bad_request("缺少 names 参数"));
    }

    let result = call(
        &state,
        "get_props",
        json!({ "device": &device, "props": names }),
    )
    .await?;
    if let Some(values) = result["values"].as_object() {
        for (name, value) in values {
            if !value.is_null() {
                state.remember(&device, name, value.clone());
            }
        }
    }
    Ok(Json(result))
}

#[derive(Deserialize)]
struct SetPropsBody {
    values: serde_json::Map<String, Value>,
}

/// Batch write: apply a preset (mode + temperature + fan) in one request.
async fn set_props(
    State(state): State<AppState>,
    UrlPath(device): UrlPath<String>,
    Json(body): Json<SetPropsBody>,
) -> ApiResult {
    if body.values.is_empty() {
        return Err(ApiError::bad_request("values 不能为空"));
    }
    let result = call(
        &state,
        "set_props",
        json!({ "device": &device, "values": body.values }),
    )
    .await?;
    if let Some(values) = result["values"].as_object() {
        for (name, value) in values {
            state.remember(&device, name, value.clone());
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

/// Start a QR login flow. Returns `{refreshed: true}` when the saved credential
/// is still valid, otherwise `{qr_url, login_url, message}`.
async fn login_begin(State(state): State<AppState>) -> ApiResult {
    Ok(Json(call(&state, "login_begin", json!({})).await?))
}

#[derive(Deserialize)]
struct LoginPollBody {
    timeout: Option<u64>,
}

fn poll_timeout(timeout: Option<u64>) -> u64 {
    timeout.unwrap_or(25).clamp(5, 90)
}

/// Wait for the user to confirm the QR login. Kept intentionally short so the
/// browser can re-poll without hitting the 120-second request timeout; a failed
/// poll leaves the pending QR intact on the core side, so retrying is safe.
async fn login_poll(State(state): State<AppState>, body: Option<Json<LoginPollBody>>) -> ApiResult {
    let timeout = poll_timeout(body.and_then(|Json(body)| body.timeout));
    Ok(Json(
        call(&state, "login_poll", json!({ "timeout": timeout })).await?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_values_are_normalized() {
        assert_eq!(first_number("[12.5]"), Some(12.5));
        assert_eq!(first_number("[0,3]"), Some(0.0));
        assert_eq!(first_number("[true]"), None);

        let points = history_points(&json!([
            { "time": 2, "value": "[3.5]" },
            { "time": 1, "value": "[2]" },
        ]));
        assert_eq!(points.len(), 2);
        assert_eq!(points[0]["time"], 1);
        assert_eq!(points[1]["value"], 3.5);
    }

    #[test]
    fn keys_and_energy_modes() {
        assert_eq!(bare_key("prop.5.1"), "5.1");
        assert_eq!(bare_key(" 5.1 "), "5.1");
        assert!(is_energy_prop("power-consumption"));
        assert!(is_energy_prop("electricity"));
        assert!(!is_energy_prop("temperature"));
    }

    #[test]
    fn login_poll_timeout_is_bounded() {
        assert_eq!(poll_timeout(None), 25);
        assert_eq!(poll_timeout(Some(1)), 5);
        assert_eq!(poll_timeout(Some(45)), 45);
        assert_eq!(poll_timeout(Some(600)), 90);
    }
}
