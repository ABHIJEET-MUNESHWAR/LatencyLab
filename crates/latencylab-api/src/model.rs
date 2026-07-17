use async_graphql::{Enum, InputObject, SimpleObject};
use latencylab_core::RunEvent;
use latencylab_types::{Percentiles, RunStatus, RunSummary, Transport};

/// GraphQL mirror of [`Transport`].
#[derive(Enum, Copy, Clone, Eq, PartialEq, Debug)]
#[graphql(rename_items = "SCREAMING_SNAKE_CASE")]
pub enum GqlTransport {
    /// In-process baseline.
    Loopback,
    /// UDP over loopback.
    Udp,
    /// TCP over loopback.
    Tcp,
}

impl From<GqlTransport> for Transport {
    fn from(t: GqlTransport) -> Self {
        match t {
            GqlTransport::Loopback => Self::Loopback,
            GqlTransport::Udp => Self::Udp,
            GqlTransport::Tcp => Self::Tcp,
        }
    }
}

impl From<Transport> for GqlTransport {
    fn from(t: Transport) -> Self {
        match t {
            Transport::Loopback => Self::Loopback,
            Transport::Udp => Self::Udp,
            Transport::Tcp => Self::Tcp,
        }
    }
}

/// Latency percentiles projected for the API (nanoseconds).
#[derive(SimpleObject, Clone, Copy, Debug)]
pub struct GqlPercentiles {
    pub count: u64,
    pub min_nanos: i64,
    pub p50_nanos: i64,
    pub p90_nanos: i64,
    pub p99_nanos: i64,
    pub p999_nanos: i64,
    pub max_nanos: i64,
    pub mean_nanos: f64,
}

impl From<Percentiles> for GqlPercentiles {
    fn from(p: Percentiles) -> Self {
        Self {
            count: p.count,
            min_nanos: p.min_nanos,
            p50_nanos: p.p50_nanos,
            p90_nanos: p.p90_nanos,
            p99_nanos: p.p99_nanos,
            p999_nanos: p.p999_nanos,
            max_nanos: p.max_nanos,
            mean_nanos: p.mean_nanos,
        }
    }
}

/// A completed or failed run projected for the API.
#[derive(SimpleObject, Clone, Debug)]
pub struct GqlRunSummary {
    pub id: u64,
    pub transport: GqlTransport,
    pub status: String,
    pub message_count: u64,
    pub payload_bytes: u64,
    pub delivered: u64,
    pub dropped: u64,
    pub delivery_ratio: f64,
    pub throughput_msg_per_sec: f64,
    pub percentiles: GqlPercentiles,
    pub failure: Option<String>,
}

impl From<RunSummary> for GqlRunSummary {
    fn from(s: RunSummary) -> Self {
        let delivery_ratio = s.delivery_ratio();
        Self {
            id: s.id.value(),
            transport: s.config.transport.into(),
            status: match s.status {
                RunStatus::Running => "running",
                RunStatus::Completed => "completed",
                RunStatus::Failed => "failed",
            }
            .to_string(),
            message_count: s.config.message_count,
            payload_bytes: s.config.payload.value() as u64,
            delivered: s.delivered,
            dropped: s.dropped,
            delivery_ratio,
            throughput_msg_per_sec: s.throughput_msg_per_sec,
            percentiles: s.percentiles.into(),
            failure: s.failure.map(|f| f.0),
        }
    }
}

/// Input for launching a benchmark run.
#[derive(InputObject, Clone, Copy, Debug)]
pub struct BenchInput {
    /// Transport under test.
    pub transport: GqlTransport,
    /// Number of measured messages.
    pub message_count: u64,
    /// Wire payload size in bytes.
    pub payload_bytes: u64,
    /// Warm-up messages excluded from the histogram.
    #[graphql(default = 0)]
    pub warmup: u64,
}

/// A run lifecycle event projected for subscriptions.
#[derive(SimpleObject, Clone, Debug)]
pub struct GqlRunEvent {
    /// Event kind: started | progress | completed | failed.
    pub kind: String,
    /// The run this event belongs to.
    pub run_id: u64,
    /// Messages processed so far (progress) or total delivered.
    pub done: u64,
    /// Total messages targeted.
    pub total: u64,
    /// p99 latency (completed events).
    pub p99_nanos: i64,
    /// Sustained throughput (completed events).
    pub throughput_msg_per_sec: f64,
    /// Failure detail (failed events).
    pub detail: Option<String>,
}

impl From<RunEvent> for GqlRunEvent {
    fn from(e: RunEvent) -> Self {
        let kind = e.tag().to_string();
        let run_id = e.run_id().value();
        match e {
            RunEvent::Started { total, .. } => Self {
                kind,
                run_id,
                done: 0,
                total,
                p99_nanos: 0,
                throughput_msg_per_sec: 0.0,
                detail: None,
            },
            RunEvent::Progress { done, total, .. } => Self {
                kind,
                run_id,
                done,
                total,
                p99_nanos: 0,
                throughput_msg_per_sec: 0.0,
                detail: None,
            },
            RunEvent::Completed {
                p99_nanos,
                throughput_msg_per_sec,
                ..
            } => Self {
                kind,
                run_id,
                done: 0,
                total: 0,
                p99_nanos,
                throughput_msg_per_sec,
                detail: None,
            },
            RunEvent::Failed { reason, .. } => Self {
                kind,
                run_id,
                done: 0,
                total: 0,
                p99_nanos: 0,
                throughput_msg_per_sec: 0.0,
                detail: Some(reason),
            },
        }
    }
}
