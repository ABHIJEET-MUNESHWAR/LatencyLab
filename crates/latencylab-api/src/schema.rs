use async_graphql::Schema;

use crate::context::ApiContext;
use crate::mutation::Mutation;
use crate::query::Query;
use crate::subscription::Subscription;

/// The concrete GraphQL schema type for the latency lab.
pub type LlSchema = Schema<Query, Mutation, Subscription>;

/// Build the schema with depth/complexity guards and shared context.
#[must_use]
pub fn build_schema(ctx: ApiContext) -> LlSchema {
    Schema::build(Query, Mutation, Subscription)
        .data(ctx)
        .limit_depth(12)
        .limit_complexity(512)
        .finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use latencylab_core::{EngineConfig, LatencyEngine};
    use latencylab_infra::{BroadcastEventSink, DefaultTransportFactory, MemoryRunRepository};
    use latencylab_resilience::SystemClock;

    fn ctx() -> ApiContext {
        let repo = Arc::new(MemoryRunRepository::new());
        let bus = Arc::new(BroadcastEventSink::new(64));
        let engine = Arc::new(LatencyEngine::new(
            repo.clone(),
            bus.clone(),
            Arc::new(SystemClock),
            EngineConfig::default(),
        ));
        ApiContext {
            engine,
            factory: Arc::new(DefaultTransportFactory::new()),
            repo,
            events: bus,
        }
    }

    #[tokio::test]
    async fn run_benchmark_then_query() {
        let schema = build_schema(ctx());
        let mutation = r#"mutation {
            startBenchmark(input: {
                transport: LOOPBACK, messageCount: 50, payloadBytes: 64, warmup: 5
            }) { id status delivered percentiles { count p99Nanos } }
        }"#;
        let res = schema.execute(mutation).await;
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let query = r#"{ runs { id status } transports }"#;
        let res = schema.execute(query).await;
        assert!(res.errors.is_empty(), "{:?}", res.errors);
    }
}
