//! Racing against drivers of the computer.
//!
//! `race` has the rules and wants an order for each car. Here is who gives them: a `Contest` asks its people for theirs,
//! and works out those of the opponents. So a race depends only on its `Start` and on what its people did, and that is
//! all that a recording needs.
//!
//! An opponent sees what a person could: where the others were 0.2 s ago, moved on by their speed. Ten times a second it
//! compares the ways through the next seconds, which are the practised line and five lanes, and takes the best one. In
//! every tick it brakes for whoever is in its way.
//!
//! Nothing here reads a clock or a file, and equal orders give equal races, which `Contest::hash` compares. If a change
//! makes opponents or rules behave differently, `ci.sh` says so and `races rules write` gives it another `RULES`, or
//! another `JUDGE` if only races with the rules on have changed. Older recordings can't be played then.

mod circuit;
mod contest;
mod field_of;
mod future;
mod pilot;
mod reference;
mod rules;
mod sights;
#[cfg(test)]
mod tests;
mod ways;

pub use circuit::Circuit;
pub use contest::{Contest, Seat, Start, Tyres};
pub use field_of::field_of;
pub use pilot::{Reason, Yields};
pub use rules::{JUDGE, RULES};

use driver::Limits;

/// What the drivers reckon with of a car. All opponents drive the same one, and a player's setup hardly changes it.
#[derive(Clone, Copy, Debug)]
struct Form {
    /// Of the outline in m.
    length: f64,
    width: f64,
    /// What the brakes do at rest, in m/s^2.
    brakes: f64,
    /// Whoever moves behind another car and has to brake harder than this in m/s^2 for it has nothing left if that one
    /// brakes too.
    gentle: f64,
    /// No car slows down more than this in m/s^2, only one that hits something.
    hardest: f64,
    /// How much harder than the roadster it can brake at speed, and never below 1. What two ways through the next seconds
    /// differ by in m grows like this, and so does what a driver sees coming.
    vigour: f64,
    /// From the grid, a driver holds the throttle down up to this speed in m/s, which is past the first shift.
    launched: f64,
}

/// The first two by the brakes at rest. The roadster has 10.6 m/s^2, so these are 5 and 6.
const FOLLOWS: f64 = 0.47;
const GENTLE: f64 = 0.565;
/// The hardest is what the brakes do at this speed in m/s, where downforce helps them.
const FAST: f64 = 60.0;
/// What `Form::vigour` is 1 for, in m/s^2: what the roadster does at that speed.
const ROADSTER_BRAKES: f64 = 11.0;
/// A tenth of a second at the start decides who is beside whom at the first bend, so a driver does what a person does.
/// This is in m/s, and for a car with a longer first gear that many times the speed of the first shift.
const LAUNCHED: f64 = 20.0;
const PAST_SHIFT: f64 = 1.2;

/// What a follower keeps from the car ahead in m.
const FOLLOW_GAP: f64 = 0.9;
/// What else it keeps in s, and how much slower than the other car it gets for each m that is missing, in 1/s: behind
/// somebody who says nothing, and behind an opponent, whose brakes are no surprise. On the grid the cars stand 8 m apart.
/// With the first pair of numbers behind everybody, each braked on the way to the first bend until it was 17 m behind the
/// next one, and whoever came from behind drove past the last of them.
const FOLLOW_GUESS: (f64, f64) = (0.3, 1.5);
const FOLLOW_TOLD: (f64, f64) = (0.15, 0.7);
/// Behind somebody quick who says nothing, it counts on more of its brakes, this many times `FOLLOWS`, and keeps less,
/// in s. With `FOLLOWS` it braked long before them for each bend, and was near a slower person for an eighth of a race.
/// With 0.8 of the brakes it hit cars that stopped, and stood behind them for good. That begins at the first of these
/// speeds of the other car in m/s and holds in full from the second one on, since a slow one may stand soon.
const FOLLOWS_QUICK: f64 = 0.65 / FOLLOWS;
const FOLLOW_QUICK: f64 = 0.25;
const QUICK: (f64, f64) = (5.0, 15.0);

