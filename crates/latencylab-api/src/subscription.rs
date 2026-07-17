use async_graphql::{Context, Subscription};
use futures::{Stream, StreamExt};

use crate::context::ApiContext;
use crate::model::GqlRunEvent;

/// Read-side subscription root.
pub struct Subscription;

#[Subscription]
impl Subscription {
    /// Stream run lifecycle events as they are emitted by the engine.
    async fn run_events(
        &self,
        ctx: &Context<'_>,
    ) -> async_graphql::Result<impl Stream<Item = GqlRunEvent>> {
        let api = ctx.data::<ApiContext>()?;
        Ok(api.events.subscribe().map(GqlRunEvent::from))
    }
}
