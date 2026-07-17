use std::sync::Arc;

use latencylab_core::{LatencyEngine, RunEventStream, RunRepository, TransportFactory};
use latencylab_resilience::SystemClock;

/// Shared context injected into every GraphQL resolver.
#[derive(Clone)]
pub struct ApiContext {
    /// Command side: executes latency runs.
    pub engine: Arc<LatencyEngine<SystemClock>>,
    /// Builds the transport channel for each run.
    pub factory: Arc<dyn TransportFactory>,
    /// Read side: stored run summaries.
    pub repo: Arc<dyn RunRepository>,
    /// Read side: live run-event stream for subscriptions.
    pub events: Arc<dyn RunEventStream>,
}
