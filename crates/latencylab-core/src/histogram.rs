use hdrhistogram::Histogram;
use latencylab_types::Percentiles;

/// A high-dynamic-range accumulator for one-way / round-trip latencies in
/// nanoseconds.
///
/// Backed by an HDR histogram covering 1 ns .. 3600 s at 3 significant figures,
/// giving bounded memory and O(1) recording regardless of sample count. Values
/// outside the range are clamped via [`Histogram::saturating_record`].
#[derive(Debug, Clone)]
pub struct LatencyHistogram {
    hist: Histogram<u64>,
    sum: u128,
}

impl LatencyHistogram {
    /// Lowest trackable value (1 ns).
    const LOW: u64 = 1;
    /// Highest trackable value (~1 hour in ns), generous for any host path.
    const HIGH: u64 = 3_600_000_000_000;
    /// Significant value digits.
    const SIGFIG: u8 = 3;

    /// Create an empty histogram. The bounds are compile-time constants, so
    /// construction is infallible in practice; a failure is treated as a bug.
    #[must_use]
    pub fn new() -> Self {
        let hist = Histogram::new_with_bounds(Self::LOW, Self::HIGH, Self::SIGFIG)
            .expect("valid HDR histogram bounds");
        Self { hist, sum: 0 }
    }

    /// Record one latency sample in nanoseconds (clamped, never negative).
    pub fn record(&mut self, latency_nanos: i64) {
        let v = latency_nanos.max(0) as u64;
        self.hist.saturating_record(v);
        self.sum += u128::from(v);
    }

    /// Number of recorded samples.
    #[must_use]
    pub fn count(&self) -> u64 {
        self.hist.len()
    }

    /// Whether any samples were recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.hist.is_empty()
    }

    /// Merge another histogram into this one (for parallel/segmented runs).
    pub fn merge(&mut self, other: &Self) {
        // add() only fails on incompatible bounds, which cannot happen here.
        let _ = self.hist.add(&other.hist);
        self.sum += other.sum;
    }

    /// Project the current distribution into a [`Percentiles`] snapshot.
    #[must_use]
    pub fn percentiles(&self) -> Percentiles {
        if self.hist.is_empty() {
            return Percentiles::empty();
        }
        let count = self.hist.len();
        let mean = self.sum as f64 / count as f64;
        Percentiles {
            count,
            min_nanos: self.hist.min() as i64,
            p50_nanos: self.hist.value_at_quantile(0.50) as i64,
            p90_nanos: self.hist.value_at_quantile(0.90) as i64,
            p99_nanos: self.hist.value_at_quantile(0.99) as i64,
            p999_nanos: self.hist.value_at_quantile(0.999) as i64,
            max_nanos: self.hist.max() as i64,
            mean_nanos: mean,
        }
    }
}

impl Default for LatencyHistogram {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_projects_to_empty() {
        let h = LatencyHistogram::new();
        assert!(h.is_empty());
        assert!(h.percentiles().is_empty());
    }

    #[test]
    fn records_and_orders_percentiles() {
        let mut h = LatencyHistogram::new();
        for v in 1..=1000 {
            h.record(v * 1_000); // 1us .. 1ms
        }
        let p = h.percentiles();
        assert_eq!(p.count, 1000);
        assert!(p.min_nanos <= p.p50_nanos);
        assert!(p.p50_nanos <= p.p90_nanos);
        assert!(p.p90_nanos <= p.p99_nanos);
        assert!(p.p99_nanos <= p.max_nanos);
        assert!(p.mean_nanos > 0.0);
    }

    #[test]
    fn negative_is_clamped() {
        let mut h = LatencyHistogram::new();
        h.record(-5);
        assert_eq!(h.count(), 1);
        assert_eq!(h.percentiles().min_nanos, 0);
    }

    #[test]
    fn merge_combines_counts() {
        let mut a = LatencyHistogram::new();
        let mut b = LatencyHistogram::new();
        a.record(1_000);
        b.record(2_000);
        a.merge(&b);
        assert_eq!(a.count(), 2);
    }
}
