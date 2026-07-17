//! Concrete adapters for the latency-lab ports: an in-process loopback channel,
//! tuned UDP and TCP echo channels (real sockets, loopback interface), an
//! in-memory run repository, and a broadcast-backed event sink/stream.
#![forbid(unsafe_code)]

mod event_sink;
mod factory;
mod loopback;
mod repository;
mod tcp;
mod udp;

pub use event_sink::BroadcastEventSink;
pub use factory::DefaultTransportFactory;
pub use loopback::LoopbackFeed;
pub use repository::MemoryRunRepository;
pub use tcp::TcpFeed;
pub use udp::UdpFeed;
