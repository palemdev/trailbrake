//! The last word on the torque that a wheel gets. It knows nothing of cars, and it expects whoever asks to be wrong.
//!
//! Everything is a whole number, so that it can be proved: torque in mN m, the rim's rate in degrees a second, and time
//! in calls of `Limiter::next`, which are 1 ms apart. Whatever it is told, in any order:
//!
//! - what comes out is never above the limit,
//! - it changes by at most an eighth of the limit in a call and 1 mN m,
//! - `FALL` calls after the last permission it is 0, and stays so until there is one again.

#[cfg(test)]
mod tests;

/// The highest limit that anybody can ask for, in mN m.
pub const STRONGEST: i32 = 30_000;
/// Calls from nothing to the whole torque, and back to nothing.
pub const RISE: i32 = 500;
pub const FALL: i32 = 100;
/// Every push fades between these rates, whichever way it points. A wheel that turns the sign round would otherwise be
/// driven on by what is meant to brake it.
pub const FADE_FROM: i32 = 900;
pub const FADE_TO: i32 = 1200;
/// So many calls in a row in which the rim turns at over `RUNAWAY` against a force of at least `TELLING` lock it. The
/// quickest arms of `simlab/wheel` reach 980 against the force, and a wheel that turns the sign round over 1200.
pub const RUNAWAY: i32 = 1050;
pub const PATIENCE: i32 = 100;
pub const TELLING: i32 = 500;

/// What `share` counts to. It is a multiple of `RISE` and of `FALL`.
const WHOLE: i32 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Off,
    Rising,
    On,
    Falling,
    /// The rim ran away from its push. Only `unlock` ends it.
    Locked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limiter {
    most: i32,
    share: i32,
    given: i32,
    against: i32,
    is_locked: bool,
    was_allowed: bool,
}

impl Limiter {
    /// With `most` in mN m as the limit, held to `0..=STRONGEST`.
    pub fn new(most: i32) -> Limiter {
        Limiter { most: hold(most, 0, STRONGEST), share: 0, given: 0, against: 0, is_locked: false, was_allowed: false }
    }

    /// The torque for the next ms. `wanted` and the rim's `rate` are positive to the left.
    ///
    /// `telling` is the part of `wanted` that can tell whether the device turns the sign round. Damping can't: it is
    /// against every movement, also that of a player with quick hands.
    pub fn next(&mut self, wanted: i32, telling: i32, rate: i32, is_allowed: bool) -> i32 {
        let wanted = hold(wanted, -self.most, self.most);
        // Far more than any rim, but still something that can be negated.
        let rate = hold(rate, -1_000_000, 1_000_000);
        let speed = if rate < 0 { -rate } else { rate };
        self.watch(telling, rate, speed);

        self.was_allowed = is_allowed;
        self.share = if is_allowed && !self.is_locked {
            hold(self.share + WHOLE / RISE, 0, WHOLE)
        } else {
            hold(self.share - WHOLE / FALL, 0, WHOLE)
        };
        let left = hold(FADE_TO - speed, 0, FADE_TO - FADE_FROM);
        let goal = wanted * left / (FADE_TO - FADE_FROM);
        let step = self.most / 8 + 1;
        let near = hold(goal, self.given - step, self.given + step);
        // The share comes last, since nothing may hold up the way to 0.
        let bound = self.most * self.share / WHOLE;
        self.given = hold(near, -bound, bound);
        self.given
    }

    fn watch(&mut self, telling: i32, rate: i32, speed: i32) {
        let is_against = (telling >= TELLING && rate < 0) || (telling <= -TELLING && rate > 0);
        // Without a push there is nothing to run away from.
        if is_against && speed > RUNAWAY && self.share > 0 {
            self.against = hold(self.against + 1, 0, PATIENCE);
        } else {
            self.against = 0;
        }
        if self.against >= PATIENCE {
            self.is_locked = true;
        }
    }

    pub fn phase(&self) -> Phase {
        if self.is_locked {
            Phase::Locked
        } else if self.was_allowed {
            if self.share == WHOLE { Phase::On } else { Phase::Rising }
        } else if self.share > 0 {
            Phase::Falling
        } else {
            Phase::Off
        }
    }

    /// Whoever makes a new limiter in place of a locked one has to lock it too.
    pub fn lock(&mut self) {
        self.is_locked = true;
    }

    /// The player wants the force again. It rises from nothing, as after a pause.
    pub fn unlock(&mut self) {
        if self.is_locked && self.share == 0 {
            self.is_locked = false;
            self.against = 0;
        }
    }
}

/// `x` held to `low..=high`, where `low` isn't above `high`.
fn hold(x: i32, low: i32, high: i32) -> i32 {
    if x < low {
        low
    } else if x > high {
        high
    } else {
        x
    }
}
