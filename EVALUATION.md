# LatencyLab — Engineering Guideline Self-Evaluation

Legend: ✅ fully addressed · 🟡 partial / demonstrated in a slice · ⬜ out of scope

| # | Guideline | Status | Where / How |
|---|---|:--:|---|
| 1 | SOLID design | ✅ | Ports-and-adapters; single-responsibility crates; engine depends on trait ports (`FeedChannel`, `TransportFactory`, `RunRepository`, `EventSink`), not concretes |
| 2 | Microservices patterns | ✅ | CQRS write/read split (engine runs + emits events; GraphQL projects stored summaries); hexagonal boundaries |
| 3 | DB partitioning / sharding | 🟡 | Storage is behind the `RunRepository` port; the in-memory adapter ships, and the port is the exact seam for a partitioned Postgres store (see QuoteForge sibling for the hash-partition pattern) |
| 4 | Timeouts / retries / fault tolerance | ✅ | Every `exchange` runs inside `with_timeout(retry_if(...))`; failures degrade to a recorded `Failed` summary, never a hang |
| 5 | Rate limiting / circuit breaker | 🟡 | `RateLimiter<C>` and `CircuitBreaker<C>` are provided in `latencylab-resilience`, deliberately kept **off** the measurement hot path so they cannot distort latency numbers |
| 6 | Robust error handling | ✅ | `thiserror` enums (`InvalidParams`, `PortError`, `CoreError`) with stable `code()` and `is_retryable()`; no `unwrap` on runtime paths |
| 7 | GraphQL over REST | ✅ | Query (4 fields) + Mutation (`startBenchmark`) + Subscription (`runEvents`); depth/complexity limits |
| 8 | 100% meaningful test coverage | 🟡 | 38 tests: unit (types/histogram/engine), resilience (paused clock), GraphQL e2e, and 3 real-socket end-to-end runs (loopback/UDP/TCP) |
| 9 | Structure & composability | ✅ | Cargo workspace, 6 layered crates, dependencies point inward |
| 10 | Idiomatic Rust | ✅ | Newtypes, enums, `#[forbid(unsafe_code)]`, `From`/`Into`, iterator pipelines |
| 11 | Canonical crate stack | ✅ | tokio, async-graphql, axum, tower, thiserror, serde, metrics, tracing, mockall, criterion, hdrhistogram, socket2 |
| 12 | Generative / Agentic AI | ⬜ | Out of scope for this measurement-focused lab; the AI seam lives in the QuoteForge sibling project |
| 13 | Modular reusable components | ✅ | `latencylab-resilience` is a standalone, I/O-free toolkit generic over `Clock`; `LatencyHistogram` is reusable in isolation |
| 14 | Generics & trait bounds | ✅ | `LatencyEngine<C: Clock>`, `CircuitBreaker<C: Clock>`, `RateLimiter<C: Clock>`; `Arc<dyn Port>` seams |
| 15 | README with setup | ✅ | [README.md](README.md): TOC, badges, mermaid diagrams, complexity + test tables |
| 16 | Performance discipline | ✅ | Fixed-point integer nanoseconds; O(1) HDR recording; bounded histogram memory; `socket2` buffer tuning |
| 17 | Tokio async | ✅ | Async engine + ports; axum server; graceful shutdown on Ctrl-C/SIGTERM |
| 18 | Parallel / concurrent / batch | ✅ | `broadcast` fan-out; histogram `merge` supports segmented/parallel accumulation; batch replay loop |
| 19 | Logging & observability | ✅ | JSON tracing, Prometheus metrics (`latencylab_*`), health endpoints, Grafana/alerts in `monitoring/` |
| 20 | Recovery & edge cases | ✅ | Backward-clock clamp, short-read detection, timeout/retry exhaustion → `Failed` summary, warm-up exclusion |
| 21 | Event-driven / CQRS | ✅ | `RunEvent` bus (`broadcast`) drives subscriptions and metrics; reads served from the repository |
| 22 | Clean interfaces | ✅ | Narrow async traits with single responsibilities |
| 23 | Compile-time safety | ✅ | Validated newtypes (`PayloadSize`, `RunConfig`); an invalid run configuration cannot be constructed |
| 24 | Benchmarks & complexity | ✅ | Criterion benches (`histogram_record_10k`, `loopback_exchange_64b`); complexity table in README |
| 25 | CI/CD | ✅ | [.github/workflows/ci.yml](.github/workflows/ci.yml): fmt, clippy `-D warnings`, test, audit |
| 26 | Docker | ✅ | Multi-stage [Dockerfile](Dockerfile) (rust:1.95 → debian slim, non-root uid 10001) + [docker-compose.yml](docker-compose.yml) |
| 27 | Postman collection | ✅ | [postman_collection.json](postman_collection.json): health, metrics, all GraphQL ops |
| 28 | Self-evaluation | ✅ | This document |
| 29 | Deterministic reproducibility | ✅ | Loopback transport + `ManualClock` make engine tests reproducible; no `rand` on any path |
| 30 | Security hygiene | ✅ | `#[forbid(unsafe_code)]` workspace-wide; rustls-ready; non-root container; `cargo audit` in CI |

## Notes & Honest Gaps

- **Persistence (3, 8):** the default `RunRepository` is in-memory. The port is
  the exact seam for a partitioned Postgres store; the sibling QuoteForge project
  demonstrates the `PARTITION BY HASH` schema.
- **Resilience on the hot path (5):** the breaker and rate limiter are
  intentionally *not* wired into `exchange`, because adding them would add
  latency to the very thing being measured. They remain available for the
  control-plane surface.
- **Clock domain (20):** one-host measurement uses a single monotonic-ish clock,
  so reported latencies are honest round trips rather than cross-host one-way
  times. Cross-host measurement would require clock synchronisation (PTP), which
  is out of scope for this lab.
