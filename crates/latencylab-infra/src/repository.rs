use std::collections::HashMap;

use async_trait::async_trait;
use latencylab_core::{PortError, RunRepository};
use latencylab_types::{RunId, RunSummary};
use parking_lot::RwLock;

/// A thread-safe in-memory run store. Suitable for the CLI and tests; a
/// Postgres-backed adapter would implement the same [`RunRepository`] port.
#[derive(Debug, Default)]
pub struct MemoryRunRepository {
    runs: RwLock<HashMap<u64, RunSummary>>,
}

impl MemoryRunRepository {
    /// Create an empty repository.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl RunRepository for MemoryRunRepository {
    async fn save(&self, summary: RunSummary) -> Result<(), PortError> {
        self.runs.write().insert(summary.id.value(), summary);
        Ok(())
    }

    async fn get(&self, id: RunId) -> Result<RunSummary, PortError> {
        self.runs
            .read()
            .get(&id.value())
            .cloned()
            .ok_or(PortError::NotFound(id.value()))
    }

    async fn list(&self) -> Result<Vec<RunSummary>, PortError> {
        let mut all: Vec<RunSummary> = self.runs.read().values().cloned().collect();
        all.sort_by_key(|s| std::cmp::Reverse(s.id.value()));
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use latencylab_types::{PayloadSize, Percentiles, RunConfig, RunStatus, Transport};

    fn summary(id: u64) -> RunSummary {
        RunSummary {
            id: RunId::new(id),
            config: RunConfig::new(Transport::Loopback, 10, PayloadSize::new(32).unwrap(), 0)
                .unwrap(),
            status: RunStatus::Completed,
            delivered: 10,
            dropped: 0,
            percentiles: Percentiles::empty(),
            throughput_msg_per_sec: 1.0,
            failure: None,
        }
    }

    #[tokio::test]
    async fn save_get_list() {
        let repo = MemoryRunRepository::new();
        repo.save(summary(1)).await.unwrap();
        repo.save(summary(2)).await.unwrap();

        assert_eq!(repo.get(RunId::new(2)).await.unwrap().id.value(), 2);
        assert!(repo.get(RunId::new(99)).await.is_err());

        let all = repo.list().await.unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id.value(), 2); // newest first
    }
}
