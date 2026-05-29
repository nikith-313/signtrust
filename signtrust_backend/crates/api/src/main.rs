use axum::{extract::{DefaultBodyLimit, State}, routing::get, Router};
use axum::http::{header, Method};
use dotenvy::dotenv;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::env;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tower_governor::{governor::GovernorConfigBuilder, key_extractor::SmartIpKeyExtractor, GovernorLayer};
use tower_http::cors::{AllowOrigin, CorsLayer};
use tracing::info;
use tracing_subscriber;
use axum::middleware as axum_middleware;

mod handlers;
mod middleware;
mod models;
mod routes;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwt_secret: String,
}

// 25 MB upload cap — applies to multipart and JSON bodies
const MAX_BODY_BYTES: usize = 25 * 1024 * 1024;

#[tokio::main]
async fn main() {
    dotenv().ok();
    tracing_subscriber::fmt::init();

    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set in .env");
    let host = env::var("HOST")
    .unwrap_or_else(|_| "0.0.0.0".to_string());
    let port = env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let address = format!("{}:{}", host, port);

    // B17 — bounded pool with timeouts
    let pool = PgPoolOptions::new()
        .max_connections(20)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&database_url)
        .await
        .expect("Failed to connect to database");

    info!("Connected to database");

    // B10 — make sure uploads dir exists on startup
    if let Err(e) = tokio::fs::create_dir_all("uploads").await {
        tracing::warn!("could not create uploads directory: {}", e);
    }

    let jwt_secret = env::var("JWT_SECRET").expect("JWT_SECRET must be set in .env");

    let state = AppState {
        db: pool,
        jwt_secret,
    };

    // B13 — CORS for the frontend
    let cors_origins =
        env::var("CORS_ORIGINS").unwrap_or_else(|_| "http://localhost:5173".to_string());
    let allow_origin = AllowOrigin::list(
        cors_origins
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok()),
    );
    let cors = CorsLayer::new()
        .allow_origin(allow_origin)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE]);

    // public routes — no auth needed
    let public_routes = Router::new()
        .route("/health", get(health_check))
        .merge(routes::app_router());

    // B16 — per-IP rate limit on /auth/login (5 burst, ~1 req/sec sustained).
    // SmartIpKeyExtractor honours X-Forwarded-For / X-Real-IP / Forwarded so the
    // limit still works per-client when running behind a reverse proxy.
    let login_governor_conf = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(1)
            .burst_size(5)
            .key_extractor(SmartIpKeyExtractor)
            .finish()
            .expect("invalid login governor config"),
    );
    let login_routes = routes::login_router().layer(GovernorLayer {
        config: login_governor_conf,
    });

    // protected routes — auth required
    let protected_routes = Router::new()
        .merge(routes::protected_router())
        .layer(axum_middleware::from_fn_with_state(
            state.clone(),
            middleware::auth_middleware,
        ));

    let app = Router::new()
        .merge(public_routes)
        .merge(login_routes)
        .merge(protected_routes)
        // B11 — global body limit
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(cors)
        .with_state(state.clone());

    info!("Server running on http://{}", address);
    let listener = tokio::net::TcpListener::bind(&address).await.unwrap();

    // Periodic cleanup of expired revoked-token rows so the table doesn't grow
    // unbounded. Runs every hour.
    {
        let db = state.db.clone();
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(60 * 60));
            loop {
                tick.tick().await;
                match sqlx::query!("DELETE FROM revoked_tokens WHERE expires_at < NOW()")
                    .execute(&db).await
                {
                    Ok(r) if r.rows_affected() > 0 => info!("revoked_tokens cleanup: removed {} rows", r.rows_affected()),
                    Ok(_) => {}
                    Err(e) => tracing::warn!("revoked_tokens cleanup failed: {}", e),
                }
            }
        });
    }

    // B18 — graceful shutdown
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
        .with_graceful_shutdown(shutdown_signal())
        .await
        .unwrap();
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    info!("shutdown signal received, draining requests…");
}

async fn health_check(State(state): State<AppState>) -> String {
    let row: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM companies")
        .fetch_one(&state.db)
        .await
        .unwrap_or((0,));

    format!("ok — server running, companies in db: {}", row.0)
}
