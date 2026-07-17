//! GraphQL surface (CQRS read + command side) for the latency lab: queries over
//! stored runs, a `startBenchmark` mutation, and a live `runEvents` subscription.
#![forbid(unsafe_code)]

mod context;
mod model;
mod mutation;
mod query;
mod schema;
mod subscription;

pub use context::ApiContext;
pub use model::{BenchInput, GqlPercentiles, GqlRunEvent, GqlRunSummary, GqlTransport};
pub use mutation::Mutation;
pub use query::Query;
pub use schema::{build_schema, LlSchema};
pub use subscription::Subscription;
