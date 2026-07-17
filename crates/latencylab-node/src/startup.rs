use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use async_graphql::http::{playground_source, GraphQLPlaygroundConfig};
use async_graphql_axum::{GraphQLRequest, GraphQLResponse, GraphQLSubscription};
use axum::extract::State;
use axum::response::{Html, IntoResponse};
use axum::routing::get;
use axum::Router;
use latencylab_api::{ApiContext, LlSchema};
use latencylab_core::{EngineConfig, LatencyEngine};
use latencylab_infra::{BroadcastEventSink, DefaultTransportFactory, MemoryRunRepository};
use latencylab_resilience::SystemClock;
use metrics_exporter_prometheus::PrometheusHandle;
use tokio::net::TcpListener;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

/// The wired-up application components, sharing a single event bus and run store
/// between the write and read paths.
#[derive(Clone)]
pub struct AppComponents {
    /// The latency engine.
    pub engine: Arc<LatencyEngine<SystemClock>>,
    /// The transport factory.
    pub factory: Arc<DefaultTransportFactory>,
    /// The shared broadcast bus.
    pub bus: Arc<BroadcastEventSink>,
    /// The shared in-memory run store.
    pub repo: Arc<MemoryRunRepository>,
}

impl AppComponents {
    /// Project into the GraphQL API context.
    #[must_use]
    pub fn api_context(&self) -> ApiContext {
        ApiContext {
            engine: self.engine.clone(),
            factory: self.factory.clone(),
            repo: self.repo.clone(),
            events: self.bus.clone(),
        }
    }
}

/// Build the application graph: adapters, engine, factory.
#[must_use]
pub fn build_context(bus_capacity: usize) -> AppComponents {
    let repo = Arc::new(MemoryRunRepository::new());
    let bus = Arc::new(BroadcastEventSink::new(bus_capacity));
    let engine = Arc::new(LatencyEngine::new(
        repo.clone(),
        bus.clone(),
        Arc::new(SystemClock),
        EngineConfig::default(),
    ));
    AppComponents {
        engine,
        factory: Arc::new(DefaultTransportFactory::new()),
        bus,
        repo,
    }
}

async fn graphql_handler(State(schema): State<LlSchema>, req: GraphQLRequest) -> GraphQLResponse {
    schema.execute(req.into_inner()).await.into()
}

async fn graphql_playground() -> impl IntoResponse {
    Html(playground_source(
        GraphQLPlaygroundConfig::new("/graphql").subscription_endpoint("/graphql/ws"),
    ))
}

async fn metrics_handler(State(handle): State<PrometheusHandle>) -> String {
    handle.render()
}

async fn health_live() -> &'static str {
    "live"
}

async fn health_ready() -> &'static str {
    "ready"
}

/// Build the axum router exposing GraphQL, subscriptions, health, and metrics.
pub fn build_app(schema: LlSchema, metrics: PrometheusHandle) -> Router {
    let gql = Router::new()
        .route("/graphql", get(graphql_playground).post(graphql_handler))
        .route_service("/graphql/ws", GraphQLSubscription::new(schema.clone()))
        .with_state(schema);

    let ops = Router::new()
        .route("/health/live", get(health_live))
        .route("/health/ready", get(health_ready))
        .route("/metrics", get(metrics_handler))
        .with_state(metrics);

    Router::new()
        .merge(gql)
        .merge(ops)
        .layer(TraceLayer::new_for_http())
        .layer(TimeoutLayer::with_status_code(
            axum::http::StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(30),
        ))
}

/// Bind and serve the app with graceful shutdown on Ctrl-C / SIGTERM.
///
/// # Errors
/// Propagates bind or serve failures.
pub async fn run_server(listen: &str, app: Router) -> anyhow::Result<()> {
    let listener = TcpListener::bind(listen)
        .await
        .with_context(|| format!("binding {listen}"))?;
    tracing::info!(%listen, "latencylab listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutdown signal received");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_projects_to_api() {
        let c = build_context(16);
        let _ctx = c.api_context();
        assert!(Arc::strong_count(&c.repo) >= 1);
    }
}
