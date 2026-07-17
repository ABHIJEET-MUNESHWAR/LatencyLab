use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use latencylab_resilience::{retry_if, with_timeout, Clock, SystemClock};
use latencylab_types::{FailureReason, Percentiles, RunConfig, RunId, RunStatus, RunSummary};

use crate::config::EngineConfig;
use crate::error::{CoreError, PortError};
use crate::events::RunEvent;
use crate::histogram::LatencyHistogram;
use crate::ports::{EventSink, FeedChannel, RunRepository};

/// Orchestrates a latency run: it replays messages across a [`FeedChannel`],
/// times each exchange with a [`Clock`], records the distribution in an
/// [`LatencyHistogram`], and persists a [`RunSummary`] (CQRS write side) while
/// emitting [`RunEvent`]s (read side).
///
/// Every exchange is guarded by a timeout and a retry policy so a flaky
/// transport degrades into recorded drops rather than a hung run. The engine is
/// generic over the clock so tests drive it deterministically.
pub struct LatencyEngine<C = SystemClock>
where
    C: Clock,
{
    repo: Arc<dyn RunRepository>,
    events: Arc<dyn EventSink>,
    clock: Arc<C>,
    config: EngineConfig,
    next_id: AtomicU64,
}

impl<C> LatencyEngine<C>
where
    C: Clock,
{
    /// Assemble an engine from its ports.
    #[must_use]
    pub fn new(
        repo: Arc<dyn RunRepository>,
        events: Arc<dyn EventSink>,
        clock: Arc<C>,
        config: EngineConfig,
    ) -> Self {
        Self {
            repo,
            events,
            clock,
            config,
            next_id: AtomicU64::new(1),
        }
    }

    /// Execute a run to completion over the supplied transport channel.
    ///
    /// A transport that fails every retry yields a [`RunStatus::Failed`] summary
    /// rather than an error, so callers always receive a persisted record.
    ///
    /// # Errors
    /// Returns [`CoreError`] only when persistence of the final summary fails.
    pub async fn run(
        &self,
        config: RunConfig,
        channel: Arc<dyn FeedChannel>,
    ) -> Result<RunSummary, CoreError> {
        let id = RunId::new(self.next_id.fetch_add(1, Ordering::Relaxed));
        let total = config.total_messages();
        let wire_len = config.payload.wire_len();

        self.events.publish(RunEvent::Started {
            run_id: id,
            transport: config.transport,
            total,
        });
        metrics::counter!("latencylab_runs_started_total").increment(1);

        let mut hist = LatencyHistogram::new();
        let mut delivered: u64 = 0;
        let start_ns = self.clock.now_nanos();

        for i in 0..total {
            let t0 = self.clock.now_nanos();
            let outcome = with_timeout(self.config.exchange_timeout, async {
                retry_if(
                    &self.config.retry,
                    || channel.exchange(wire_len),
                    PortError::is_retryable,
                )
                .await
            })
            .await;

            match outcome {
                Ok(Ok(())) => {
                    let elapsed = self.clock.now_nanos().saturating_sub(t0);
                    if i >= config.warmup {
                        hist.record(elapsed);
                        delivered += 1;
                        metrics::counter!("latencylab_messages_total").increment(1);
                        if self.config.progress_every > 0
                            && delivered.is_multiple_of(self.config.progress_every)
                        {
                            self.events.publish(RunEvent::Progress {
                                run_id: id,
                                done: delivered,
                                total: config.message_count,
                            });
                        }
                    }
                }
                Ok(Err(port_err)) => {
                    return self
                        .finish_failed(id, config, delivered, port_err.to_string())
                        .await;
                }
                Err(_timeout) => {
                    return self
                        .finish_failed(id, config, delivered, "exchange timed out".to_string())
                        .await;
                }
            }
        }

        let end_ns = self.clock.now_nanos();
        let percentiles = hist.percentiles();
        let dropped = config.message_count.saturating_sub(delivered);
        let throughput = throughput_per_sec(delivered, start_ns, end_ns);

        let summary = RunSummary {
            id,
            config,
            status: RunStatus::Completed,
            delivered,
            dropped,
            percentiles,
            throughput_msg_per_sec: throughput,
            failure: None,
        };
        self.repo.save(summary.clone()).await?;
        self.events.publish(RunEvent::Completed {
            run_id: id,
            p99_nanos: percentiles.p99_nanos,
            throughput_msg_per_sec: throughput,
        });
        metrics::counter!("latencylab_runs_total", "status" => "completed").increment(1);
        Ok(summary)
    }

    async fn finish_failed(
        &self,
        id: RunId,
        config: RunConfig,
        delivered: u64,
        reason: String,
    ) -> Result<RunSummary, CoreError> {
        let dropped = config.message_count.saturating_sub(delivered);
        let summary = RunSummary {
            id,
            config,
            status: RunStatus::Failed,
            delivered,
            dropped,
            percentiles: Percentiles::empty(),
            throughput_msg_per_sec: 0.0,
            failure: Some(FailureReason::new(reason.clone())),
        };
        self.repo.save(summary.clone()).await?;
        self.events.publish(RunEvent::Failed { run_id: id, reason });
        metrics::counter!("latencylab_runs_total", "status" => "failed").increment(1);
        Ok(summary)
    }
}

