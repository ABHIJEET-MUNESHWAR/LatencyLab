# LatencyLab

[![CI](https://img.shields.io/badge/CI-fmt%20%7C%20clippy%20%7C%20test%20%7C%20audit-brightgreen)](.github/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/rust-1.95-orange)](rust-toolchain.toml)
[![Edition](https://img.shields.io/badge/edition-2021-blue)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/license-MIT-yellow)](LICENSE)
[![Tests](https://img.shields.io/badge/tests-38%20passing-brightgreen)](#test-results)
[![unsafe](https://img.shields.io/badge/unsafe-forbidden-success)](Cargo.toml)

> A low-latency **market-data networking and latency-path lab** in Rust.
> LatencyLab replays messages across pluggable transports (in-process, UDP, TCP),
> times every round trip against an HDR histogram, and exposes the resulting
> tail-latency distribution through a GraphQL control plane with first-class
> observability.

---

## Table of Contents

- [Why LatencyLab](#why-latencylab)
- [Architecture](#architecture)
- [Measurement Pipeline](#measurement-pipeline)
- [Crate Layout](#crate-layout)
- [Domain Model](#domain-model)
- [Transports](#transports)
- [Resilience](#resilience)
- [GraphQL API](#graphql-api)
- [Getting Started](#getting-started)
- [Configuration](#configuration)
- [Observability](#observability)
- [Complexity](#complexity)
- [Test Results](#test-results)
- [Benchmarks](#benchmarks)
- [Docker & Compose](#docker--compose)
- [Design Guideline Coverage](#design-guideline-coverage)
- [License](#license)

---

## Why LatencyLab

Trading systems live and die by tail latency. Before you can tune a market-data
path you have to *measure* it honestly — with a distribution, not an average.
LatencyLab is a focused harness for exactly that:

- **HDR histograms, not means.** Every sample is recorded into a
  high-dynamic-range histogram (1 ns .. 3600 s, 3 significant figures), so p50,
  p99, and p99.9 are first-class outputs with bounded memory and O(1) recording.
- **Real kernel paths.** The UDP and TCP transports open real loopback sockets,
  tuned via `socket2` (enlarged buffers, `TCP_NODELAY`), against an in-process
  echo peer — the numbers reflect actual syscall + scheduler behaviour, not a
  mock.
- **Fixed-point, no floats on the hot path.** Latencies are integer nanoseconds;
  the histogram clamps rather than panics.
- **Deterministic core.** The loopback transport and engine are reproducible and
  test-driven; no `rand` on any path.
- **Fail-safe measurement.** Each exchange is guarded by a timeout and a bounded
  retry, so a flaky transport degrades into recorded drops rather than a hung run.

## Architecture

Hexagonal / ports-and-adapters. Dependencies point inward; the domain crates
(`types`, `core`) know nothing about axum, GraphQL, or sockets.

```mermaid
flowchart LR
    subgraph API [latencylab-api GraphQL]
      Q[Query]
      M[Mutation startBenchmark]
      S[Subscription runEvents]
    end
    subgraph CORE [latencylab-core]
      ENG[LatencyEngine]
      HIST[LatencyHistogram HDR]
      PORTS[[Ports: FeedChannel / RunRepository / EventSink / TransportFactory]]
    end
    subgraph INFRA [latencylab-infra adapters]
      LOOP[LoopbackFeed]
      UDP[UdpFeed]
      TCP[TcpFeed]
      REPO[MemoryRunRepository]
      BUS[BroadcastEventSink]
    end
    M --> ENG
    ENG --> HIST
    ENG --> PORTS
    PORTS -. implemented by .-> LOOP
    PORTS -. implemented by .-> UDP
    PORTS -. implemented by .-> TCP
    PORTS -. implemented by .-> REPO
    PORTS -. implemented by .-> BUS
    Q --> REPO
    S --> BUS
```

## Measurement Pipeline

```mermaid
sequenceDiagram
    participant C as Client (Mutation/CLI)
    participant E as LatencyEngine
    participant T as FeedChannel (transport)
    participant H as LatencyHistogram
    participant R as RunRepository
    C->>E: run(config, channel)
    loop for each message (warmup excluded)
        E->>E: t0 = clock.now()
        E->>T: exchange(wire_len)  [timeout + retry]
        T-->>E: ok
        E->>E: elapsed = clock.now() - t0
        E->>H: record(elapsed)
    end
    E->>H: percentiles()
    E->>R: save(summary)
    E-->>C: RunSummary (p50/p99/p99.9, throughput)
```

## Crate Layout

| Crate | Responsibility | Depends on |
|---|---|---|
| `latencylab-types` | Pure domain types: `MessageSeq`, `PayloadSize`, `Transport`, `RunConfig`, `Percentiles`, `RunSummary` | — |
| `latencylab-resilience` | `Clock`, timeout, retry (equal-jitter, no `rand`), circuit breaker, rate limiter | — |
| `latencylab-core` | `LatencyEngine`, `LatencyHistogram`, hexagonal ports, run events | types, resilience |
| `latencylab-infra` | Loopback / UDP / TCP channels, in-memory repository, broadcast event sink, transport factory | types, core |
| `latencylab-api` | async-graphql schema: Query, Mutation, Subscription | types, core, resilience |
| `latencylab-node` | Composition root: CLI (`serve` / `bench`), telemetry, axum wiring | all |

## Domain Model

- **`PayloadSize`** — validated `1..=1 MiB`; `wire_len()` floors at a 16-byte
  header so a sequence + timestamp always fits.
- **`Transport`** — `Loopback | Udp | Tcp`, parsed case-insensitively.
- **`RunConfig`** — transport, measured `message_count`, payload, and `warmup`
  count (excluded from the histogram).
- **`Percentiles`** — `count`, `min`, `p50`, `p90`, `p99`, `p999`, `max`, `mean`,
  all in nanoseconds.
- **`RunSummary`** — the immutable, persisted result: status, delivered/dropped,
  distribution, and sustained throughput.

## Transports

| Transport | What it measures | Tuning |
|---|---|---|
| `Loopback` | Runtime + allocator floor (no syscalls) | bounded Tokio channel round trip |
| `Udp` | Real kernel UDP send/recv over loopback | `socket2` 256 KiB send/recv buffers, address reuse |
| `Tcp` | Real kernel TCP stream over loopback | `TCP_NODELAY` (Nagle off) to expose per-message latency |

Each networked transport starts an in-process echo peer on construction and is
built through the `TransportFactory` port, so the engine stays transport-agnostic.

## Resilience

Every exchange runs inside `with_timeout(retry_if(...))`. The retry policy uses
capped exponential backoff with **equal jitter derived from the wall clock**
(no `rand` dependency). The circuit breaker and token-bucket rate limiter live in
the crate and are available, but are deliberately **kept off the measurement hot
path** so they cannot distort the latency numbers.

## GraphQL API

- **Query**: `apiVersion`, `transports`, `run(id)`, `runs`
- **Mutation**: `startBenchmark(input)` — runs a benchmark and returns its summary
- **Subscription**: `runEvents` — live `started | progress | completed | failed`

Guarded with `limit_depth(12)` and `limit_complexity(512)`. A GraphQL playground
is served at `GET /graphql`.

## Getting Started

```bash
# Build everything
cargo build --workspace

# Run the full test suite (all features)
cargo test --workspace --all-features

# One-shot benchmark (loopback | udp | tcp)
cargo run -p latencylab-node -- bench --transport udp --messages 20000 --payload 64 --warmup 2000

# Start the server (GraphQL + metrics)
cargo run -p latencylab-node -- serve --listen 127.0.0.1:8080
```

Example benchmark output:

```
transport=udp status=completed
delivered=20000 dropped=0 throughput=6956 msg/s
latency(us): min=48.48 p50=106.62 p90=200.19 p99=359.42 p999=621.57 max=3076.09 mean=129.31
```

## Configuration

| Variable | Default | Purpose |
|---|---|---|
| `LATENCYLAB_LISTEN` | `0.0.0.0:8080` | HTTP bind address |
| `LATENCYLAB_BUS_CAPACITY` | `4096` | Event-bus channel capacity |
| `RUST_LOG` | `info,latencylab=debug` | Tracing filter |

## Observability

- **Structured tracing** — JSON logs via `tracing-subscriber`.
- **Prometheus metrics** at `/metrics`:
  - `latencylab_runs_started_total`
  - `latencylab_messages_total`
  - `latencylab_runs_total{status=...}`
- **Health** — `/health/live`, `/health/ready`.
- Ready-made Prometheus scrape config, alert rules, Alertmanager routing, and a
  Grafana dashboard live under [`monitoring/`](monitoring).

## Complexity

| Operation | Time | Space | Notes |
|---|---|---|---|
| `LatencyHistogram::record` | O(1) | O(1) amortised | HDR bucket increment |
| `LatencyHistogram::percentiles` | O(B) | O(1) | B = fixed bucket count |
| `LatencyEngine::run` | O(N) | O(1) | N = total messages; histogram is bounded |
| `MemoryRunRepository::list` | O(R log R) | O(R) | R = stored runs (sorted newest-first) |
| `exchange` (loopback) | O(payload) | O(payload) | one bounded-channel round trip |

## Test Results

38 tests pass with `cargo test --workspace --all-features`.

| Crate | Tests | Focus |
|---|---|---|
| `latencylab-types` | 9 | payload/transport validation, sample math, config invariants |
| `latencylab-resilience` | 9 | clock, timeout, retry backoff, breaker, rate limiter |
| `latencylab-core` | 8 | histogram ordering/merge, engine happy + failure paths |
| `latencylab-infra` | 6 + 3 e2e | adapters + end-to-end runs over loopback/UDP/TCP |
| `latencylab-api` | 1 | GraphQL mutation → query round trip |
| `latencylab-node` | 2 | context wiring, metrics recorder |

```
test result: ok. 9 passed  # types
test result: ok. 9 passed  # resilience
test result: ok. 8 passed  # core
test result: ok. 6 passed  # infra (unit)
test result: ok. 3 passed  # infra (engine_e2e integration)
test result: ok. 1 passed  # api
test result: ok. 2 passed  # node
```

## Benchmarks

Criterion benchmarks in [`crates/latencylab-node/benches`](crates/latencylab-node/benches):

```bash
cargo bench -p latencylab-node
```

- `histogram_record_10k` — records 10 000 samples and projects percentiles.
- `loopback_exchange_64b` — one in-process 64-byte round trip.

## Docker & Compose

```bash
# Build and run just the service
docker compose up --build latencylab

# Bring up the monitoring stack (Prometheus + Alertmanager + Grafana)
docker compose --profile monitoring up
```

The image is a multi-stage build (`rust:1.95-bookworm` → `debian:bookworm-slim`)
running as a non-root user (uid 10001).

## Design Guideline Coverage

See [EVALUATION.md](EVALUATION.md) for a point-by-point self-assessment against
the 30-item production-grade engineering checklist.

## License

MIT — see [LICENSE](LICENSE).
