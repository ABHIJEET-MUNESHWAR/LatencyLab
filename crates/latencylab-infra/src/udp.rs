use std::net::SocketAddr;

use async_trait::async_trait;
use latencylab_core::{FeedChannel, PortError};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::UdpSocket;
use tokio::task::JoinHandle;

/// Buffer size applied to both send and receive directions (256 KiB).
const SOCKET_BUFFER_BYTES: usize = 256 * 1024;

fn transport<E: std::fmt::Display>(e: E) -> PortError {
    PortError::Transport(e.to_string())
}

/// Build a UDP socket tuned for low-latency loopback measurement: enlarged
/// kernel buffers and address reuse, then handed to Tokio in non-blocking mode.
fn tuned_udp_socket() -> Result<UdpSocket, PortError> {
    let addr: SocketAddr = "127.0.0.1:0".parse().map_err(transport)?;
    let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP)).map_err(transport)?;
    sock.set_reuse_address(true).map_err(transport)?;
    let _ = sock.set_recv_buffer_size(SOCKET_BUFFER_BYTES);
    let _ = sock.set_send_buffer_size(SOCKET_BUFFER_BYTES);
    sock.bind(&addr.into()).map_err(transport)?;
    sock.set_nonblocking(true).map_err(transport)?;
    UdpSocket::from_std(sock.into()).map_err(transport)
}

/// A UDP echo channel over the loopback interface. On construction it spawns an
/// in-process echo server and connects a tuned client socket to it, so
/// [`FeedChannel::exchange`] exercises the real kernel UDP send/recv path.
#[derive(Debug)]
pub struct UdpFeed {
    client: UdpSocket,
    _echo: JoinHandle<()>,
}

impl UdpFeed {
    /// Start the echo server and connect a client socket.
    ///
    /// # Errors
    /// Returns [`PortError::Transport`] if a socket cannot be created, bound, or
    /// connected.
    pub async fn start() -> Result<Self, PortError> {
        let server = tuned_udp_socket()?;
        let server_addr = server.local_addr().map_err(transport)?;

        let echo = tokio::spawn(async move {
            let mut buf = vec![0u8; 64 * 1024];
            while let Ok((n, peer)) = server.recv_from(&mut buf).await {
                if server.send_to(&buf[..n], peer).await.is_err() {
                    break;
                }
            }
        });

        let client = tuned_udp_socket()?;
        client.connect(server_addr).await.map_err(transport)?;

        Ok(Self {
            client,
            _echo: echo,
        })
    }
}

#[async_trait]
impl FeedChannel for UdpFeed {
    async fn exchange(&self, wire_len: usize) -> Result<(), PortError> {
        let buf = vec![0u8; wire_len];
        self.client.send(&buf).await.map_err(transport)?;
        let mut rbuf = vec![0u8; wire_len];
        let n = self.client.recv(&mut rbuf).await.map_err(transport)?;
        if n != wire_len {
            return Err(PortError::Transport("short datagram".into()));
        }
        Ok(())
    }
}

impl Drop for UdpFeed {
    fn drop(&mut self) {
        self._echo.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn udp_round_trips() {
        let feed = UdpFeed::start().await.unwrap();
        for _ in 0..16 {
            feed.exchange(128).await.unwrap();
        }
    }
}
