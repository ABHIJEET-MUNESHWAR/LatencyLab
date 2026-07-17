use async_trait::async_trait;
use latencylab_core::{FeedChannel, PortError};

/// An in-process baseline channel that moves the payload through a bounded Tokio
/// channel and back. It performs no syscalls, so its measured latency is the
/// floor imposed by the runtime and allocator — the reference point every
/// networked transport is compared against.
#[derive(Debug, Default, Clone)]
pub struct LoopbackFeed;

impl LoopbackFeed {
    /// Construct the loopback channel.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[async_trait]
impl FeedChannel for LoopbackFeed {
    async fn exchange(&self, wire_len: usize) -> Result<(), PortError> {
        let (tx, mut rx) = tokio::sync::mpsc::channel::<Vec<u8>>(1);
        let buf = vec![0u8; wire_len];
        tx.send(buf)
            .await
            .map_err(|e| PortError::Transport(e.to_string()))?;
        let echoed = rx
            .recv()
            .await
            .ok_or_else(|| PortError::Transport("channel closed".into()))?;
        // Touch the payload so the round trip cannot be optimised away.
        if echoed.len() != wire_len {
            return Err(PortError::Transport("short read".into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn loopback_round_trips() {
        let feed = LoopbackFeed::new();
        assert!(feed.exchange(64).await.is_ok());
    }
}
