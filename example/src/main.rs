//! Web console for `mijia-core`.
//!
//! The Rust core owns the protocol; this binary exposes it over HTTP and serves
//! one static page. Everything is JSON in / JSON out, the same shape as the C
//! ABI, so the endpoints map 1:1 to core methods.
//!
//! Run: `cargo run -p mijia-web -- /path/to/auth.json`

mod api;
mod ai_config;
mod assets;
mod chat;
mod kind;
mod state;

use std::env;
use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;

use axum::extract::DefaultBodyLimit;
use axum::http::{header, HeaderName, HeaderValue, StatusCode};
use axum::routing::get;
use axum::Router;
use mijia::Mijia;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::compression::CompressionLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;
use tracing_subscriber::EnvFilter;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use state::AppState;

#[tokio::main]
async fn main() {
    init_tracing();

    if env::args().any(|arg| arg == "-h" || arg == "--help") {
        println!(
            "用法: cargo run -p mijia-web -- [auth.json]\n\n\
             环境变量:\n  MIJIA_AUTH       auth.json 路径（优先级低于命令行参数）\n  \
             MIJIA_WEB_ADDR   监听地址，默认 127.0.0.1:8787\n  \
             MIJIA_SLEEP      设备操作间隔秒数，默认 0.5\n  \
             RUST_LOG         日志级别，默认 mijia_web=info,tower_http=info"
        );
        return;
    }

    let auth = resolve_auth_path();
    let addr: SocketAddr = env::var("MIJIA_WEB_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:8787".to_string())
        .parse()
        .expect("MIJIA_WEB_ADDR 不是合法的 host:port");

    let mijia = Mijia::new(auth.as_deref()).expect("初始化 mijia 失败");
    let app = router(AppState::new(mijia, auth.as_deref()));

    match &auth {
        Some(path) => tracing::info!(path, "凭证"),
        None => tracing::info!("凭证: 默认路径 ~/.config/mijia-api/auth.json"),
    }
    tracing::info!(%addr, "米家控制台已启动");
    tracing::warn!("默认只监听本机，不要在未加鉴权的情况下暴露到公网");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .unwrap_or_else(|e| panic!("监听 {addr} 失败: {e}"));
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("web server 退出");
}

fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(assets::index))
        .route("/assets/{file}", get(assets::asset))
        .nest("/api", api::router())
        .merge(SwaggerUi::new("/docs").url("/openapi.json", api::ApiDoc::openapi()))
        .fallback(assets::fallback)
        .with_state(state)
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(CompressionLayer::new())
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(120),
        ))
        .layer(CatchPanicLayer::new())
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("referrer-policy"),
            HeaderValue::from_static("no-referrer"),
        ))
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("mijia_web=info,tower_http=info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .compact()
        .init();
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.expect("监听 Ctrl+C 失败");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("监听 SIGTERM 失败")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("收到退出信号，正在关闭");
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
