use async_graphql::{Context, Object};

use crate::context::ApiContext;
use crate::model::GqlRunSummary;

/// Read-side root query.
pub struct Query;

fn to_err(e: impl std::fmt::Display) -> async_graphql::Error {
    async_graphql::Error::new(e.to_string())
}

#[Object]
impl Query {
    /// Service API version.
    async fn api_version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    /// The transports this lab can measure.
    async fn transports(&self) -> Vec<String> {
        vec!["LOOPBACK".into(), "UDP".into(), "TCP".into()]
    }

    /// Fetch a single run summary by id.
    async fn run(
        &self,
        ctx: &Context<'_>,
        id: u64,
    ) -> async_graphql::Result<Option<GqlRunSummary>> {
        let api = ctx.data::<ApiContext>()?;
        match api.repo.get(latencylab_types::RunId::new(id)).await {
            Ok(summary) => Ok(Some(summary.into())),
            Err(latencylab_core::PortError::NotFound(_)) => Ok(None),
            Err(e) => Err(to_err(e)),
        }
    }

    /// List all stored runs, newest first.
    async fn runs(&self, ctx: &Context<'_>) -> async_graphql::Result<Vec<GqlRunSummary>> {
        let api = ctx.data::<ApiContext>()?;
        let runs = api.repo.list().await.map_err(to_err)?;
        Ok(runs.into_iter().map(Into::into).collect())
    }
}
