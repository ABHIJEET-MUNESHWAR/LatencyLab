//! LatencyLab binary entry point: parse CLI, dispatch to serve or bench.
#![forbid(unsafe_code)]

mod config;
mod run;
mod startup;
mod telemetry;

use clap::Parser;

use crate::config::Cli;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    let cli = Cli::parse();
    run::run(cli).await
}
