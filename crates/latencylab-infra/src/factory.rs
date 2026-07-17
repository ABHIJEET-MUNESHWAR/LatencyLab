use std::sync::Arc;

use async_trait::async_trait;
use latencylab_core::{FeedChannel, PortError, TransportFactory};
use latencylab_types::Transport;

use crate::loopback::LoopbackFeed;
use crate::tcp::TcpFeed;
use crate::udp::UdpFeed;

/// The default transport factory, wiring each [`Transport`] variant to its
/// concrete adapter. Networked transports start an in-process echo peer on
/// construction.
#[derive(Debug, Default, Clone)]
pub struct DefaultTransportFactory;

impl DefaultTransportFactory {
    /// Construct the factory.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[async_trait]
impl TransportFactory for DefaultTransportFactory {
    async fn build(&self, transport: Transport) -> Result<Arc<dyn FeedChannel>, PortError> {
        match transport {
            Transport::Loopback => Ok(Arc::new(LoopbackFeed::new())),
            Transport::Udp => Ok(Arc::new(UdpFeed::start().await?)),
            Transport::Tcp => Ok(Arc::new(TcpFeed::start().await?)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn builds_each_transport() {
        let factory = DefaultTransportFactory::new();
        for t in [Transport::Loopback, Transport::Udp, Transport::Tcp] {
            let ch = factory.build(t).await.unwrap();
            ch.exchange(64).await.unwrap();
        }
    }
}
