use std::sync::Arc;

use async_trait::async_trait;
use futures::stream::BoxStream;
use latencylab_types::{RunId, RunSummary, Transport};

use crate::error::PortError;
use crate::events::RunEvent;

/// Outbound port representing the transport under test.
///
/// A single call performs one send + receive round for a message of the given
/// wire length. The engine owns timing, so the channel only needs to move the
/// bytes and return once the reply has been observed.
#[async_trait]
pub trait FeedChannel: Send + Sync {
    /// Exchange one message of `wire_len` bytes across the transport.
    ///
    /// # Errors
    /// Returns [`PortError::Transport`] on a send/receive failure. Retryable
    /// failures are surfaced so the engine can apply its retry policy.
    async fn exchange(&self, wire_len: usize) -> Result<(), PortError>;
}

/// Outbound port for persisting finished run summaries (CQRS write side).
#[async_trait]
pub trait RunRepository: Send + Sync {
    /// Persist (or overwrite) a run summary.
    ///
    /// # Errors
    /// Returns [`PortError::Storage`] if the backend rejects the write.
    async fn save(&self, summary: RunSummary) -> Result<(), PortError>;

    /// Fetch a run summary by id.
    ///
    /// # Errors
    /// Returns [`PortError::NotFound`] when the id is unknown.
    async fn get(&self, id: RunId) -> Result<RunSummary, PortError>;

    /// List all stored summaries, newest first.
    ///
    /// # Errors
    /// Returns [`PortError::Storage`] on backend failure.
    async fn list(&self) -> Result<Vec<RunSummary>, PortError>;
}

/// Outbound port for publishing lifecycle events.
#[async_trait]
pub trait EventSink: Send + Sync {
    /// Publish an event to any subscribers.
    fn publish(&self, event: RunEvent);
}

/// Read-side port yielding a live stream of run events for subscriptions.
pub trait RunEventStream: Send + Sync {
    /// Subscribe to future run events.
    fn subscribe(&self) -> BoxStream<'static, RunEvent>;
}

/// Outbound port that constructs a ready-to-use [`FeedChannel`] for a transport.
///
/// Building a networked channel is asynchronous (it binds sockets and starts an
/// echo peer), so channel creation is a port rather than a synchronous factory.
#[async_trait]
pub trait TransportFactory: Send + Sync {
    /// Build a channel for the requested transport.
    ///
    /// # Errors
    /// Returns [`PortError::Transport`] if the underlying sockets cannot be set
    /// up.
    async fn build(&self, transport: Transport) -> Result<Arc<dyn FeedChannel>, PortError>;
}

#[cfg(test)]
mockall::mock! {
    pub FeedChannel {}
    #[async_trait]
    impl FeedChannel for FeedChannel {
        async fn exchange(&self, wire_len: usize) -> Result<(), PortError>;
    }
}

#[cfg(test)]
mockall::mock! {
    pub RunRepository {}
    #[async_trait]
    impl RunRepository for RunRepository {
        async fn save(&self, summary: RunSummary) -> Result<(), PortError>;
        async fn get(&self, id: RunId) -> Result<RunSummary, PortError>;
        async fn list(&self) -> Result<Vec<RunSummary>, PortError>;
    }
}

#[cfg(test)]
mockall::mock! {
    pub EventSink {}
    impl EventSink for EventSink {
        fn publish(&self, event: RunEvent);
    }
}
