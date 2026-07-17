use clap::{Args, Parser, Subcommand};

/// LatencyLab: a low-latency market-data networking and latency-path lab.
#[derive(Debug, Parser)]
#[command(name = "latencylab", version, about)]
pub struct Cli {
    /// Subcommand to run.
    #[command(subcommand)]
    pub command: Command,
}

/// Top-level commands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Run the GraphQL + metrics HTTP server.
    Serve(ServeArgs),
    /// Run a one-shot latency benchmark and print the distribution.
    Bench(BenchArgs),
}

/// Arguments for the `serve` command.
#[derive(Debug, Args)]
pub struct ServeArgs {
    /// Address to bind the HTTP server to.
    #[arg(long, env = "LATENCYLAB_LISTEN", default_value = "0.0.0.0:8080")]
    pub listen: String,
    /// Event-bus channel capacity.
    #[arg(long, env = "LATENCYLAB_BUS_CAPACITY", default_value_t = 4096)]
    pub bus_capacity: usize,
}

/// Arguments for the `bench` command.
#[derive(Debug, Args)]
pub struct BenchArgs {
    /// Transport to measure: loopback | udp | tcp.
    #[arg(long, default_value = "loopback")]
    pub transport: String,
    /// Number of measured messages.
    #[arg(long, default_value_t = 10_000)]
    pub messages: u64,
    /// Wire payload size in bytes.
    #[arg(long, default_value_t = 64)]
    pub payload: usize,
    /// Warm-up messages excluded from the histogram.
    #[arg(long, default_value_t = 1_000)]
    pub warmup: u64,
}
