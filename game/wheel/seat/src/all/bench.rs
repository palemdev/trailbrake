//! The test of the motor on the real device, which the setup asks for while the car waits.

use super::{milli, Line};
use input::{Rig, RigReader};
use tb_types::AllWheelAxes;
use wheel::{level, Outcome, Trial, TRIAL_MOST};
use wheel_limit::Limiter;

pub struct Bench {
    reader: RigReader,
    trial: Trial,
    /// What the player says that the base can do, in N m.
    base: f64,
    limiter: Limiter,
    asked: Option<u64>,
    /// In mN m.
    given: i32,
}

impl Bench {
    /// The most that the motor may get for it, as `Fitting::most`.
    pub fn most(base: f64) -> f64 {
        level(TRIAL_MOST, base, false)
    }

    /// `None` if the rig or the strength isn't valid.
    pub fn new(rig: &Rig, base: f64) -> Option<Bench> {
        // A NaN fails this too.
        if !(base >= 0.5 && base <= wheel::STRONGEST_BASE) {
            return None;
        }
        Some(Bench {
            reader: RigReader::new(rig)?,
            trial: Trial::new(),
            base,
            limiter: Limiter::new(milli(TRIAL_MOST)),
            asked: None,
            given: 0,
        })
    }

    /// Call it about every ms, also for a tenth of a second after the end, with the time in us. Without `may` the test
    /// fails, and there is no force.
    pub fn turn(&mut self, line: &mut impl Line, may: bool, now: u64) {
        let before = self.asked.unwrap_or(now.saturating_sub(1000));
        let since = now.saturating_sub(before) / 1000;
        if since == 0 {
            return;
        }
        self.asked = Some(before + since * 1000);
        let axes = line.swap(level(self.given as f64 * 1e-3, self.base, false)).unwrap_or(AllWheelAxes::NONE);
        let angle = if may { self.reader.read(&axes).ok().map(|hands| hands.angle) } else { None };
        // After a gap, the trial gives up by itself.
        let wanted = milli(self.trial.next(angle, since as f64 * 1e-3));
        let is_running = self.trial.outcome() == Outcome::Running;
        for _ in 0..since.min(100) {
            self.given = self.limiter.next(wanted, 0, 0, is_running);
        }
    }

    pub fn outcome(&self) -> Outcome {
        self.trial.outcome()
    }

    /// 0 to 1.
    pub fn progress(&self) -> f64 {
        self.trial.progress()
    }
}
