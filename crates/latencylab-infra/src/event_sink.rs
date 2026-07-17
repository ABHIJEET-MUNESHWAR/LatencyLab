use futures::stream::{BoxStream, StreamExt};
use latencylab_core::{EventSink, RunEvent, RunEventStream};
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;

/// A fan-out event sink built on a Tokio broadcast channel. Implements both the
/// write-side [`EventSink`] and the read-side [`RunEventStream`], wiring the
/// engine's emitted events to any number of GraphQL subscribers.
#[derive(Debug, Clone)]
pub struct BroadcastEventSink {
    tx: broadcast::Sender<RunEvent>,
}

impl BroadcastEventSink {
    /// Create a sink with the given per-subscriber buffer capacity.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let (tx, _rx) = broadcast::channel(capacity.max(1));
        Self { tx }
    }

    /// Current number of live subscribers.
    #[must_use]
    pub fn subscriber_count(&self) -> usize {
        self.tx.receiver_count()
    }
}

impl Default for BroadcastEventSink {
    fn default() -> Self {
        Self::new(1024)
    }
}

impl EventSink for BroadcastEventSink {
    fn publish(&self, event: RunEvent) {
        // A send error only means there are no subscribers; that is fine.
        let _ = self.tx.send(event);
    }
}

impl RunEventStream for BroadcastEventSink {
    fn subscribe(&self) -> BoxStream<'static, RunEvent> {
        BroadcastStream::new(self.tx.subscribe())
            .filter_map(|res| async move { res.ok() })
            .boxed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use latencylab_types::{RunId, Transport};

    #[tokio::test]
    async fn publish_reaches_subscriber() {
        let sink = BroadcastEventSink::new(8);
        let mut stream = sink.subscribe();
        assert_eq!(sink.subscriber_count(), 1);

        sink.publish(RunEvent::Started {
            run_id: RunId::new(1),
            transport: Transport::Udp,
            total: 5,
        });

        let ev = stream.next().await.unwrap();
        assert_eq!(ev.tag(), "started");
    }
}
