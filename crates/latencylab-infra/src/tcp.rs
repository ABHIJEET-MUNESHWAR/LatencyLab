use async_trait::async_trait;
use latencylab_core::{FeedChannel, PortError};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

fn transport<E: std::fmt::Display>(e: E) -> PortError {
    PortError::Transport(e.to_string())
}

/// A TCP echo channel over the loopback interface. It spawns an in-process echo
/// server and connects a `TCP_NODELAY` client stream, so [`FeedChannel::exchange`]
/// measures the real kernel TCP path (Nagle disabled to expose per-message
/// latency rather than coalescing).
#[derive(Debug)]
pub struct TcpFeed {
    stream: Mutex<TcpStream>,
    _echo: JoinHandle<()>,
}

impl TcpFeed {
    /// Start the echo server and connect a client stream.
    ///
    /// # Errors
    /// Returns [`PortError::Transport`] on bind, accept, or connect failure.
    pub async fn start() -> Result<Self, PortError> {
        let listener = TcpListener::bind("127.0.0.1:0").await.map_err(transport)?;
        let addr = listener.local_addr().map_err(transport)?;

        let echo = tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let _ = sock.set_nodelay(true);
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 64 * 1024];
                    loop {
                        match sock.read(&mut buf).await {
                            Ok(0) => break,
                            Ok(n) => {
                                if sock.write_all(&buf[..n]).await.is_err() {
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    }
                });
            }
        });

        let stream = TcpStream::connect(addr).await.map_err(transport)?;
        stream.set_nodelay(true).map_err(transport)?;

        Ok(Self {
            stream: Mutex::new(stream),
            _echo: echo,
        })
    }
}

#[async_trait]
impl FeedChannel for TcpFeed {
    async fn exchange(&self, wire_len: usize) -> Result<(), PortError> {
        let out = vec![0u8; wire_len];
        let mut in_buf = vec![0u8; wire_len];
        let mut stream = self.stream.lock().await;
        stream.write_all(&out).await.map_err(transport)?;
        stream.read_exact(&mut in_buf).await.map_err(transport)?;
        Ok(())
    }
}

impl Drop for TcpFeed {
    fn drop(&mut self) {
        self._echo.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn tcp_round_trips() {
        let feed = TcpFeed::start().await.unwrap();
        for _ in 0..16 {
            feed.exchange(128).await.unwrap();
        }
    }
}
