use serde::{Deserialize, Serialize};

use crate::units::MessageSeq;

/// A single message as produced by the sender side of the feed path.
///
/// The `send_ts_nanos` is captured immediately before the message is handed to
/// the transport; the receiver subtracts it from its own arrival timestamp to
/// obtain a one-way latency sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedMessage {
    /// Monotonic sequence number, used to detect drops and reordering.
    pub seq: MessageSeq,
    /// Sender timestamp in nanoseconds (monotonic clock domain).
    pub send_ts_nanos: i64,
    /// Number of payload bytes on the wire.
    pub payload_len: usize,
}

impl FeedMessage {
    /// Construct a feed message.
    #[must_use]
    pub const fn new(seq: MessageSeq, send_ts_nanos: i64, payload_len: usize) -> Self {
        Self {
            seq,
            send_ts_nanos,
            payload_len,
        }
    }
}

/// A one-way latency measurement for a delivered message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LatencySample {
    /// The sequence number of the measured message.
    pub seq: MessageSeq,
    /// One-way latency in nanoseconds (never negative).
    pub latency_nanos: i64,
}

impl LatencySample {
    /// Build a sample from a send/recv timestamp pair, clamping to zero so a
    /// backward clock step can never produce a negative latency.
    #[must_use]
    pub fn measure(seq: MessageSeq, send_ts_nanos: i64, recv_ts_nanos: i64) -> Self {
        let delta = recv_ts_nanos.saturating_sub(send_ts_nanos).max(0);
        Self {
            seq,
            latency_nanos: delta,
        }
    }

    /// Construct directly from a known latency.
    #[must_use]
    pub const fn new(seq: MessageSeq, latency_nanos: i64) -> Self {
        Self { seq, latency_nanos }
    }

    /// Latency expressed in microseconds.
    #[must_use]
    pub fn latency_micros(self) -> f64 {
        self.latency_nanos as f64 / 1_000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measure_clamps_backward_clock() {
        let s = LatencySample::measure(MessageSeq::new(1), 100, 40);
        assert_eq!(s.latency_nanos, 0);
    }

    #[test]
    fn measure_computes_delta() {
        let s = LatencySample::measure(MessageSeq::new(2), 1_000, 3_500);
        assert_eq!(s.latency_nanos, 2_500);
        assert!((s.latency_micros() - 2.5).abs() < f64::EPSILON);
    }
}
