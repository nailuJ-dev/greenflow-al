use std::{
    env,
    net::SocketAddr,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

use anyhow::Context;
use axum::{
    extract::{DefaultBodyLimit, State},
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::Serialize;
use tower_http::{
    catch_panic::CatchPanicLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    trace::TraceLayer,
};
use tracing::info;
use greenflow_al_core::{PlanningRequest, plan_experiments};

struct AppState {
    started: Instant,
    requests: AtomicU64,
    rejected: AtomicU64,
    concurrency: Arc<tokio::sync::Semaphore>,
    request_timeout: Duration,
    api_key: Option<Arc<str>>,
}

#[derive(Debug, Serialize)]
struct Health<'a> {
    status: &'a str,
    version: &'a str,
    uptime_seconds: u64,
}

fn process(request: PlanningRequest) -> anyhow::Result<serde_json::Value> {
    Ok(serde_json::to_value(plan_experiments(&request)?)?)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing();
    let bind: SocketAddr = env::var("APP_BIND")
        .unwrap_or_else(|_| "0.0.0.0:8080".to_owned())
        .parse()
        .context("APP_BIND must be a socket address")?;
    let max_body_bytes =
        parse_bounded_env("APP_MAX_BODY_BYTES", 1_048_576, 1, 16 * 1024 * 1024)?;
    let max_concurrency = parse_bounded_env("APP_MAX_CONCURRENCY", 32, 1, 1_024)?;
    let request_timeout_seconds =
        parse_bounded_env("APP_REQUEST_TIMEOUT_SECONDS", 30, 1, 300)?;
    let state = Arc::new(AppState {
        started: Instant::now(),
        requests: AtomicU64::new(0),
        rejected: AtomicU64::new(0),
        concurrency: Arc::new(tokio::sync::Semaphore::new(max_concurrency)),
        request_timeout: Duration::from_secs(u64::try_from(request_timeout_seconds)?),
        api_key: parse_api_key()?,
    });
    let app = Router::new()
        .route("/healthz", get(health))
        .route("/readyz", get(health))
        .route("/metrics", get(metrics))
        .route("/v1/suggest", post(handle))
        .with_state(state)
        .layer(DefaultBodyLimit::max(max_body_bytes))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(CatchPanicLayer::new())
        .layer(TraceLayer::new_for_http());
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .with_context(|| format!("failed to bind {bind}"))?;
    info!(%bind, "service started");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("HTTP server failed")
}

async fn health(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(Health {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        uptime_seconds: state.started.elapsed().as_secs(),
    })
}

async fn metrics(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let requests = state.requests.load(Ordering::Relaxed);
    let rejected = state.rejected.load(Ordering::Relaxed);
    let body = format!(
        "# TYPE greenflow_al_requests_total counter\n\
         greenflow_al_requests_total {requests}\n\
         # TYPE greenflow_al_rejected_total counter\n\
         greenflow_al_rejected_total {rejected}\n"
    );
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], body)
}

async fn handle(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PlanningRequest>,
) -> Result<impl IntoResponse, ApiError> {
    if !authorized(&headers, state.api_key.as_deref()) {
        state.rejected.fetch_add(1, Ordering::Relaxed);
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "authorization failed",
        ));
    }
    let permit = state
        .concurrency
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| {
            ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "service is shutting down",
            )
        })?;
    state.requests.fetch_add(1, Ordering::Relaxed);
    let joined = tokio::time::timeout(
        state.request_timeout,
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            process(request)
        }),
    )
    .await
    .map_err(|_| ApiError::new(StatusCode::REQUEST_TIMEOUT, "request timed out"))?;
    let response = joined
        .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "worker task failed"))?
        .map_err(|error| {
            tracing::warn!(%error, "domain evaluation failed");
            ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "request could not be processed",
            )
        })?;
    Ok((StatusCode::OK, Json(response)))
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    public_message: &'static str,
}

impl ApiError {
    const fn new(status: StatusCode, public_message: &'static str) -> Self {
        Self {
            status,
            public_message,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        tracing::warn!(status = %self.status, "request rejected");
        (
            self.status,
            Json(serde_json::json!({"error": self.public_message})),
        )
            .into_response()
    }
}

fn authorized(headers: &HeaderMap, configured: Option<&str>) -> bool {
    let Some(expected) = configured else {
        return true;
    };
    let Some(value) = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let Some(provided) = value.strip_prefix("Bearer ") else {
        return false;
    };
    constant_time_eq(provided.as_bytes(), expected.as_bytes())
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right)
        .fold(0_u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

fn parse_api_key() -> anyhow::Result<Option<Arc<str>>> {
    match env::var("APP_API_KEY") {
        Ok(value) => {
            anyhow::ensure!(
                !value.is_empty() && value.len() <= 256,
                "APP_API_KEY must contain 1..=256 bytes"
            );
            Ok(Some(Arc::<str>::from(value)))
        }
        Err(env::VarError::NotPresent) => Ok(None),
        Err(error) => Err(error).context("APP_API_KEY contains invalid Unicode"),
    }
}

fn parse_bounded_env(
    name: &'static str,
    default: usize,
    minimum: usize,
    maximum: usize,
) -> anyhow::Result<usize> {
    let value = env::var(name)
        .unwrap_or_else(|_| default.to_string())
        .parse::<usize>()
        .with_context(|| format!("{name} must be a positive integer"))?;
    anyhow::ensure!(
        (minimum..=maximum).contains(&value),
        "{name} must be in {minimum}..={maximum}"
    );
    Ok(value)
}

fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .json()
        .with_current_span(true)
        .with_span_list(true)
        .init();
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "failed to install Ctrl+C handler");
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => tracing::error!(%error, "failed to install SIGTERM handler"),
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    info!("shutdown signal received");
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn missing_configuration_allows_request() {
        assert!(authorized(&HeaderMap::new(), None));
    }

    #[test]
    fn bearer_key_is_checked() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer correct"),
        );
        assert!(authorized(&headers, Some("correct")));
        assert!(!authorized(&headers, Some("incorrect")));
    }
}
