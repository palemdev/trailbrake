//! Which ticks to keep.

use tb_types::Lap;

use super::Sample;

/// So many ticks between two samples, if nothing happens.
pub const EVERY: u64 = 20;
/// A body that turns or moves faster by so much after a single tick has hit something, in rad/s and m/s. In 20 ticks,
/// the blend would be 0.25 mrad and 0.5 mm off if it didn't know.
const TURN: f64 = 0.1;
const PUSH: f64 = 0.2;

/// Picks the samples that a path needs out of all ticks. It hands them to `keep`, in order, each with whether it comes
/// right after a jump. `Recorder::push` takes them like that.
#[derive(Clone, Copy, Debug)]
pub struct Sampler {
    every: u64,
    last: Option<Last>,
}

/// The last tick or jump.
#[derive(Clone, Copy, Debug)]
struct Last {
    sample: Sample,
    is_kept: bool,
    /// The time of the last one that was kept.
    kept_at: u64,
}

impl Sampler {
    /// Every so many ticks, and at least every tick.
    pub fn new(every: u64) -> Sampler {
        Sampler { every: every.max(1), last: None }
    }

    /// The car at the start and after each jump. That is always kept, and so is where the car jumped from.
    pub fn jump(&mut self, sample: &Sample, keep: &mut impl FnMut(&Sample, bool)) {
        self.finish(keep);
        keep(sample, self.last.is_some());
        self.last = Some(Last { sample: *sample, is_kept: true, kept_at: sample.time });
    }

    /// The car after a tick. It is kept when it is time, as the car hits something, and as something of the lap changes
    /// other than its time: a lap can only be cut out of a path where there is a sample. As the car hits something, the
    /// tick before is kept too, or the car would slow down before it got there.
    pub fn tick(&mut self, sample: &Sample, keep: &mut impl FnMut(&Sample, bool)) {
        let Some(last) = self.last else { return self.jump(sample, keep) };
        let is_hit = is_hit(&last.sample, sample);
        if is_hit {
            self.finish(keep);
        }
        let is_kept = is_hit || sample.time - last.kept_at.min(sample.time) >= self.every || is_other(&last.sample, sample);
        if is_kept {
            keep(sample, false);
        }
        self.last = Some(Last { sample: *sample, is_kept, kept_at: if is_kept { sample.time } else { last.kept_at } });
    }

    /// Hands over the last tick if it wasn't kept, so that the path goes up to here.
    pub fn finish(&mut self, keep: &mut impl FnMut(&Sample, bool)) {
        if let Some(last) = &mut self.last {
            if !last.is_kept {
                keep(&last.sample, false);
                last.is_kept = true;
                last.kept_at = last.sample.time;
            }
        }
    }
}

/// A wall, or a bump that takes the suspension to its stops.
fn is_hit(old: &Sample, new: &Sample) -> bool {
    let (old, new) = (&old.snapshot, &new.snapshot);
    let blow = |blow: tb_types::Blow| blow.tick;
    old.last_blow.map(blow) != new.last_blow.map(blow)
        || (new.body.angular_velocity - old.body.angular_velocity).length() > TURN
        || (new.body.velocity - old.body.velocity).length() > PUSH
}

/// Whether the lap is another, or another part of it, or not valid any more.
fn is_other(old: &Sample, new: &Sample) -> bool {
    match (old.lap, new.lap) {
        (
            Lap::Timed { ticks: before, sector: old_sector, is_valid: was_valid },
            Lap::Timed { ticks, sector, is_valid },
        ) => ticks < before || sector != old_sector || is_valid != was_valid,
        (Lap::None, Lap::None) | (Lap::Out, Lap::Out) => false,
        _ => true,
    }
}
