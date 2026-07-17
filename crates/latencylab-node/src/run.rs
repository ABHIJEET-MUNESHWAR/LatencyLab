use anyhow::Context as _;
use latencylab_core::TransportFactory as _;
use latencylab_types::{PayloadSize, RunConfig, Transport};

use crate::config::{BenchArgs, Cli, Command, ServeArgs};
use crate::startup::{build_app, build_context, run_server};
use crate::telemetry;

/// Dispatch a parsed CLI to its command handler.
///
/// # Errors
/// Propagates server or benchmark failures.
pub async fn run(cli: Cli) -> anyhow::Result<()> {
    telemetry::init_tracing();
    match cli.command {
        Command::Serve(args) => serve(args).await,
        Command::Bench(args) => bench(args).await,
    }
}

async fn serve(args: ServeArgs) -> anyhow::Result<()> {
    let metrics = telemetry::init_metrics()
        .map_err(|e| anyhow::anyhow!(e))
        .context("installing prometheus recorder")?;
    let components = build_context(args.bus_capacity);
    let schema = latencylab_api::build_schema(components.api_context());
    let app = build_app(schema, metrics);
    run_server(&args.listen, app).await
}

async fn bench(args: BenchArgs) -> anyhow::Result<()> {
    let transport = Transport::parse(&args.transport).context("parsing transport")?;
    let payload = PayloadSize::new(args.payload).context("invalid payload size")?;
    let config =
        RunConfig::new(transport, args.messages, payload, args.warmup).context("invalid config")?;

    let components = build_context(1024);
    let channel = components
        .factory
        .build(transport)
        .await
        .context("building transport")?;

    let summary = components
        .engine
        .run(config, channel)
        .await
        .context("running benchmark")?;

    let p = summary.percentiles;
    println!(
        "transport={} status={}",
        transport.as_str(),
        summary.status.as_str()
    );
    println!(
        "delivered={} dropped={} throughput={:.0} msg/s",
        summary.delivered, summary.dropped, summary.throughput_msg_per_sec
    );
    println!(
        "latency(us): min={:.2} p50={:.2} p90={:.2} p99={:.2} p999={:.2} max={:.2} mean={:.2}",
        p.min_nanos as f64 / 1_000.0,
        p.p50_nanos as f64 / 1_000.0,
        p.p90_nanos as f64 / 1_000.0,
        p.p99_nanos as f64 / 1_000.0,
        p.p999_nanos as f64 / 1_000.0,
        p.max_nanos as f64 / 1_000.0,
        p.mean_nanos / 1_000.0,
    );
    Ok(())
}