/// Of `Form::follow_racing`: following a racing person closely while keeping braking margin when they brake hard.
const RACING_GAP: f64 = 1.0;
const RACING_TIME: f64 = 0.12;
const RACING_BRAKES: f64 = 0.80;
const RACING_BRAKING_GAP: f64 = 1.5;
const RACING_BRAKING_TIME: f64 = 0.20;
const RACING_BRAKING_BRAKES: f64 = 0.65;
/// Of `Form::follow_fought`: what is left behind a person who races, in m, the share of the brakes that it counts on, and by how
/// many m/s it is slower than they are at most, for each m that it is too near and in all. So it stays close, but doesn't push.
const FOUGHT_GAP: f64 = 0.4;
const FOUGHT_BRAKES: f64 = 0.90;
const EASES: f64 = 1.5;
const EASES_MOST: f64 = 2.0;
/// Of `Form::follow_told`: what is left between two cars in m, what else in s, and the share of the brakes that it counts on.
const TOLD_GAP: f64 = 0.7;
const TOLD_TIME: f64 = 0.09;
const TOLD_BRAKES: f64 = 0.85;
/// Bends and slopes leave it at least so much of them, in m/s^2.
const LEAST_BRAKES: f64 = 3.0;
/// It looks so many times ahead, every so many s, and the brakes take so long to bite, in s.
const TOLD_STEPS: (usize, f64) = (12, 0.25);
const BITES: f64 = 0.1;

/// Of `Form::last_room`: what is left between them in m, the time in s until the one behind brakes too, since it sees what was
/// 0.2 s ago, and the share of the brakes that is sure.
const LAST_GAP: f64 = 0.5;
const NOTICES: f64 = 0.2;
const SURE: f64 = 0.9;

impl Form {
    fn of(limits: &Limits) -> Form {
        let brakes = limits.at(0.0).brake;
        let hardest = limits.at(FAST).brake;
        let shift = limits.gears.first().map_or(0.0, |gear| gear.up_speed);
        Form {
            length: limits.length,
            width: limits.width,
            brakes,
            gentle: GENTLE * brakes,
            hardest,
            vigour: (hardest / ROADSTER_BRAKES).max(1.0),
            launched: LAUNCHED.max(PAST_SHIFT * shift),
        }
    }

    /// By how much more than half its width a car reaches to each side in m, if its nose points across the track by an angle
    /// with this sine.
    fn reaches(&self, turned: f64) -> f64 {
        let along = (1.0 - turned * turned).max(0.0).sqrt();
        (0.5 * (self.width * (along - 1.0) + self.length * turned)).max(0.0)
    }

    /// The last room: with less than so many m to the middle of a car ahead, whoever comes behind it can no longer brake for it
    /// if it brakes fully from now on. Both slow down equally then, so the one that is quicker stays so until they hit. `least`
    /// is the speed that the other one has told to slow down to. `follow` aims for more than that.
    fn last_room(&self, own: f64, its: f64, least: f64) -> f64 {
        let fast = (own / FAST).min(1.0);
        let brakes = SURE * (self.brakes + (self.hardest - self.brakes) * fast * fast);
        let least = least.clamp(0.0, its.max(0.0));
        // Whoever is slower than that already doesn't get any nearer.
        let own = own.max(least);
        // Down to the speed at which both go on. To a stop it would be up to 20 m more before a bend, and then the quicker one
        // of two opponents was held up more often.
        let (own_way, its_way) = ((own - least) * (own - least), (its - least) * (its - least));
        self.length + LAST_GAP + NOTICES * (own - least) + (0.5 * (own_way - its_way) / brakes).max(0.0)
    }

    /// The most speed from which braking from now on still keeps it behind a car that has told what it is up to. `lost` is
    /// what `Circuit::brakes_lose` says, and `after` gives how far ahead that car is in so many s in m, and its speed.
    fn follow_told(&self, own: f64, lost: (f64, f64), after: impl Fn(f64) -> (f64, f64)) -> f64 {
        let fast = (own / FAST).min(1.0);
        let full = self.brakes + (self.hardest - self.brakes) * fast * fast;
        let brakes = (TOLD_BRAKES * (1.0 - lost.0) * full - lost.1).max(LEAST_BRAKES);
        let usual = self.length + TOLD_GAP + TOLD_TIME * own;
        let (gap, its) = after(0.0);
        // Too near already, ease back smoothly—but never brake below our own speed if the car ahead is already
        // pulling away cleanly (`its > own + 0.3 && gap > length + 0.8`).
        let mut most = if gap < usual {
            if its > own + 0.3 && gap > self.length + 0.8 {
                its
            } else {
                (its + FOLLOW_TOLD.1 * (gap - usual)).max(0.0)
            }
        } else {
            f64::MAX
        };
        let keeps = usual.min(gap.max(self.length + 0.3));
        for step in 1..TOLD_STEPS.0 + 1 {
            let time = step as f64 * TOLD_STEPS.1;
            let (gap, its) = after(time);
            let braked = time - BITES;
            let speed = (gap - keeps + 0.5 * brakes * braked * braked) / time;
            // Once it is as slow as the other one, it follows on, and what comes later says nothing about now.
            if step == 1 || speed - brakes * braked >= its - 0.5 {
                most = most.min(speed.max(0.0));
            }
        }
        most
    }

