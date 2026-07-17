use thiserror::Error;

/// Validation failures for latency-run parameters.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InvalidParams {
    /// A run must send at least one message.
    #[error("message count must be positive")]
    ZeroMessages,
    /// Payload size must be positive.
    #[error("payload size must be positive")]
    ZeroPayload,
    /// Payload exceeds the supported maximum.
    #[error("payload size {size} exceeds maximum {max}")]
    PayloadTooLarge { size: usize, max: usize },
    /// An unknown transport name was supplied.
    #[error("unknown transport: {0}")]
    BadTransport(String),
}

impl InvalidParams {
    /// Stable machine-readable code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::ZeroMessages => "zero_messages",
            Self::ZeroPayload => "zero_payload",
            Self::PayloadTooLarge { .. } => "payload_too_large",
            Self::BadTransport(_) => "bad_transport",
        }
    }
}
