pub mod apps;
pub mod auth_admin;
pub mod config;
pub mod login;
pub mod ratelimit;

use crate::admin_store::AdminStore;
use crate::config::ConsoleConfig;
use crate::embed::Asset;
use axum::{
    body::Body,
    http::{header, HeaderMap, StatusCode, Uri},
    response::Response,
    routing::{get, patch, post},
    Router,
};
use ratelimit::RateLimiter;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct AppState {
    pub config: ConsoleConfig,
    pub store: AdminStore,
    pub rate_limiter: Arc<Mutex<RateLimiter>>,
}

pub fn create_router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/api/config", get(config::get_admin_config))
        .route("/api/login", post(login::admin_login))
        .route("/api/logout", post(login::admin_logout))
        .route("/api/me", get(login::admin_me))
        .route("/api/apps", get(apps::list_apps).post(apps::create_app))
        .route("/api/apps/:id", get(apps::get_app))
        .route("/api/apps/:id/secrets", get(apps::get_app_secrets))
        .route(
            "/api/apps/:id/auth/providers",
            get(auth_admin::get_providers).put(auth_admin::update_providers),
        )
        .route(
            "/api/apps/:id/auth/users",
            get(auth_admin::list_users).post(auth_admin::create_user),
        )
        .route(
            "/api/apps/:id/auth/users/:uid",
            patch(auth_admin::update_user).delete(auth_admin::delete_user),
        )
        .route(
            "/api/apps/:id/auth/users/:uid/reset-password",
            post(auth_admin::reset_user_password),
        )
        .fallback(static_or_spa_handler)
        .with_state(state)
}

async fn healthz() -> (StatusCode, &'static str) {
    (StatusCode::OK, "OK")
}

pub fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers.get(header::COOKIE)?.to_str().ok().and_then(|c| {
        c.split(';')
            .map(|s| s.trim())
            .find(|s| s.starts_with(&format!("{}=", name)))
            .map(|s| s[name.len() + 1..].to_string())
    })
}

async fn static_or_spa_handler(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let target_file = if path.is_empty() { "index.html" } else { path };

    if let Some(file) = Asset::get(target_file) {
        let mime = mime_guess::from_path(target_file).first_or_octet_stream();
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime.as_ref())
            .body(Body::from(file.data))
            .unwrap_or_else(|_| Response::new(Body::empty()))
    } else if let Some(index) = Asset::get("index.html") {
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .body(Body::from(index.data))
            .unwrap_or_else(|_| Response::new(Body::empty()))
    } else {
        Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header(header::CONTENT_TYPE, "text/plain")
            .body(Body::from(
                "Console UI assets not found. Run 'npm run build' inside ui/.",
            ))
            .unwrap_or_else(|_| Response::new(Body::empty()))
    }
}