    /// The most speed behind a racing person (not standing, sliding or emergency-braking), using the car's real
    /// speed-dependent braking and their predicted future. `bends_pad` reserves extra room when braking inside a bend
    /// where turning takes part of the available braking grip.
    fn follow_racing(
        &self,
        own: f64,
        lost: (f64, f64),
        bends_pad: f64,
        brakes_hard: bool,
        after: impl Fn(f64) -> (f64, f64),
    ) -> f64 {
        let fast = (own / FAST).min(1.0);
        let full = self.brakes + (self.hardest - self.brakes) * fast * fast;
        let share = if brakes_hard { RACING_BRAKING_BRAKES } else { RACING_BRAKES };
        let brakes = (share * (1.0 - lost.0) * full - lost.1).max(LEAST_BRAKES);
        let pad = if brakes_hard { bends_pad } else { 0.0 };
        let time_gap = if brakes_hard { RACING_BRAKING_TIME } else { RACING_TIME };
        let gap_pad = if brakes_hard { RACING_BRAKING_GAP } else { RACING_GAP };
        let usual = self.length + gap_pad + pad + time_gap * own;
        let (gap, its) = after(0.0);
        let mut most = if gap < usual {
            if !brakes_hard && its > own + 0.3 && gap > self.length + 0.8 {
                its
            } else {
                (its + FOLLOW_TOLD.1 * (gap - usual)).max(0.0)
            }
        } else {
            f64::MAX
        };
        let keeps = usual.min(gap.max(self.length + if brakes_hard { 0.9 + pad } else { 0.4 }));
        for step in 1..TOLD_STEPS.0 + 1 {
            let time = step as f64 * TOLD_STEPS.1;
            let (gap, its) = after(time);
            let braked = time - BITES;
            let speed = (gap - keeps + 0.5 * brakes * braked * braked) / time;
            if step == 1 || speed - brakes * braked >= its - 0.5 {
                most = most.min(speed.max(0.0));
            }
        }
        most
    }

    /// The most speed behind a person who races: it brakes late, and stays close to their bumper. `lost` and `after` are
    /// as for `follow_told`.
    fn follow_fought(&self, own: f64, lost: (f64, f64), after: impl Fn(f64) -> (f64, f64)) -> f64 {
        let fast = (own / FAST).min(1.0);
        let full = self.brakes + (self.hardest - self.brakes) * fast * fast;
        let brakes = (FOUGHT_BRAKES * (1.0 - lost.0) * full - lost.1).max(LEAST_BRAKES);
        let (gap, its) = after(0.0);
        let keeps = self.length + FOUGHT_GAP;
        let mut most = if gap < keeps { its - EASES * (keeps - gap) } else { f64::MAX };
        for step in 1..TOLD_STEPS.0 + 1 {
            let time = step as f64 * TOLD_STEPS.1;
            let (gap, its) = after(time);
            let braked = time - BITES;
            let speed = (gap - keeps + 0.5 * brakes * braked * braked) / time;
            if step == 1 || speed - brakes * braked >= its - 0.5 {
                most = most.min(speed.max(0.0));
            }
        }
        most.max((its - EASES_MOST).max(0.0))
    }

    /// The most speed behind a car with this speed, whose middle is `gap` m ahead. If its future is a guess, nobody has
    /// told what it is up to.
    fn follow(&self, gap: f64, speed: f64, own: f64, is_guess: bool) -> f64 {
        let (time, slows) = if is_guess { FOLLOW_GUESS } else { FOLLOW_TOLD };
        let quick = if is_guess { math::clamp((speed - QUICK.0) / (QUICK.1 - QUICK.0), 0.0, 1.0) } else { 0.0 };
        let time = math::blend(time, FOLLOW_QUICK, quick);
        let follows = FOLLOWS * self.brakes * math::blend(1.0, FOLLOWS_QUICK, quick);
        let room = gap - self.length - FOLLOW_GAP - time * own;
        if room > 0.0 { (speed * speed + 2.0 * follows * room).sqrt() } else { (speed + slows * room).max(0.0) }
    }
}
