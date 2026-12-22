//! The blog's backend: posts and images in Postgres, Markdown rendered and
//! sanitized here, and the built SPA served from the same origin.

mod cards;
mod config;
mod error;
mod images;
mod markdown;
mod mcp;
mod oauth;
mod posts;
mod provider;
mod session;
mod slug;
mod spa;
mod themes;

use std::sync::Arc;

use axum::extract::{DefaultBodyLimit, FromRef, State};
use axum::http::{HeaderValue, header};
use axum::routing::{delete, get, post};
use axum::{Json, Router, middleware};
use axum_extra::extract::cookie::Key;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

use config::{Config, SignIn};
use markdown::Renderer;

#[derive(Clone)]
pub struct AppState {
    cfg: Arc<Config>,
    db: PgPool,
    renderer: Arc<Renderer>,
}

impl FromRef<AppState> for Key {
    fn from_ref(state: &AppState) -> Self {
        state.cfg.session_key.clone()
    }
}

pub async fn run_server() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,blog_backend=debug")),
        )
        .init();

    let cfg = Config::from_env()?;
    if matches!(cfg.sign_in, SignIn::AnyName) {
        tracing::warn!("DEV_AUTH=1: anyone can sign in under any name; local use only");
    }

    let db = PgPoolOptions::new()
        .max_connections(8)
        .connect(&cfg.database_url)
        .await?;
    sqlx::migrate!().run(&db).await?;

    let bind = cfg.bind;
    let state = AppState {
        cfg: Arc::new(cfg),
        db,
        renderer: Arc::new(Renderer::new()),
    };
    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!(%bind, "blog listening");
    axum::serve(listener, router(state)).await?;
    Ok(())
}

fn router(state: AppState) -> Router {
    let csp = spa::csp_layer(&state.cfg.static_dir);
    let require_token = middleware::from_fn_with_state(state.clone(), oauth::require_token);
    let mcp = Router::new()
        .route_service("/mcp", mcp::service(&state))
        .layer(require_token);
    Router::new()
        .route("/status", get(status))
        .route("/auth/dev", post(session::dev_sign_in))
        .route("/auth/start", get(provider::start))
        .route("/auth/callback", get(provider::callback))
        .route("/auth/logout", post(session::sign_out))
        .route("/api/me", get(session::me))
        .route("/api/posts", get(posts::list).post(posts::create))
        .route(
            "/api/posts/{id}",
            get(posts::source).put(posts::update).delete(posts::delete),
        )
        .route("/api/posts/{id}/version", get(posts::version))
        .route("/api/posts/{id}/images", post(images::upload))
        .route("/api/read/{slug}", get(posts::read))
        .route("/api/preview", post(posts::preview))
        .route("/api/images/{id}", get(images::serve))
        .route("/api/uploads/{token}", post(images::upload_by_link))
        .route("/api/card.png", get(cards::front_page))
        .route("/api/cards/{slug}", get(cards::post))
        .route("/api/connections", get(oauth::connections))
        .route("/api/connections/{id}", delete(oauth::disconnect))
        .route("/api/oauth/asking", get(oauth::asking))
        .route("/api/oauth/allow", post(oauth::allow))
        .route("/api/oauth/refuse", post(oauth::refuse))
        .route("/oauth/register", post(oauth::register))
        .route("/oauth/token", post(oauth::token))
        .route(
            "/.well-known/oauth-protected-resource",
            get(oauth::resource_metadata),
        )
        .route(
            "/.well-known/oauth-protected-resource/mcp",
            get(oauth::resource_metadata),
        )
        .route(
            "/.well-known/oauth-authorization-server",
            get(oauth::server_metadata),
        )
        .merge(mcp)
        .fallback(get(spa::serve))
        .layer(DefaultBodyLimit::max(images::MAX_BYTES))
        // After `.fallback`: a layer wraps only what is already in the router.
        .layer(csp)
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn status(State(state): State<AppState>) -> Json<serde_json::Value> {
    let db_healthy = sqlx::query("SELECT 1").execute(&state.db).await.is_ok();
    Json(serde_json::json!({
        "service": "blog",
        "version": env!("CARGO_PKG_VERSION"),
        "db_healthy": db_healthy,
    }))
}
