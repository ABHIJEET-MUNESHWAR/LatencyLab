use latencylab_types::{RunId, Transport};

/// Lifecycle events emitted while a run executes. Consumed by the API layer to
/// drive GraphQL subscriptions (CQRS read side) and by observability sinks.
#[derive(Debug, Clone, PartialEq)]
pub enum RunEvent {
    /// A run has been accepted and is about to replay messages.
    Started {
        run_id: RunId,
        transport: Transport,
        total: u64,
    },
    /// Periodic progress heartbeat.
    Progress {
        run_id: RunId,
        done: u64,
        total: u64,
    },
    /// The run finished successfully.
    Completed {
        run_id: RunId,
        p99_nanos: i64,
        throughput_msg_per_sec: f64,
    },
    /// The run aborted after exhausting resilience.
    Failed { run_id: RunId, reason: String },
}

impl RunEvent {
    /// A stable tag for metrics and log filtering.
    #[must_use]
    pub const fn tag(&self) -> &'static str {
        match self {
            Self::Started { .. } => "started",
            Self::Progress { .. } => "progress",
            Self::Completed { .. } => "completed",
            Self::Failed { .. } => "failed",
        }
    }

    /// The run this event belongs to.
    #[must_use]
    pub const fn run_id(&self) -> RunId {
        match self {
            Self::Started { run_id, .. }
            | Self::Progress { run_id, .. }
            | Self::Completed { run_id, .. }
            | Self::Failed { run_id, .. } => *run_id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_and_ids() {
        let e = RunEvent::Started {
            run_id: RunId::new(7),
            transport: Transport::Udp,
            total: 10,
        };
        assert_eq!(e.tag(), "started");
        assert_eq!(e.run_id().value(), 7);
    }
}
