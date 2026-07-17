use std::time::Duration;

use latencylab_resilience::RetryPolicy;

/// Tunable knobs for the [`crate::LatencyEngine`].
#[derive(Debug, Clone, Copy)]
pub struct EngineConfig {
    /// Per-message exchange deadline.
    pub exchange_timeout: Duration,
    /// Retry policy for transient transport failures.
    pub retry: RetryPolicy,
    /// Emit a [`crate::RunEvent::Progress`] every N delivered messages.
    pub progress_every: u64,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            exchange_timeout: Duration::from_millis(500),
            retry: RetryPolicy {
                max_attempts: 3,
                base_delay: Duration::from_micros(50),
                max_delay: Duration::from_millis(5),
            },
            progress_every: 1_000,
        }
    }
}
