//! How values spread, for the report at the end.

use session::Lag;

const BUCKETS: usize = 5000;

/// Counts values by size, so that hours of play take no more room than seconds.
pub struct Histogram {
    counts: Vec<u64>,
    /// The size of a bucket, in the unit of the values.
    step: f64,
    pub total: u64,
    pub most: f64,
}

impl Histogram {
    pub fn new(step: f64) -> Histogram {
        Histogram { counts: vec![0; BUCKETS], step, total: 0, most: 0.0 }
    }

    pub fn add(&mut self, value: f64) {
        // The last bucket has all that are too large.
        let bucket = ((value / self.step) as usize).min(BUCKETS - 1);
        self.counts[bucket] += 1;
        self.total += 1;
        self.most = self.most.max(value);
    }

    /// The upper end of the bucket below which `share` of the values are, or the largest value if that is the last bucket.
    pub fn quantile(&self, share: f64) -> f64 {
        let wanted = (self.total as f64 * share).ceil() as u64;
        let mut seen = 0;
        for bucket in 0..BUCKETS {
            seen += self.counts[bucket];
            if seen >= wanted && seen > 0 && bucket < BUCKETS - 1 {
                return ((bucket + 1) as f64 * self.step).min(self.most);
            }
        }
        self.most
    }
}

/// How far ahead of being seen the headset's software let the game work on its pictures, and how far the car was behind for it.
pub struct Ahead {
    /// In ms.
    seen_in: Histogram,
    behind: Histogram,
    /// How often the car's last tick wasn't there yet.
    short: u64,
}

impl Ahead {
    pub fn new() -> Ahead {
        Ahead { seen_in: Histogram::new(0.02), behind: Histogram::new(0.02), short: 0 }
    }

    /// Once per picture, with both in s.
    pub fn add(&mut self, seen_in: f64, behind: f64) {
        self.seen_in.add(seen_in * 1e3);
        self.behind.add(behind * 1e3);
        self.short += u64::from(Lag::is_short(behind));
    }

    pub fn report(&self) -> String {
        format!(
            "seen after: 1% {:.2} ms, median {:.2} ms, 99% {:.2} ms, most {:.2} ms\n\
             car behind: median {:.2} ms, most {:.2} ms, {} times too little",
            self.seen_in.quantile(0.01),
            self.seen_in.quantile(0.5),
            self.seen_in.quantile(0.99),
            self.seen_in.most,
            self.behind.quantile(0.5),
            self.behind.most,
            self.short,
        )
    }
}
