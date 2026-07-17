use serde::{Deserialize, Serialize};

use crate::error::InvalidParams;

/// Monotonic per-message sequence number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MessageSeq(u64);

impl MessageSeq {
    /// Construct a sequence number.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// The raw value.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// A validated wire payload size in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PayloadSize(usize);

impl PayloadSize {
    /// Largest supported payload (1 MiB).
    pub const MAX: usize = 1 << 20;
    /// Minimum wire size that still carries a sequence + timestamp header.
    pub const HEADER: usize = 16;

    /// Construct a payload size, rejecting zero or oversized values.
    ///
    /// # Errors
    /// - [`InvalidParams::ZeroPayload`] when `bytes == 0`.
    /// - [`InvalidParams::PayloadTooLarge`] when `bytes > MAX`.
    pub const fn new(bytes: usize) -> Result<Self, InvalidParams> {
        if bytes == 0 {
            return Err(InvalidParams::ZeroPayload);
        }
        if bytes > Self::MAX {
            return Err(InvalidParams::PayloadTooLarge {
                size: bytes,
                max: Self::MAX,
            });
        }
        Ok(Self(bytes))
    }

    /// The raw byte count.
    #[must_use]
    pub const fn value(self) -> usize {
        self.0
    }

    /// The size actually put on the wire (at least the header).
    #[must_use]
    pub const fn wire_len(self) -> usize {
        if self.0 < Self::HEADER {
            Self::HEADER
        } else {
            self.0
        }
    }
}

/// Identifier for a latency run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunId(u64);

impl RunId {
    /// Construct a run id.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// The raw value.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// The transport whose latency path is being measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transport {
    /// In-process channel (baseline, no syscalls).
    Loopback,
    /// UDP datagrams over the loopback interface.
    Udp,
    /// TCP stream over the loopback interface.
    Tcp,
}

impl Transport {
    /// Stable wire name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Loopback => "loopback",
            Self::Udp => "udp",
            Self::Tcp => "tcp",
        }
    }

    /// Parse from a case-insensitive name.
    ///
    /// # Errors
    /// Returns [`InvalidParams::BadTransport`] for unknown names.
    pub fn parse(raw: &str) -> Result<Self, InvalidParams> {
        match raw.to_ascii_lowercase().as_str() {
            "loopback" | "inproc" => Ok(Self::Loopback),
            "udp" => Ok(Self::Udp),
            "tcp" => Ok(Self::Tcp),
            other => Err(InvalidParams::BadTransport(other.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_bounds() {
        assert_eq!(PayloadSize::new(0), Err(InvalidParams::ZeroPayload));
        assert!(matches!(
            PayloadSize::new(PayloadSize::MAX + 1),
            Err(InvalidParams::PayloadTooLarge { .. })
        ));
        assert_eq!(PayloadSize::new(8).unwrap().wire_len(), PayloadSize::HEADER);
        assert_eq!(PayloadSize::new(64).unwrap().wire_len(), 64);
    }

    #[test]
    fn transport_round_trips() {
        for t in [Transport::Loopback, Transport::Udp, Transport::Tcp] {
            assert_eq!(Transport::parse(t.as_str()).unwrap(), t);
        }
        assert!(Transport::parse("carrier-pigeon").is_err());
    }
}
