//! Core latency-lab domain: an HDR-histogram accumulator, hexagonal ports, run
//! lifecycle events, and the orchestration [`LatencyEngine`]. Pure logic plus
//! trait boundaries — no concrete transport, storage, or web dependencies.
#![forbid(unsafe_code)]

mod config;
mod engine;
mod error;
mod events;
mod histogram;
mod ports;

pub use config::EngineConfig;
pub use engine::LatencyEngine;
pub use error::{CoreError, PortError};
pub use events::RunEvent;
pub use histogram::LatencyHistogram;
pub use ports::{EventSink, FeedChannel, RunEventStream, RunRepository, TransportFactory};
