//! End-to-end integration test: wire the real [`LatencyEngine`] to the concrete
//! loopback and UDP adapters and assert a full run produces a persisted summary
//! with a populated latency distribution.
use std::sync::Arc;

use latencylab_core::{EngineConfig, LatencyEngine, RunRepository, TransportFactory};
use latencylab_infra::{BroadcastEventSink, DefaultTransportFactory, MemoryRunRepository};
use latencylab_resilience::SystemClock;
use latencylab_types::{PayloadSize, RunConfig, RunId, RunStatus, Transport};

async fn run_transport(transport: Transport) {
    let repo = Arc::new(MemoryRunRepository::new());
    let bus = Arc::new(BroadcastEventSink::new(256));
    let engine = LatencyEngine::new(
        repo.clone(),
        bus.clone(),
        Arc::new(SystemClock),
        EngineConfig::default(),
    );

    let factory = DefaultTransportFactory::new();
    let channel = factory.build(transport).await.expect("build channel");

    let config = RunConfig::new(transport, 2_000, PayloadSize::new(64).unwrap(), 200).unwrap();
    let summary = engine.run(config, channel).await.expect("run");

    assert_eq!(summary.status, RunStatus::Completed);
    assert_eq!(summary.delivered, 2_000);
    assert_eq!(summary.dropped, 0);
    assert_eq!(summary.percentiles.count, 2_000);
    assert!(summary.percentiles.p50_nanos > 0);
    assert!(summary.percentiles.p99_nanos >= summary.percentiles.p50_nanos);
    assert!(summary.throughput_msg_per_sec > 0.0);

    // The summary is persisted and retrievable via the repository port.
    let fetched = repo.get(RunId::new(summary.id.value())).await.unwrap();
    assert_eq!(fetched.id, summary.id);
}

#[tokio::test]
async fn loopback_end_to_end() {
    run_transport(Transport::Loopback).await;
}

#[tokio::test]
async fn udp_end_to_end() {
    run_transport(Transport::Udp).await;
}

#[tokio::test]
async fn tcp_end_to_end() {
    run_transport(Transport::Tcp).await;
}
