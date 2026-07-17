//! Criterion benchmarks for the latency-lab hot paths: HDR histogram recording
//! and the in-process loopback exchange.
use std::sync::Arc;

use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use latencylab_core::FeedChannel;
use latencylab_core::LatencyHistogram;
use latencylab_infra::LoopbackFeed;

fn bench_histogram_record(c: &mut Criterion) {
    c.bench_function("histogram_record_10k", |b| {
        b.iter_batched(
            LatencyHistogram::new,
            |mut hist| {
                for i in 0..10_000i64 {
                    hist.record(1_000 + (i % 500));
                }
                hist.percentiles()
            },
            BatchSize::SmallInput,
        );
    });
}

fn bench_loopback_exchange(c: &mut Criterion) {
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let feed = Arc::new(LoopbackFeed::new());
    c.bench_function("loopback_exchange_64b", |b| {
        b.to_async(&rt).iter(|| {
            let feed = feed.clone();
            async move {
                feed.exchange(64).await.expect("exchange");
            }
        });
    });
}

criterion_group!(benches, bench_histogram_record, bench_loopback_exchange);
criterion_main!(benches);
