use serde::{Deserialize, Serialize};

use crate::error::InvalidParams;
use crate::stats::Percentiles;
use crate::units::{PayloadSize, RunId, Transport};

/// Validated configuration for a latency run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunConfig {
    /// Transport under test.
    pub transport: Transport,
    /// Number of measured messages to send.
    pub message_count: u64,
    /// Wire payload size.
    pub payload: PayloadSize,
    /// Warm-up messages excluded from the histogram.
    pub warmup: u64,
}

impl RunConfig {
    /// Construct a validated run configuration.
    ///
    /// # Errors
    /// - [`InvalidParams::ZeroMessages`] when `message_count == 0`.
    pub fn new(
        transport: Transport,
        message_count: u64,
        payload: PayloadSize,
        warmup: u64,
    ) -> Result<Self, InvalidParams> {
        if message_count == 0 {
            return Err(InvalidParams::ZeroMessages);
        }
        Ok(Self {
            transport,
            message_count,
            payload,
            warmup,
        })
    }

    /// Total messages emitted including warm-up.
    #[must_use]
    pub const fn total_messages(&self) -> u64 {
        self.message_count.saturating_add(self.warmup)
    }
}

/// Lifecycle state of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    /// Currently replaying messages.
    Running,
    /// Finished successfully.
    Completed,
    /// Aborted by a transport or resilience failure.
    Failed,
}

impl RunStatus {
    /// Stable wire name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Failed => "failed",
        }
    }
}

/// A human/machine readable failure explanation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FailureReason(pub String);

impl FailureReason {
    /// Wrap a message.
    #[must_use]
    pub fn new(msg: impl Into<String>) -> Self {
        Self(msg.into())
    }
}

/// The immutable summary of a finished (or failed) run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunSummary {
    /// Run identifier.
    pub id: RunId,
    /// The configuration that produced this run.
    pub config: RunConfig,
    /// Terminal status.
    pub status: RunStatus,
    /// Number of measured samples that arrived.
    pub delivered: u64,
    /// Messages that never arrived (detected via sequence gaps).
    pub dropped: u64,
    /// Latency distribution.
    pub percentiles: Percentiles,
    /// Sustained throughput in messages per second.
    pub throughput_msg_per_sec: f64,
    /// Failure detail when `status == Failed`.
    pub failure: Option<FailureReason>,
}

impl RunSummary {
    /// Delivery ratio in `[0, 1]`.
    #[must_use]
    pub fn delivery_ratio(&self) -> f64 {
        let sent = self.delivered + self.dropped;
        if sent == 0 {
            return 0.0;
        }
        self.delivered as f64 / sent as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> RunConfig {
        RunConfig::new(Transport::Loopback, 100, PayloadSize::new(64).unwrap(), 10).unwrap()
    }

    #[test]
    fn rejects_zero_messages() {
        let err = RunConfig::new(Transport::Udp, 0, PayloadSize::new(64).unwrap(), 0);
        assert_eq!(err, Err(InvalidParams::ZeroMessages));
    }

    #[test]
    fn totals_include_warmup() {
        assert_eq!(cfg().total_messages(), 110);
    }

    #[test]
    fn delivery_ratio_handles_drops() {
        let summary = RunSummary {
            id: RunId::new(1),
            config: cfg(),
            status: RunStatus::Completed,
            delivered: 90,
            dropped: 10,
            percentiles: Percentiles::empty(),
            throughput_msg_per_sec: 0.0,
            failure: None,
        };
        assert!((summary.delivery_ratio() - 0.9).abs() < f64::EPSILON);
    }
}
