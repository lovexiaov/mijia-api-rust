//! Embedded single-page console assets.

use axum::extract::Path;
use axum::http::{header, StatusCode, Uri};
use axum::response::{Html, IntoResponse, Response};
use axum::Json;
use serde_json::json;

const INDEX: &str = include_str!("../index.html");
const APP_CSS: &str = include_str!("../assets/app.css");
const CORE_JS: &str = include_str!("../assets/core.js");
const HEROES_JS: &str = include_str!("../assets/heroes.js");
const VIEWS_JS: &str = include_str!("../assets/views.js");
const APP_JS: &str = include_str!("../assets/app.js");
const LOGIN_JS: &str = include_str!("../assets/login.js");
const ASSISTANT_JS: &str = include_str!("../assets/assistant.js");

pub async fn index() -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Html(INDEX)).into_response()
}

pub async fn asset(Path(file): Path<String>) -> Response {
    let (body, content_type) = match file.as_str() {
        "app.css" => (APP_CSS, "text/css; charset=utf-8"),
        "core.js" => (CORE_JS, "text/javascript; charset=utf-8"),
        "heroes.js" => (HEROES_JS, "text/javascript; charset=utf-8"),
        "views.js" => (VIEWS_JS, "text/javascript; charset=utf-8"),
        "app.js" => (APP_JS, "text/javascript; charset=utf-8"),
        "login.js" => (LOGIN_JS, "text/javascript; charset=utf-8"),
        "assistant.js" => (ASSISTANT_JS, "text/javascript; charset=utf-8"),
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

/// JSON 404 for API paths, plain 404 for everything else.
pub async fn fallback(uri: Uri) -> Response {
    if uri.path() == "/api" || uri.path().starts_with("/api/") {
        (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "接口不存在" })),
        )
            .into_response()
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}
