//! What the game says about its own timing when it ends.

use play::{Phase, Snapshot};
use session::{Reading, Timing};
use tb_backend::Stats;

const BUCKETS: usize = 5000;

/// Counts values by size, so that hours of play take no more room than seconds.
struct Histogram {
    counts: Vec<u64>,
    /// The size of a bucket, in the unit of the values.
    step: f64,
    total: u64,
    most: f64,
}

impl Histogram {
    fn new(step: f64) -> Histogram {
        Histogram { counts: vec![0; BUCKETS], step, total: 0, most: 0.0 }
    }

    fn add(&mut self, value: f64) {
        // The last bucket has all that are too large.
        let bucket = ((value / self.step) as usize).min(BUCKETS - 1);
        self.counts[bucket] += 1;
        self.total += 1;
        self.most = self.most.max(value);
    }

    /// The upper end of the bucket below which `share` of the values are.
    fn quantile(&self, share: f64) -> f64 {
        let wanted = (self.total as f64 * share).ceil() as u64;
        let mut seen = 0;
        for bucket in 0..BUCKETS {
            seen += self.counts[bucket];
            if seen >= wanted && seen > 0 {
                return ((bucket + 1) as f64 * self.step).min(self.most);
            }
        }
        self.most
    }
}

/// What the picture showed in one frame.
struct Shown {
    epoch: u64,
    /// With its fraction.
    tick: f64,
}

pub struct Statistics {
    /// In ms, between two frames that were both shown.
    frame_times: Histogram,
    /// In ms, from reading the car to handing over its picture.
    ages: Histogram,
    /// In us: how much further the car went from one frame to the next than time did, or less far.
    unevenness: Histogram,
    before: Option<Shown>,
    average_frame: f64,
}

impl Statistics {
    pub fn new() -> Statistics {
        Statistics {
            frame_times: Histogram::new(0.02),
            ages: Histogram::new(0.02),
            unevenness: Histogram::new(1.0),
            before: None,
            average_frame: 1.0 / 60.0,
        }
    }

    /// Once per frame, with the seconds between this reading and the one before.
    pub fn read(&mut self, reading: &Reading, frame_time: f64) {
        self.average_frame += (frame_time - self.average_frame) * (2.0 * frame_time).min(1.0);
        if reading.phase != Phase::Running {
            self.before = None;
            return;
        }
        let now = shown(&reading.previous, &reading.latest, reading.share);
        if let Some(before) = &self.before {
            if before.epoch == now.epoch {
                self.unevenness.add((((now.tick - before.tick) * s2_sim::DT - frame_time) * 1e6).abs());
            }
        }
        // A new run's picture waits at its first tick for a moment, since it is one tick late.
        self.before = if now.tick > 0.0 { Some(now) } else { None };
    }

    /// `age` is the seconds from reading the car to the end of the draw call.
    pub fn shown(&mut self, frame_time: f64, age: f64) {
        self.frame_times.add(frame_time * 1e3);
        self.ages.add(age * 1e3);
    }

    /// Over about the last half second.
    pub fn frames_per_second(&self) -> f64 {
        1.0 / self.average_frame.max(1e-6)
    }

    /// `game/check.sh` reads these lines.
    pub fn report(&self, stats: &Stats, timing: &Timing) -> String {
        let (times, uneven) = (&self.frame_times, &self.unevenness);
        format!(
            "frames: {} shown, {} skipped\n\
             frame time: median {:.2} ms, 99% {:.2} ms, longest {:.2} ms\n\
             age of the picture: median {:.2} ms, 99% {:.2} ms\n\
             car against time: median {:.0} us, 99% {:.0} us, most {:.0} us\n\
             ticks: {} steps, {} dropped, {} faults, longest step {} us\n\
             validation errors: {}",
            stats.frames,
            stats.skipped_frames,
            times.quantile(0.5),
            times.quantile(0.99),
            times.most,
            self.ages.quantile(0.5),
            self.ages.quantile(0.99),
            uneven.quantile(0.5),
            uneven.quantile(0.99),
            uneven.most,
            timing.steps,
            timing.dropped,
            timing.faults,
            timing.longest_step_us,
            stats.validation_errors,
        )
    }
}

fn shown(previous: &Snapshot, latest: &Snapshot, share: f64) -> Shown {
    let (from, to) = (previous.state.tick as f64, latest.state.tick as f64);
    let tick = if previous.epoch == latest.epoch { from + (to - from) * share } else { to };
    Shown { epoch: latest.epoch, tick }
}