/// Messages per second given a delivered count and a nanosecond span.
fn throughput_per_sec(delivered: u64, start_ns: i64, end_ns: i64) -> f64 {
    let span_ns = end_ns.saturating_sub(start_ns).max(0) as f64;
    if span_ns <= 0.0 {
        return 0.0;
    }
    delivered as f64 * 1_000_000_000.0 / span_ns
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    use latencylab_resilience::ManualClock;
    use latencylab_types::{PayloadSize, Transport};

    use crate::ports::{MockEventSink, MockFeedChannel, MockRunRepository};

    fn config(msgs: u64, warmup: u64) -> RunConfig {
        RunConfig::new(
            Transport::Loopback,
            msgs,
            PayloadSize::new(64).unwrap(),
            warmup,
        )
        .unwrap()
    }

    fn engine(
        repo: MockRunRepository,
        events: MockEventSink,
        clock: Arc<ManualClock>,
    ) -> LatencyEngine<ManualClock> {
        LatencyEngine::new(
            Arc::new(repo),
            Arc::new(events),
            clock,
            EngineConfig {
                progress_every: 0,
                ..EngineConfig::default()
            },
        )
    }

    #[tokio::test]
    async fn completed_run_records_latencies() {
        let clock = Arc::new(ManualClock::new(0));
        let clk = clock.clone();

        let mut channel = MockFeedChannel::new();
        channel.expect_exchange().returning(move |_| {
            clk.advance(Duration::from_micros(3));
            Ok(())
        });

        let mut repo = MockRunRepository::new();
        repo.expect_save().times(1).returning(|_| Ok(()));

        let mut events = MockEventSink::new();
        events.expect_publish().returning(|_| ());

        let eng = engine(repo, events, clock);
        let summary = eng.run(config(10, 2), Arc::new(channel)).await.unwrap();

        assert_eq!(summary.status, RunStatus::Completed);
        assert_eq!(summary.delivered, 10); // 10 measured (2 warm-up excluded)
        assert_eq!(summary.dropped, 0);
        assert_eq!(summary.percentiles.count, 10);
        // HDR histogram is approximate at 3 significant figures.
        assert!((2_950..=3_050).contains(&summary.percentiles.p50_nanos));
        assert!(summary.throughput_msg_per_sec > 0.0);
    }

    #[tokio::test]
    async fn transport_failure_yields_failed_summary() {
        let clock = Arc::new(ManualClock::new(0));

        let mut channel = MockFeedChannel::new();
        channel
            .expect_exchange()
            .returning(|_| Err(PortError::Storage("fatal".into())));

        let mut repo = MockRunRepository::new();
        repo.expect_save().times(1).returning(|_| Ok(()));

        let mut events = MockEventSink::new();
        events.expect_publish().returning(|_| ());

        let eng = engine(repo, events, clock);
        let summary = eng.run(config(5, 0), Arc::new(channel)).await.unwrap();

        assert_eq!(summary.status, RunStatus::Failed);
        assert!(summary.failure.is_some());
        assert!(summary.percentiles.is_empty());
    }

    #[test]
    fn throughput_math() {
        assert_eq!(throughput_per_sec(0, 0, 0), 0.0);
        // 1000 messages over 1 second == 1000 msg/s.
        assert!((throughput_per_sec(1_000, 0, 1_000_000_000) - 1_000.0).abs() < 1e-6);
    }
}
