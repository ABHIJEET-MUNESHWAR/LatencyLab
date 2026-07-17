use thiserror::Error;

/// Errors raised by outbound ports (transport, storage, event sink).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PortError {
    /// The transport failed to send or receive (retryable).
    #[error("transport failure: {0}")]
    Transport(String),
    /// A storage backend rejected the operation.
    #[error("storage failure: {0}")]
    Storage(String),
    /// The requested run does not exist.
    #[error("run not found: {0}")]
    NotFound(u64),
}

impl PortError {
    /// Whether a retry could plausibly succeed.
    #[must_use]
    pub const fn is_retryable(&self) -> bool {
        matches!(self, Self::Transport(_))
    }
}

/// Errors surfaced by the engine to callers.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    /// A downstream port failed unrecoverably.
    #[error(transparent)]
    Port(#[from] PortError),
    /// The run exchange exceeded its per-message deadline.
    #[error("exchange timed out")]
    Timeout,
}
