use async_graphql::{Context, Object};
use latencylab_types::{PayloadSize, RunConfig};

use crate::context::ApiContext;
use crate::model::{BenchInput, GqlRunSummary};

/// Command-side root mutation.
pub struct Mutation;

fn to_err(e: impl std::fmt::Display) -> async_graphql::Error {
    async_graphql::Error::new(e.to_string())
}

#[Object]
impl Mutation {
    /// Launch a latency benchmark and return its summary once complete.
    async fn start_benchmark(
        &self,
        ctx: &Context<'_>,
        input: BenchInput,
    ) -> async_graphql::Result<GqlRunSummary> {
        let api = ctx.data::<ApiContext>()?;
        let payload = PayloadSize::new(input.payload_bytes as usize).map_err(to_err)?;
        let config = RunConfig::new(
            input.transport.into(),
            input.message_count,
            payload,
            input.warmup,
        )
        .map_err(to_err)?;

        let channel = api.factory.build(config.transport).await.map_err(to_err)?;
        let summary = api.engine.run(config, channel).await.map_err(to_err)?;
        Ok(summary.into())
    }
}
