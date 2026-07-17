use serde::{Deserialize, Serialize};

/// Latency percentiles for a completed run, all in nanoseconds.
///
/// This is a plain data carrier. It is produced by the core histogram module
/// (backed by an HDR histogram) and projected by the API layer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Percentiles {
    /// Number of recorded samples.
    pub count: u64,
    /// Minimum observed latency.
    pub min_nanos: i64,
    /// 50th percentile (median).
    pub p50_nanos: i64,
    /// 90th percentile.
    pub p90_nanos: i64,
    /// 99th percentile.
    pub p99_nanos: i64,
    /// 99.9th percentile.
    pub p999_nanos: i64,
    /// Maximum observed latency.
    pub max_nanos: i64,
    /// Arithmetic mean.
    pub mean_nanos: f64,
}

impl Percentiles {
    /// An empty percentile set (no samples).
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            count: 0,
            min_nanos: 0,
            p50_nanos: 0,
            p90_nanos: 0,
            p99_nanos: 0,
            p999_nanos: 0,
            max_nanos: 0,
            mean_nanos: 0.0,
        }
    }

    /// Whether any samples were recorded.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The p99 tail expressed in microseconds, a common SLO unit.
    #[must_use]
    pub fn p99_micros(&self) -> f64 {
        self.p99_nanos as f64 / 1_000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_is_empty() {
        let p = Percentiles::empty();
        assert!(p.is_empty());
        assert_eq!(p.count, 0);
    }

    #[test]
    fn micros_conversion() {
        let mut p = Percentiles::empty();
        p.count = 1;
        p.p99_nanos = 12_500;
        assert!(!p.is_empty());
        assert!((p.p99_micros() - 12.5).abs() < f64::EPSILON);
    }
}
