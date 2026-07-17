//! Pure domain types for the latency lab: identifiers, feed messages, latency
//! samples, and percentile summaries. No I/O, no framework dependencies.
#![forbid(unsafe_code)]

mod error;
mod message;
mod run;
mod stats;
mod units;

pub use error::InvalidParams;
pub use message::{FeedMessage, LatencySample};
pub use run::{FailureReason, RunConfig, RunStatus, RunSummary};
pub use stats::Percentiles;
pub use units::{MessageSeq, PayloadSize, RunId, Transport};
