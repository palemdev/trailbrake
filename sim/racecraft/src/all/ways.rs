//! Racecraft: compares the ways through the next seconds, and takes the best one.
//!
//! Following, passing, staying side by side and going back to the line all come from this one comparison.

use driver::{window, Entry, Limits, Mark, Plan, Spot};
use race::MOST_CARS;
use math::{blend, clamp, divide_or, vec3, Vec3, FORWARD};
use tb_types::DT;

use super::circuit::{bend, Circuit, CORRIDORS, DIVE, TARGETS, WAYS};
use super::future::{Future, Rival, CRAWLS, LEADS, STEP, STEPS};
use super::pilot::{close_guessed, is_near, is_wrong_way, TURNS_IN_GUESSED};
use super::Form;

/// Between two cars that are beside each other, between their sides in m, while neither moves across and while one does.
const APART: f64 = 0.38;
const APART_MOVING: f64 = 0.52;
/// Cars that are beside each other, or will be so soon in s, each keep to their side of a line between them, with so much
/// from it to a car's side in m, and more beside somebody who doesn't say what they are up to. They do so for so long
/// ahead, and are free again bit by bit over the next seconds.
const SOON: f64 = 0.8;
const SIDE_GAP: f64 = 0.25;
/// The same to a stranger, and to one who is ahead: they may weave, and don't see it coming.
const SIDE_GAP_GUESSED: f64 = 0.6;
const SIDE_GAP_AHEAD: f64 = 1.5;
const SIDE_TIME: f64 = 2.0;
const FREE_TIME: f64 = 2.0;
/// Two cars are on one lane if there is less than so many m between their sides.
const LANE: f64 = 0.2;
/// So many s before it gets to a stranger, it stays on the side of them on which it is.
const KEEPS_ITS_SIDE: f64 = 2.5;
/// Whoever brakes hard, and in a second will be slower than this share of what the next bend allows, may be about to stop.
/// They are reached sooner then than their speed says. Without the bend it kept them from following somebody into every
/// braking zone: the roadster was near a person for 41 instead of 95% of a race.
const BRAKES_FOR_NO_BEND: f64 = 0.9;
/// The sideways acceleration of a move in m/s^2, for the roadster, and more by `Form::vigour`: into a bend, a GT3 car has
/// left the braking zone before a slow move is over, beside a car that still brakes. Then a move's least and greatest time
/// in s.
const MOVE_PUSH: f64 = 2.5;
pub(super) const MOVE_TIMES: (f64, f64) = (1.3, 3.5);
/// For each m across, a slow car goes at least so many m forward.
const STEEPEST: f64 = 7.0;
/// Right behind a car that stands there is no room for that. There it goes round as tightly as in a bend of this radius in m,
/// nearly twice what the cars can do. A fixed share of the way across wasn't enough: from the road's edge, it never got past.
const TIGHTEST: f64 = 8.0;
/// Between it and the way round it, in m.
const ROUND: f64 = 0.4;
/// A car slower than this in m/s lays its way round anew from where it is, unless that has so much room, in m.
const STARTS_ANEW: f64 = 1.0;
const ROUND_WELL: f64 = 0.7;
/// The length in m of what is renewed at a time.
const RENEWS: f64 = 60.0;
/// How much of the way ahead gets new speeds: so many s, but at least and at most so many m.
const WINDOW_TIME: f64 = 6.0;
const WINDOW: (f64, f64) = (120.0, 400.0);
/// The marks that a driver needs behind the car.
const BEHIND: usize = 3;
/// What counts besides the way that is made, in m: getting past a car, staying off the line for each m, and changing
/// one's mind, which costs much more while a move is under way: a car that swerves to and fro is slow, and nobody beside
/// it knows where it goes. The last two are for the roadster, and as many times more as `Form::vigour` says.
const PAST: f64 = 12.0;
const OFF_LINE: f64 = 0.4;
const CHANGE: f64 = 2.5;
const CHANGE_MOVING: f64 = 15.0;
/// With others near, changing one's mind costs so many times more, since the ways are all about equally good then, and it went
/// there and back 7 times a minute.
const CHANGE_NEAR: f64 = 2.0;
/// Going back to where one came from costs so much more, less and less for so many s.
const SWERVE: f64 = 20.0;
const SWERVE_TIME: f64 = 3.0;
/// A way costs so much for each m/s that the car is already too quick for its beginning, less so many m/s: it would run wide.
const TOO_QUICK: f64 = 10.0;
const QUICK_ENOUGH: f64 = 0.5;
/// Getting past counts for a car that is less than so many m ahead.
const NEXT: f64 = 45.0;
/// Whoever is about to be lapped leaves the line to the other one. Each m that it is off the line, over the next s and up to
/// so many m, is worth so many m.
const ASIDE: f64 = 20.0;
const ASIDE_TIME: f64 = 3.0;
const ASIDE_MOST: f64 = 3.5;
/// To change its mind costs it so much more.
const CHANGE_BLUE: f64 = 5.0;
/// Whoever has just been lapped keeps to its way behind them. Leaving it costs so much more, which only not running into
/// somebody is worth. With `PAST = 12.0` (`-12.0` against a leader), `20.0` keeps the same total `-32.0` barrier.
const CHANGE_LAPPED: f64 = 20.0;
/// Whoever lifts to let somebody by says that they will do so for so many s. Otherwise the other one counts on them to go
/// on at full speed, and stays behind.
const LETS_BY: f64 = 2.0;
/// Defending a place is worth so many m, against somebody this close behind in m, while so many m are left until the
/// brakes at least and at most.
const GUARD: f64 = 20.0;
const GUARD_GAP: f64 = 18.0;
const GUARD_ROOM: (f64, f64) = (20.0, 240.0);
/// A dive is worth so many m. It begins at most so many s before the brakes and at the latest so many s after them, with less
/// than so many m from its nose to the other one's tail, and is over once there are so many.
const ATTACK: f64 = 25.0;
const DIVES: (f64, f64) = (2.6, 0.3);
/// It is on the inside so many m before the slowest place, and goes at least so many m forward for each m across.
const THERE: f64 = 50.0;
const DIVES_ACROSS: f64 = 9.0;
const DIVES_OVER: f64 = 9.0;
const DIVES_TOLD: f64 = 2.5;
const DIVES_ON: f64 = 14.0;
/// And once it brakes, so many: whoever isn't there by then comes too late.
const DIVES_LATE: f64 = 5.0;
/// For each m/s at the end.
const SPEED_WORTH: f64 = 1.2;
/// A way into the place of another car costs so much for each step, and more the earlier that is.
const CLASH: f64 = 40.0;
/// The same for a way into the side of a person who races.
const LEANS: f64 = 3.0;
/// And for one into their rear wheel.
const TURNS_ROUND: f64 = 20.0;
/// What is left there between the two, in m, and how long ahead it looks for that, in s.
const QUARTER_GAP: f64 = 0.25;
const QUARTER_SOON: f64 = 0.3;
/// Where a stranger will be is only guessed. That counts in full up to the first of these times, in s, and no more from the
/// second one on.
const CLASH_GUESSED: (f64, f64) = (1.5, 4.0);
/// So many s ahead, `pilot::look` lets a stranger turn in who is ahead. It looks every 0.2 s. That was tried here
/// too, and brought nothing that is clear in the duels.
const TURNS_IN: [f64; 4] = [0.6, 1.2, 1.8, 2.4];
/// What a car that comes across leaves behind it, in m, and for each m/s that the other one is quicker.
const CUT_GAP: f64 = 2.0;
const CUT_TIME: f64 = 0.6;
/// It may go in front of an opponent with so many m from its tail to their nose, and so many more for each m/s that they are
/// quicker.
const DOOR: (f64, f64) = (1.0, 0.6);
/// But only at more than so many m/s. At a start behind a car that stood, they shut each other in until some got stuck.
const DOOR_SPEED: f64 = 30.0;
/// How far ahead a car looks to see if its braking has begun, in s.
const BRAKES_SOON: f64 = 0.5;
/// What it costs for each m/s to have to brake harder than `Form::gentle` for the car that one moves behind.
const HURRY: f64 = 2.0;
/// Behind somebody whose future is a guess, braking so many times as hard as `Form::gentle` costs nothing yet, since
/// `Form::follow` counts on more of the brakes behind them if they are quick. Behind a slow one that is a little too kind.
const HURRY_LATER: f64 = 1.32;

/// So many ways are looked at a tick before the others.
const SHORTLISTED: usize = 4;

/// Each target stands for a part of the road, by shares of the width from right to left, matching `circuit::CORRIDORS`.
pub(super) const PARTS: [(f64, f64); TARGETS] = CORRIDORS;
/// Of `driver::even_out`: the rounds, and so many stations stay as they are at both ends.
const ROUNDS: usize = 6;
const ENDS: usize = 16;
/// Off its way by more than so many m, a car goes on from where it is and where it is heading, and is back after so many s.
/// Below that speed in m/s it needn't, and it heads across by so much for each m at most.
const OFF_WAY: f64 = 1.8;
const BACK_TIME: f64 = 2.0;
const OFF_WAY_SPEED: f64 = 8.0;
const HEADS: f64 = 0.2;
/// So many s pass until the hands have moved.
const HANDS: f64 = 0.15;

/// Where a car goes: an offset at each station.
#[derive(Clone, Debug)]
pub(super) struct Way {
    pub(super) target: usize,
    pub(super) offsets: Vec<f64>,
    /// So many m are left until its move is over, or it is below 0.
    pub(super) left: f64,
    /// The lane on which it defends its place, and the station of the bend that it does so for.
    pub(super) guard: Option<(usize, usize)>,
    /// The target before this one, and the tick in which it changed.
    pub(super) before: Option<(usize, u64)>,
}

impl Way {
    pub(super) fn along(circuit: &Circuit, target: usize) -> Way {
        Way { target, offsets: circuit.targets[target].clone(), left: 0.0, guard: None, before: None }
    }

    /// In place of one that is being worked on.
    fn nowhere() -> Way {
        Way { target: 0, offsets: Vec::new(), left: 0.0, guard: None, before: None }
    }

    /// To go on as before.
    fn go_on(&mut self, book: &Book, own: &Situation, sides: (f64, f64), room: &mut Room) {
        self.renew(book.circuit, own);
        self.begin_at(book.circuit, own);
        // Whoever has gone back isn't where the way was laid any more, and missed the car ahead by some cm again and again.
        if own.speed < STARTS_ANEW && is_held_up(book.circuit, own, self, ROUND_WELL) {
            self.go_round(book.circuit, own, self.target);
        }
        self.keep_beside(book.circuit, own, sides);
        self.guard = if own.is_lapped { None } else { guard(book, own, self) };
        self.even_out(book.circuit, own, sides, room);
    }

    /// Makes this the way from another one to a target.
    pub(super) fn turn(&mut self, circuit: &Circuit, own: &Situation, from: &Way, target: usize) {
        let (count, spacing) = (circuit.count(), circuit.spacing());
        let near = circuit.station(own.distance);
        let speed = own.speed.max(6.0);
        // If a stranger directly ahead on our current way is emergency-braking where there is no bend, execute the
        // chosen evasive lane change immediately instead of waiting `HANDS` + `MOVE_TIMES.0`.
        let evasive = is_evasive(circuit, own, &from.offsets);
        // It begins where the car will be once the hands have moved (or at once on an emergency brake-check).
        let lag = if evasive { 1 } else { (HANDS * speed / spacing) as usize + 1 };
        let middle = (near + (speed / spacing) as usize) % count;
        let to = &circuit.targets[target];
        let across = (to[middle] - from.offsets[middle]).abs();
        let push = if evasive { 4.0 * MOVE_PUSH } else { MOVE_PUSH };
        let least = (5.8 * across / (push * circuit.form.vigour)).sqrt();
        let min_time = if evasive { 0.45 } else { MOVE_TIMES.0 };
        let time = clamp(least, min_time, MOVE_TIMES.1);
        self.offsets.copy_from_slice(&from.offsets);
        if is_held_up(circuit, own, from, ROUND) {
            self.go_round(circuit, own, target);
            (self.target, self.guard) = (target, from.guard);
            self.before = Some((from.target, own.tick));
            return;
        }
        let mut length = (speed * time).max(STEEPEST * across);
        if target == DIVE {
            // Whoever goes for the inside has to be there before the bend, and is slower by then.
            if let Some((_, ahead)) = circuit.entry(near) {
                let room = (ahead.saturating_sub(lag) as f64 * spacing - THERE).max(DIVES_ACROSS * across);
                length = length.min(room);
            }
        }
        for k in lag..count * 3 / 4 {
            let i = (near + k) % count;
            let share = ((k - lag) as f64 * spacing / length).min(1.0);
            self.offsets[i] += share * share * (3.0 - 2.0 * share) * (to[i] - self.offsets[i]);
        }
        (self.target, self.left, self.guard) = (target, length, from.guard);
        self.before = Some((from.target, own.tick));
    }

    /// Right behind a car that stands, this becomes the way from where the car is to a target, at once and tightly.
    fn go_round(&mut self, circuit: &Circuit, own: &Situation, target: usize) {
        let (count, spacing) = (circuit.count(), circuit.spacing());
        let near = circuit.station(own.distance);
        let to = &circuit.targets[target];
        let across = (to[(near + (TIGHTEST / spacing) as usize) % count] - own.offset).abs();
        let least = (5.8 * across / (MOVE_PUSH * circuit.form.vigour)).sqrt();
        let length = (own.speed * least).max((6.0 * TIGHTEST * across).sqrt()).max(spacing);
        for k in 0..ENDS {
            self.offsets[(near + count - k - 1) % count] = own.offset;
        }
        for k in 0..(length / spacing) as usize + 1 {
            let i = (near + k) % count;
            let share = (k as f64 * spacing / length).min(1.0);
            self.offsets[i] = own.offset + share * share * (3.0 - 2.0 * share) * (to[i] - own.offset);
        }
        for k in (length / spacing) as usize + 1..count * 3 / 4 {
            let i = (near + k) % count;
            self.offsets[i] = to[i];
        }
        self.left = length;
    }

    /// Half a lap ahead, what is left of earlier ways makes room for the target. Otherwise the car would come to a place
    /// where it changed its mind a lap ago. The stretch is longer than what a car drives between two decisions.
    fn renew(&mut self, circuit: &Circuit, own: &Situation) {
        let count = circuit.count();
        let half = circuit.station(own.distance) + count / 2;
        for k in 0..(RENEWS / circuit.spacing()) as usize + 1 {
            let i = (half + k) % count;
            self.offsets[i] = circuit.targets[self.target][i];
        }
    }

    /// A car that is off its way goes on from where it is and where it is heading, and not from where it should be: it had
    /// slid 5 m wide, planned as if it hadn't, and hit the wall. Only with others near and not on the line, since practice has
    /// found the speeds there with the car a little beside it.
    fn begin_at(&mut self, circuit: &Circuit, own: &Situation) {
        let (count, spacing) = (circuit.count(), circuit.spacing());
        let near = circuit.station(own.distance);
        let is_on_line = self.target == 0 && self.left <= 0.0;
        let is_off = (own.offset - self.offsets[near]).abs() > OFF_WAY;
        if own.rivals.is_empty() || is_on_line || !is_off || own.speed < OFF_WAY_SPEED {
            return;
        }
        let lag = (HANDS * own.speed / spacing) as usize + 1;
        // It never means to get further off the road than it is already. Otherwise the way had a kink where the road's edge
        // stopped it, and a car that slid wide braked hard for that.
        let (right, left) = circuit.room((near + lag) % count);
        let heads = clamp(own.aside / own.speed, -HEADS, HEADS) * spacing;
        let slope = clamp(heads, (right - own.offset).min(0.0) / lag as f64, (left - own.offset).max(0.0) / lag as f64);
        let length = (BACK_TIME * own.speed / spacing) as usize + 1;
        let end = own.offset + slope * lag as f64;
        let first_idx = (near + lag) % count;
        let next_idx = (near + lag + 1) % count;
        let off = end - self.offsets[first_idx];
        let way_slope = self.offsets[next_idx] - self.offsets[first_idx];
        let d_slope = clamp(slope - way_slope, -HEADS * spacing, HEADS * spacing);
        for k in 0..ENDS + lag {
            self.offsets[(near + count + k - ENDS) % count] = own.offset + slope * (k as f64 - ENDS as f64);
        }
        for k in 0..length {
            let i = (near + lag + k) % count;
            let share = k as f64 / length as f64;
            let (right, left) = circuit.room(i);
            let one_minus = 1.0 - share;
            // Cubic Hermite blend matches both position (`off`) and slope (`d_slope`) at `near + lag`, preventing
            // the C1 curvature kink that otherwise triggered `brake 1.0` on flat straights.
            let hermite = off * (1.0 - share * share * (3.0 - 2.0 * share))
                + (d_slope * length as f64) * share * one_minus * one_minus;
            let there = self.offsets[i] + hermite;
            self.offsets[i] = clamp(there, right.min(own.offset), left.max(own.offset));
        }
        self.left = self.left.max((lag + length) as f64 * spacing);
    }

    /// Makes the way bend as evenly as its part of the road and the others allow, as long as it moves or somebody is beside
    /// it. A change of lane with a fixed shape costs speed in every bend.
    pub(super) fn even_out(&mut self, circuit: &Circuit, own: &Situation, (low, high): (f64, f64), room: &mut Room) {
        let is_beside = low != f64::MIN || high != f64::MAX;
        // Whoever closes the inside has to be there before the other one, and not at the end of a gentle bend. Whoever is lapped
        // makes all the room that it can. An even way also turns out too gently for whoever is suddenly in the way.
        let is_guard = self.target == DIVE || self.guard.is_some_and(|(lane, _)| lane == self.target);
        if is_guard || own.is_lapped || self.left <= 0.0 && !is_beside || is_blocked(circuit, own) {
            return;
        }
        let (count, spacing) = (circuit.count(), circuit.spacing());
        let speed = own.speed.max(8.0);
        let until = (SIDE_TIME * speed / spacing) as usize;
        let free = (FREE_TIME * speed / spacing) as usize + 1;
        let moves = (self.left.max(0.0) / spacing) as usize;
        let length = if is_beside { moves.max(until + free) } else { moves };
        let fixed = ENDS + (HANDS * speed / spacing) as usize + 1;
        // So much more, for the way to end where the target is.
        let all = fixed + length + 24 + ENDS;
        if all > count / 2 {
            return;
        }
        let first = (circuit.station(own.distance) + count - ENDS) % count;
        // Once ahead beside a lone racing person on exit, track their predicted trajectory `rival.after(t).1` station
        // by station so our car unwinds smoothly in parallel formation instead of staying pinned at the apex for 2 s.
        // Never activate when another car also constrains our sides (3-wide or multi-car battles).
        let unwound_rival = if is_beside {
            unwound_beside(circuit, own)
        } else {
            None
        };
        let unwinds = unwound_rival.is_some();
        // Scale ramp time by lateral shift for moving side-by-side cars so high-speed clamping never introduces a
        // curvature kink on flat straights, but keep full 0.75 s evasive responsiveness around hazards (wrong-way,
        // standing, sliding, or returning cars).
        let has_hazard = own.rivals.iter().any(|rival| {
            rival.gap > -circuit.form.length
                && rival.gap < 120.0
                && (rival.speed < CRAWLS || rival.wide > 0.0 || (rival.future.is_guess && !rival.is_racing_guess()))
        });
        let shift = [
            if low != f64::MIN && low > own.offset { low - own.offset } else { 0.0 },
            if high != f64::MAX && high < own.offset { own.offset - high } else { 0.0 },
        ]
        .into_iter()
        .fold(0.0_f64, f64::max);
        let needs_ramp = shift > 0.8;
        let ramp_time = if has_hazard {
            0.75
        } else {
            clamp((5.8 * shift / (MOVE_PUSH * circuit.form.vigour)).sqrt(), 0.75, MOVE_TIMES.1)
        };
        let ramp = ((ramp_time * speed / spacing) as usize).max(1);
        room.offsets.clear();
        room.rooms.clear();
        for k in 0..all {
            let i = (first + k) % count;
            let (right, left) = circuit.room(i);
            let (from, to) = circuit.part(self.target, i);
            let part = if unwinds { (right, left) } else { (blend(right, left, from), blend(right, left, to)) };
            room.offsets.push(self.offsets[i]);
            let step_k = k.saturating_sub(ENDS);
            let r_s = if step_k < ramp {
                let s = step_k as f64 / ramp as f64;
                s * s * (3.0 - 2.0 * s)
            } else {
                1.0
            };
            let (mut step_low, mut step_high) = (low, high);
            if let Some(rival) = unwound_rival {
                let t = step_k as f64 * spacing / speed;
                let its_off = rival.after(t).1;
                let pad = circuit.form.width + 0.35;
                if rival.offset > own.offset {
                    step_high = clamp(its_off - pad, right, left);
                } else {
                    step_low = clamp(its_off + pad, right, left);
                }
            }
            let low_k = if needs_ramp && step_low != f64::MIN && step_low > own.offset {
                blend(own.offset, step_low, r_s)
            } else {
                step_low
            };
            let high_k = if needs_ramp && step_high != f64::MAX && step_high < own.offset {
                blend(own.offset, step_high, r_s)
            } else {
                step_high
            };
            room.rooms.push(if !is_beside || k < ENDS || k > ENDS + until {
                part
            } else if low_k > high_k {
                // With others on both sides, the middle between them.
                let middle = clamp(0.5 * (low_k + high_k), right, left);
                (middle, middle)
            } else {
                let (low_k, high_k) = (clamp(low_k, right, left), clamp(high_k, right, left));
                (clamp(part.0, low_k, high_k), clamp(part.1, low_k, high_k))
            });
        }
        driver::even_out(&circuit.course, first, &room.rooms, &mut room.offsets, &mut room.points, fixed, ROUNDS);
        for (k, offset) in room.offsets.iter().enumerate().skip(ENDS) {
            self.offsets[(first + k) % count] = *offset;
        }
    }

    /// Keeps to the side of those who are beside the car.
    fn keep_beside(&mut self, circuit: &Circuit, own: &Situation, (low, high): (f64, f64)) {
        if low == f64::MIN && high == f64::MAX {
            return;
        }
        let (count, spacing) = (circuit.count(), circuit.spacing());
        let near = circuit.station(own.distance);
        let speed = own.speed.max(8.0);
        let (until, free) = ((SIDE_TIME * speed / spacing) as usize, (FREE_TIME * speed / spacing) as usize + 1);
        let has_hazard = own.rivals.iter().any(|rival| {
            rival.gap > -circuit.form.length
                && rival.gap < 120.0
                && (rival.speed < CRAWLS || rival.wide > 0.0 || (rival.future.is_guess && !rival.is_racing_guess()))
        });
        let shift = [
            if low != f64::MIN && low > own.offset { low - own.offset } else { 0.0 },
            if high != f64::MAX && high < own.offset { own.offset - high } else { 0.0 },
        ]
        .into_iter()
        .fold(0.0_f64, f64::max);
        let needs_ramp = shift > 0.8;
        let ramp_time = if has_hazard {
            0.75
        } else {
            clamp((5.8 * shift / (MOVE_PUSH * circuit.form.vigour)).sqrt(), 0.75, MOVE_TIMES.1)
        };
        let ramp = ((ramp_time * speed / spacing) as usize).max(1);
        let unwound_rival = unwound_beside(circuit, own);
        for k in 0..until + free {
            let i = (near + k) % count;
            let (right, left) = circuit.room(i);
            let (step_low, step_high) = if let Some(rival) = unwound_rival {
                let t = k as f64 * spacing / speed;
                let its_off = rival.after(t).1;
                let pad = circuit.form.width + 0.35;
                if rival.offset > own.offset {
                    (low, clamp(its_off - pad, right, left))
                } else {
                    (clamp(its_off + pad, right, left), high)
                }
            } else {
                (low, high)
            };
            // The road's edges come first, and with others on both sides the middle between them.
            let kept = if step_low > step_high {
                0.5 * (step_low + step_high)
            } else if unwound_rival.is_some() {
                // Unwind toward the racing line while staying strictly on our side of the rival.
                clamp(circuit.targets[0][i], step_low, step_high)
            } else {
                clamp(self.offsets[i], step_low, step_high)
            };
            let target = clamp(kept, right, left);
            let share = (k.saturating_sub(until)) as f64 / free as f64;
            let mut held = 1.0 - share * share * (3.0 - 2.0 * share);
            // If `sides` asks for a large shift (e.g. pulling down to the inside kerb before turn-in), ramp it in
            // smoothly instead of putting a vertical kink right under the front wheels.
            if needs_ramp && k < ramp {
                let s = k as f64 / ramp as f64;
                held *= s * s * (3.0 - 2.0 * s);
            }
            self.offsets[i] += held * (target - self.offsets[i]);
        }
    }
}

/// Whether a car that stands not far ahead is in the way, with so much `room` in m between the sides.
fn is_held_up(circuit: &Circuit, own: &Situation, way: &Way, room: f64) -> bool {
    let error = own.offset - way.offsets[circuit.station(own.distance)];
    own.rivals.iter().any(|rival| {
        let is_ahead = rival.stands && rival.gap > 0.0 && rival.gap < NEXT;
        is_ahead && !rival.is_passed(circuit, &way.offsets, own.distance, error, room)
    })
}

/// The offsets that the cars beside this one leave it, and those ahead for which it could no longer brake. `way` is where it
/// goes.
pub(super) fn sides(circuit: &Circuit, own: &Situation, way: &Way) -> (f64, f64) {
    let (right, left) = circuit.room(circuit.station(own.distance));
    let Form { length, width, .. } = circuit.form;
    let (mut low, mut high) = (f64::MIN, f64::MAX);
    // Whoever has to get round somebody who stands, crawls or comes the wrong way needs the whole road.
    let is_open = own.rivals.iter().any(|rival| rival.gap > 0.0 && rival.speed < CRAWLS);
    for rival in own.rivals {
        if rival.waits_behind(length) {
            continue;
        }
        if rival.is_fought() {
            // Nobody makes room for a person who races, or waits with turning in until they are past. But as long as they are
            // the one ahead, nobody turns into their rear wheel. Whoever dives is on the inside already, and stays there.
            let aside = rival.offset - own.offset;
            if way.target != DIVE && rival.gap > LEADS && rival.gap < length + 0.5 && aside.abs() > 0.7 * width {
                let its = rival.offset + rival.aside * QUARTER_SOON;
                if aside > 0.0 {
                    high = high.min((its - width - QUARTER_GAP).clamp(right, left));
                } else {
                    low = low.max((its + width + QUARTER_GAP).clamp(right, left));
                }
            }
            continue;
        }
        let is_racing_guess = rival.is_racing_guess();
        let half = 0.5 * width
            + match rival.future.is_guess {
                true if is_racing_guess => 0.30,
                true if rival.gap > 0.0 => SIDE_GAP_AHEAD,
                true => SIDE_GAP_GUESSED,
                false => SIDE_GAP,
            };
        let aside = rival.offset - own.offset;
        let soon = rival.gap + (rival.speed - own.speed) * SOON;
        // Nobody goes behind an opponent on another lane for whom they could no longer brake. They did so when a third car
        // closed their own lane, and hit the other one at up to 9 m/s. Going away from it stays free, and so does leaving its
        // lane. In a bend, whoever follows on the same way is somewhere else across the track, but not on another lane.
        let lane = width + LANE;
        let own_place = way.offsets[circuit.station(own.distance + rival.gap)];
        let is_aside = aside.abs() > lane && (rival.offset - own_place).abs() > lane;
        let is_rival = !rival.future.is_guess && !rival.makes_way;
        if is_aside && !is_open && is_rival && rival.is_too_near(&circuit.form, own.speed) {
            let kept = width + SIDE_GAP;
            if aside > 0.0 {
                high = high.min((rival.offset - kept).max(own.offset));
            } else {
                low = low.max((rival.offset + kept).min(own.offset));
            }
        }
        let is_beside = rival.gap.abs().min(soon.abs()) < length + 1.0 || rival.gap * soon < 0.0;
        // A stranger who is ahead may turn in at any time, so it never comes nearer to them, and doesn't cross over behind
        // them any more. It has to be free to get out of the way of one who comes towards it.
        let soon_slow = rival.after(1.0).2;
        let may_stop = rival.future.is_guess && rival.brakes_hard(0.0) && soon_slow < BRAKES_FOR_NO_BEND * rival.future.bend;
        let its_speed = if may_stop { soon_slow.min(rival.speed) } else { rival.speed };
        let is_near = rival.gap - length < KEEPS_ITS_SIDE * (own.speed - its_speed);
        let is_soon_beside = is_near && aside.abs() > width && !is_wrong_way(rival.speed);
        let keeps_away = rival.future.is_guess && !is_racing_guess && rival.gap > 0.0 && (is_beside || is_soon_beside);
        if !(is_beside || keeps_away) || aside.abs() < 0.7 * width {
            continue;
        }
        if keeps_away {
            (low, high) = if aside > 0.0 { (low, high.min(own.offset.max(right))) } else { (low.max(own.offset.min(left)), high) };
        }
        if !is_beside {
            continue;
        }
        // A stranger who comes nearer doesn't look, so it makes room for where they will be.
        // Beside a racing person, react to their actual current lateral velocity rather than their unreactive
        // predicted racing line across our nose, and hug our inside edge cleanly entering a bend.
        let comes = if is_racing_guess {
            rival.aside * 0.45
        } else if rival.future.is_guess {
            rival.drift(SOON)
        } else {
            0.0
        };
        let comes = if aside > 0.0 { clamp(comes, -aside, 0.0) } else { clamp(comes, 0.0, -aside) };
        let middle = own.offset + 0.5 * (aside + comes);
        let inside_cap = if is_racing_guess && rival.gap.abs() < length + 1.0 {
            let look_at = own.distance + (own.speed * 1.4).min(55.0);
            let apex_off = circuit.targets[0][circuit.station(look_at)];
            if circuit.bend_at(look_at) <= 0.004 {
                None
            } else if aside > 0.0 && apex_off < own.offset - 1.0 {
                Some((f64::MIN, right.min(left - half)))
            } else if aside < 0.0 && apex_off > own.offset + 1.0 {
                Some((left.max(right + half), f64::MAX))
            } else {
                None
            }
        } else {
            None
        };
        // Nobody is pushed off the road. Once ahead of a racing person on exit, unwind right up to `width + 0.35`
        // from where they are moving rather than staying pinned half a track away.
        if aside > 0.0 {
            let mut bound = if is_racing_guess && rival.gap < -0.5 {
                let its = rival.offset + rival.aside.max(0.0) * 0.4;
                (its - width - 0.35).clamp(right, left)
            } else {
                middle.min(left - half).max(right + half) - half
            };
            if let Some((_, cap)) = inside_cap {
                bound = bound.min(cap);
            }
            high = high.min(bound);
        } else {
            let mut bound = if is_racing_guess && rival.gap < -0.5 {
                let its = rival.offset + rival.aside.min(0.0) * 0.4;
                (its + width + 0.35).clamp(right, left)
            } else {
                middle.max(right + half).min(left - half) + half
            };
            if let Some((cap, _)) = inside_cap {
                bound = bound.max(cap);
            }
            low = low.max(bound);
        }
    }
    (low, high)
}

/// How to defend, before a braking bend with somebody close behind: on the way that keeps to its inside. It is chosen once for
/// each bend, and kept until there.
pub(super) fn guard(book: &Book, own: &Situation, way: &Way) -> Option<(usize, usize)> {
    let circuit = book.circuit;
    let (count, near) = (circuit.count(), circuit.station(own.distance));
    let length = circuit.form.length;
    if let Some((lane, bend)) = way.guard {
        if (bend + count - near) % count < count / 2 {
            return Some((lane, bend));
        }
    }
    // Opponents don't do that to each other: a train of cars that all defend is slow, and whoever is ahead of it gets away.
    let is_chased = own.rivals.iter().any(|rival| {
        rival.is_fought() && rival.gap < -(length + 0.5) && rival.gap > -GUARD_GAP && rival.speed > own.speed - 1.0 && !rival.laps
    });
    let is_beside = own.rivals.iter().any(|rival| rival.gap.abs() < length + 0.5);
    if !is_chased || is_beside {
        return None;
    }
    let (entry, ahead) = circuit.entry(near)?;
    let brakes = ahead as f64 - (entry.apex - entry.brakes) as f64;
    let room = brakes * circuit.spacing();
    (room > GUARD_ROOM.0 && room < GUARD_ROOM.1).then_some((DIVE, entry.apex % count))
}

/// Whether it goes for the inside of the next braking bend, past somebody close ahead. That is decided before the brakes, and
/// then it goes through with it up to the slowest place, as long as they are anywhere near.
fn dives(circuit: &Circuit, own: &Situation, way: &Way) -> bool {
    let near = circuit.station(own.distance);
    let Some((entry, ahead)) = circuit.entry(near) else { return false };
    let room = (ahead as f64 - (entry.apex - entry.brakes) as f64) * circuit.spacing();
    let is_on = way.target == DIVE;
    if room > DIVES.0 * own.speed || !is_on && room < -DIVES.1 * own.speed {
        return false;
    }
    let Form { length, width, .. } = circuit.form;
    own.rivals.iter().any(|rival| {
        // At opponents only from close by: when all of a train dived, they held each other up in the bend.
        let over = if rival.is_fought() { DIVES_OVER } else { DIVES_TOLD };
        let (least, most) = if is_on { (-length, length + if room > 0.0 { DIVES_ON } else { DIVES_LATE }) } else { (0.2 * length, length + over) };
        if rival.laps || rival.stands || rival.speed < CRAWLS || rival.gap < least || rival.gap > most {
            return false;
        }
        // The inside is still open where they begin to brake. A person may close it all the same, and gets hit then.
        let time = clamp(room.max(0.0) / own.speed.max(CRAWLS) + 0.4, 0.0, 2.0);
        let (its, its_offset, _) = rival.after(time);
        let there = circuit.targets[DIVE][circuit.station(own.distance + its)];
        let open = if rival.future.is_guess { 0.45 } else { 1.0 } * width;
        is_on || (its_offset - there).abs() > open
    })
}

/// How far a target is off the line on the way ahead, in m.
fn aside(circuit: &Circuit, own: &Situation, target: usize) -> f64 {
    let (count, near) = (circuit.count(), circuit.station(own.distance));
    let ahead = (ASIDE_TIME * own.speed.max(10.0) / circuit.spacing()) as usize + 1;
    let off = |i: usize| (circuit.targets[target][i] - circuit.targets[0][i]).abs().min(ASIDE_MOST);
    (0..ahead).map(|k| off((near + k) % count)).sum::<f64>() / ahead as f64
}

/// All that a driver decides by.
pub(super) struct Situation<'a> {
    pub(super) tick: u64,
    pub(super) distance: f64,
    pub(super) offset: f64,
    pub(super) speed: f64,
    /// How fast it moves to the left across the track in m/s.
    pub(super) aside: f64,
    /// From 0 on.
    pub(super) gear: usize,
    /// The share of the drag that it feels.
    pub(super) air: f64,
    /// Of the grip that practice has found.
    pub(super) share: f64,
    pub(super) rivals: &'a [Rival<'a>],
    /// It is about to be lapped.
    pub(super) is_lapped: bool,
    /// It is off the throttle to let somebody by.
    pub(super) lets_by: bool,
}

/// What a tow behind a car of this width takes off the drag, by its most: `behind` m from nose to tail, and `aside` m to
/// the side.
fn tow(behind: f64, aside: f64, width: f64) -> f64 {
    if !(-1.0..40.0).contains(&behind) {
        return 0.0;
    }
    (1.0 - behind.max(0.0) / 40.0) * clamp(1.5 - aside / width, 0.0, 1.0)
}

/// Whether somebody ahead stands, comes the wrong way or brakes hard.
fn is_blocked(circuit: &Circuit, own: &Situation) -> bool {
    own.rivals.iter().any(|rival| {
        let brakes = rival.gap > 0.0 && rival.future.is_guess && rival.brakes_hard(0.0);
        rival.gap > -circuit.form.length && (rival.speed < CRAWLS || brakes)
    })
}

/// Room for `Way::even_out`, which is called too often to ask for memory.
#[derive(Debug)]
pub(super) struct Room {
    pub(super) offsets: Vec<f64>,
    pub(super) rooms: Vec<(f64, f64)>,
    pub(super) points: Vec<Vec3>,
}

/// Room for what one look at a way needs. All drivers share it, one after the other.
#[derive(Debug)]
pub(super) struct Desk {
    points: Vec<Vec3>,
    bends: Vec<f64>,
    spots: Vec<Spot>,
    speeds: Vec<f64>,
    room: Room,
    /// What `Rival::after` says of each other car for the times of `judge`, which are the same for all ways.
    others: Vec<[(f64, f64, f64); STEPS + 1]>,
    /// The way that is looked at, and the best one of the others.
    tried: Way,
    best: Way,
    /// What each target was worth in the last choice, and `None` for those that weren't looked at. Only for `Reason`.
    pub(super) scores: [Option<f64>; WAYS],
}

impl Desk {
    pub(super) fn new(circuit: &Circuit) -> Desk {
        let most = (WINDOW.1 / circuit.spacing()) as usize + 20;
        let half = circuit.count() / 2;
        let room = Room {
            offsets: Vec::with_capacity(half),
            rooms: Vec::with_capacity(half),
            points: Vec::with_capacity(half),
        };
        Desk {
            points: Vec::with_capacity(most),
            bends: Vec::with_capacity(most),
            spots: Vec::with_capacity(most),
            speeds: Vec::with_capacity(most),
            room,
            others: Vec::with_capacity(MOST_CARS),
            tried: Way::along(circuit, 0),
            best: Way::along(circuit, 0),
            scores: [None; WAYS],
        }
    }

    /// Lays the way from `BEHIND` stations before the car on, and works out its speeds.
    fn lay(&mut self, book: &Book, own: &Situation, way: &Way, air: f64) {
        let ahead = (clamp(WINDOW_TIME * own.speed, WINDOW.0, WINDOW.1) / book.circuit.spacing()) as usize + 2;
        let Book { circuit, limits, lap, caps } = book;
        let count = circuit.count();
        let first = circuit.station(own.distance) + count - BEHIND - 3;
        self.points.clear();
        self.bends.clear();
        self.spots.clear();
        for k in 0..ahead + BEHIND + 6 {
            let i = (first + k) % count;
            self.points.push(circuit.point(i, way.offsets[i]));
        }
        let points = &self.points;
        for k in 1..points.len() - 1 {
            self.bends.push(bend(points[k - 1], points[k], points[k + 1]));
        }
        let careful = own.rivals.iter().any(|rival| rival.gap > -circuit.form.length && rival.speed < CRAWLS);
        for k in 0..ahead + BEHIND {
            let i = (first + 3 + k) % count;
            let (here, next) = (points[k + 3], points[k + 4]);
            let spacing = vec3(next.x - here.x, next.y - here.y, 0.0).length().max(0.1);
            let raw = &self.bends[k..k + 5];
            let bend = (raw[0] + 2.0 * raw[1] + 3.0 * raw[2] + 2.0 * raw[3] + raw[4]) / 9.0;
            let grip = circuit.grip(i, way.offsets[i], own.share, careful);
            self.spots.push(Spot { spacing, bend, slope: lap.marks[i].slope, grip });
        }
        let last = (first + 3 + ahead + BEHIND - 1) % count;
        let entry = Entry { speed: own.speed, gear: own.gear, air };
        window(limits, &self.spots[BEHIND..], &entry, caps[way.target][last], &mut self.speeds);
    }

    /// Drives along the way in thought, behind and beside the others. It gives what the way is worth in m.
    /// `is_kept` is for the way that it is on already.
    fn judge(&self, book: &Book, own: &Situation, way: &Way, is_kept: bool) -> (f64, Future) {
        let Book { circuit, limits, .. } = book;
        let form = circuit.form;
        let Form { length, width, .. } = form;
        let (count, spacing) = (circuit.count(), circuit.spacing());
        let near = circuit.station(own.distance);
        let is_moving = way.left > 0.0;
        let mut future = Future { is_moving, ..Future::standing(own.tick, own.offset) };
        let (mut made, mut speed, mut cost) = (0.0, own.speed, 0.0);
        let rolling = limits.at(0.0).resistance;
        // Once the braking has begun, nobody changes sides because of an opponent behind, and that goes for turning back too.
        let soon = ((own.speed * BRAKES_SOON / spacing) as usize).min(self.speeds.len() - 1);
        let brakes = self.speeds[soon] < own.speed - form.gentle * BRAKES_SOON;
        // Before that, one that has only begun to move there doesn't keep it yet.
        let is_there = !is_moving || (own.offset - circuit.targets[way.target][near]).abs() < width;
        let is_kept = is_kept && (is_there || brakes);
        // Track which side (-1.0 right, +1.0 left, 0.0 none) this way has cleanly earned right of way on beside each
        // racing person. Only grant it if this target actually keeps to that side rather than cutting across the rival.
        let mut earned_side = [0.0_f64; MOST_CARS];
        for (idx, rival) in own.rivals.iter().enumerate() {
            if rival.is_racing_guess() && rival.gap.abs() < length && (own.offset - rival.offset).abs() > 0.85 * width {
                let side = (own.offset - rival.offset).signum();
                let keeps_side = (side < 0.0 && way.target != 0 && way.target != 4 && way.target != 5)
                    || (side > 0.0 && way.target != 0 && way.target != 1 && way.target != 2);
                if keeps_side {
                    earned_side[idx] = side;
                }
            }
        }
        for step in 1..STEPS + 1 {
            // All are compared where they are as the step begins.
            let time = (step - 1) as f64 * STEP;
            let past = made / spacing;
            let k = (past as usize).min(self.speeds.len() - 2);
            let planned = blend(self.speeds[k], self.speeds[k + 1], clamp(past - k as f64, 0.0, 1.0));
            let stretch = self.spots[k + BEHIND].spacing / spacing;
            let station = (near + past as usize) % count;
            let offset = way.offsets[station];
            let (right, left) = circuit.room(station);
            let mut towed: f64 = 0.0;
            for other in &self.others {
                let (its, its_offset, _) = other[step - 1];
                towed = towed.max(tow(its - made - length, (its_offset - offset).abs(), width));
            }
            // Whoever was held up can't be back at the plan's speed at once.
            let row = limits.at(speed);
            let gear = limits.gear_at(speed);
            let resistance = rolling + (row.resistance - rolling) * (1.0 - sim::TOW * towed);
            let mass = limits.gears.get(gear).map_or(limits.mass, |gear| gear.mass);
            let push = (limits.forces(gear, speed).0 / mass).min(row.push) - resistance;
            let mut wanted = planned.min(speed + push.max(0.0) * STEP);
            // What is left of the speed if it brakes for others without any hurry.
            let gentle = |is_guess: bool| speed - if is_guess { HURRY_LATER } else { 1.0 } * form.gentle * STEP;
            // The same distances as `pilot::look` keeps.
            let mut lost = None;
            let can_pass = circuit.can_pass(own.distance + made);
            let mut most_behind = |rival: &Rival, gap: f64, its_speed: f64| {
                if rival.is_fought() {
                    let lost = *lost.get_or_insert_with(|| circuit.brakes_lose(own.distance + made, speed));
                    return rival.most_behind_fought(&form, lost, speed, time, made);
                }
                if rival.is_racing_guess() && can_pass {
                    let lost = *lost.get_or_insert_with(|| circuit.brakes_lose(own.distance + made, speed));
                    let bends_pad = 0.2 * circuit.turn_takes(own.distance + made, speed) * speed;
                    return rival.most_behind_racing(&form, lost, bends_pad, speed, time, made);
                }
                if rival.future.is_guess {
                    return form.follow(gap, its_speed, speed, true);
                }
                let lost = *lost.get_or_insert_with(|| circuit.brakes_lose(own.distance + made, speed));
                rival.most_behind_told(&form, lost, speed, time, made)
            };
            for (idx, (rival, other)) in own.rivals.iter().zip(&self.others).enumerate() {
                let (its, mut its_offset, its_speed) = other[step - 1];
                let gap = its - made;
                if rival.is_fought() {
                    let aside = (its_offset - offset).abs();
                    if aside > width - 0.1 {
                        continue;
                    }
                    let prev_gap = if step >= 2 { other[step - 2].0 - future.way[step - 2] } else { rival.gap };
                    if prev_gap > 0.7 * length {
                        wanted = wanted.min(most_behind(rival, gap, its_speed));
                    } else if gap.abs() < length {
                        // Into their side. They may give way, so that costs little, and less the later it is.
                        cost += if gap > LEADS { TURNS_ROUND } else { LEANS } * (1.0 - time / (STEPS as f64 * STEP));
                    }
                    continue;
                }
                if rival.stands && rival.is_passed(circuit, &way.offsets, own.distance, 0.0, ROUND) {
                    continue;
                }
                if rival.waits_behind(length) {
                    continue;
                }
                let racing_guess = rival.is_racing_guess();
                let cut_dir = (offset - its_offset).signum();
                let straight_cut = racing_guess
                    && circuit.bend_at(own.distance + rival.gap) < 0.002
                    && (cut_dir * rival.aside > 1.2
                        || (rival.future.steady.is_none() && cut_dir * rival.drift(1.0) > 1.2));
                // Only earn right of way on a target that actually runs beside the rival here (not when transitioning
                // onto a line they already occupy, or when they are actively cutting across on a straight).
                let target_off = circuit.targets[way.target][station];
                if racing_guess
                    && !straight_cut
                    && earned_side[idx] == 0.0
                    && gap > 0.5 * length
                    && (its_offset - offset).abs() > width + 0.25
                    && (its_offset - target_off).abs() > width + 0.25
                {
                    earned_side[idx] = (offset - its_offset).signum();
                }
                let apart = if rival.future.is_guess && !racing_guess {
                    if is_moving || rival.future.is_moving { 0.8 } else { 0.5 }
                } else if is_moving || rival.future.is_moving {
                    APART_MOVING
                } else {
                    APART
                };
                // When we have earned right of way on a side beside a racing person and there is room for both cars on
                // the track, model a fair rival leaving a car's width on our earned side rather than turning through us,
                // including right after we clear their nose at the apex so completing the pass isn't penalised as a cut.
                let has_right = racing_guess && earned_side[idx] != 0.0 && (left - right) >= 2.0 * width + 0.6;
                let right_ahead = if speed > its_speed + 1.5 { length + 3.0 } else { length + 1.5 };
                if has_right && gap < right_ahead && gap > -(length + 6.0) {
                    let room_for_both = width + apart + 0.05;
                    let side = earned_side[idx];
                    if side < 0.0 && offset + width + 0.30 <= left {
                        its_offset = its_offset.max((offset + room_for_both).min(left));
                    } else if side > 0.0 && offset - width - 0.30 >= right {
                        its_offset = its_offset.min((offset - room_for_both).max(right));
                    }
                }
                let aside = (its_offset - offset).abs();
                if aside > width + apart + rival.wide {
                    if has_right {
                        continue;
                    }
                    // For a racing person, the step loop itself already simulates our real braked trajectory every 0.2 s;
                    // projecting forward at unbraked `speed * soon` for 2.4 s hallucinated crashes 55 m before corners.
                    if racing_guess {
                        let is_behind = gap > 0.6 * length && gap < 26.0;
                        if is_behind && rival.shuts(time, offset, width) && (its_offset - offset).abs() < width + 1.2 {
                            wanted = wanted.min(most_behind(rival, gap, its_speed));
                        } else if straight_cut && gap > 0.6 * length && gap < 45.0 {
                            let cuts_in = [0.6, 1.2, 1.8].iter().any(|&soon| {
                                let (its, its_off, _) = rival.after(time + soon);
                                let there = made + speed * soon;
                                let off = way.offsets[(near + (there / spacing) as usize) % count];
                                its - there > 0.6 * length && (its_off - off).abs() < width + 0.2
                            });
                            if cuts_in {
                                wanted = wanted.min(form.follow(gap, its_speed, speed, true));
                            }
                        }
                        continue;
                    }
                    // `pilot::look` will brake for a stranger who turns in, so there is no way past them here. It begins with
                    // that before it is there, and those behind it have to know.
                    let is_close = !is_wrong_way(rival.speed) && gap < close_guessed(length, speed, rival.speed);
                    let turns_in = |&soon: &f64| {
                        let (its, its_offset, _) = rival.after(time + soon);
                        let there = made + speed * soon;
                        let offset = way.offsets[(near + (there / spacing) as usize) % count];
                        (is_close && soon < TURNS_IN_GUESSED && its - there < length + 10.0
                            || is_near(length, its - there, speed, rival.speed))
                            && (its_offset - offset).abs() < width + 0.2 + rival.wide
                    };
                    let is_behind = rival.future.is_guess && gap > 0.6 * length;
                    if is_behind && (TURNS_IN.iter().any(turns_in) || rival.shuts(time, offset, width)) {
                        wanted = wanted.min(form.follow(gap, its_speed, speed, true));
                    }
                    continue;
                }
                // An opponent (or racing person) behind has to look out for itself, so we hold our own line and
                // defending lane instead of jumping out of their way for free.
                // So does one who isn't beside it yet when it closes the door.
                let closes = own.speed > DOOR_SPEED && rival.gap < -(length + DOOR.0 + DOOR.1 * (rival.speed - own.speed).max(0.0));
                let looks_out = (is_kept || closes) && !rival.future.is_guess && !rival.laps && rival.gap < -0.6 * length;
                // Compare against this way at the rival's station, not our own offset far back around a bend.
                // Never treat a wrong-way or standing car as `same_lane`, otherwise head-on steps skip `CLASH`.
                let own_at_rival = way.offsets[circuit.station(own.distance + rival.gap)];
                let same_lane = rival.speed >= CRAWLS
                    && ((rival.offset - own.offset).abs() < width || (rival.offset - own_at_rival).abs() < width + 0.4);
                let braking_hazard = rival.future.is_guess && !racing_guess && rival.brakes_hard(0.0);
                let prev_gap = if step >= 2 { other[step - 2].0 - future.way[step - 2] } else { rival.gap };
                let crossed_head_on = is_wrong_way(rival.speed) && prev_gap > 0.0 && gap <= 0.0;
                if gap.abs() < length + 0.3 || crossed_head_on {
                    // Right behind a moving, non-emergency car on the same way, braking is enough; behind a standing,
                    // wrong-way, or emergency-braking car, charge `CLASH` so the driver steers cleanly around it.
                    if rival.gap > 0.6 * length && same_lane && gap > 0.0 && !braking_hazard && !crossed_head_on {
                        wanted = wanted.min(most_behind(rival, gap, its_speed));
                        cost += 1.0;
                    } else if !looks_out {
                        let (full, none) = CLASH_GUESSED;
                        cost += CLASH
                            * if rival.future.is_guess {
                                clamp((none - time) / (none - full), 0.0, 1.0)
                            } else {
                                1.0 - 0.5 * time / (STEPS as f64 * STEP)
                            };
                    }
                } else if gap > 0.0 {
                    let most = most_behind(rival, gap, its_speed);
                    if !same_lane && (rival.speed < CRAWLS || rival.gap < 35.0) {
                        cost += HURRY * (gentle(rival.future.is_guess).min(planned) - most).max(0.0);
                    }
                    wanted = wanted.min(most);
                } else if !(looks_out && (brakes || closes))
                    && gap > -(length + CUT_GAP + CUT_TIME * (its_speed - speed).max(0.0))
                    && !same_lane
                {
                    // It would have to brake for the car that comes across.
                    cost += 0.5 * CLASH;
                }
            }
            if own.lets_by && time < LETS_BY {
                wanted = wanted.min(speed - resistance * STEP);
            }
            wanted = wanted.max(speed - form.hardest * STEP).max(0.0);
            made += 0.5 * (speed + wanted) * STEP / stretch.max(0.3);
            speed = wanted;
            future.way[step] = made;
            future.offset[step] = way.offsets[(near + (made / spacing) as usize) % count];
        }
        let i = (near + (made / spacing) as usize) % count;
        cost += TOO_QUICK * (own.speed - self.speeds[0] - QUICK_ENOUGH).max(0.0);
        let mut score = made + SPEED_WORTH * speed - cost;
        score -= OFF_LINE * (way.offsets[i] - circuit.targets[0][i]).abs();
        for (rival, other) in own.rivals.iter().zip(&self.others) {
            if rival.gap > 0.0 && rival.gap < NEXT {
                let its = other[STEPS].0;
                let worth = if rival.laps { -PAST } else { PAST };
                score += worth * clamp((made - its + length) / (2.0 * length), 0.0, 1.0);
                // Reward closing on a rival within striking distance so the AI pulls out of the rear-bumper shadow
                // early instead of waiting behind them at 20 m.
                if rival.is_fought() && rival.gap < 30.0 {
                    let closed = (rival.gap - (its - made)).max(0.0);
                    score += (0.35 * closed).min(PAST);
                }
            }
        }
        (score, future)
    }

    /// The first part of a decision, a tick before `choose`: the best of the first ways that it could change to. Each way
    /// takes a while to work out, so all in one tick made that tick too long.
    pub(super) fn shortlist(&mut self, book: &Book, own: &Situation, way: &Way) -> Shortlist {
        self.scores = [None; WAYS];
        if own.rivals.is_empty() {
            return Shortlist::None;
        }
        let circuit = book.circuit;
        self.look_ahead(own);
        // `choose` does the same to the way itself.
        let mut from = std::mem::replace(&mut self.best, Way::nowhere());
        from.offsets.copy_from_slice(&way.offsets);
        (from.target, from.left, from.guard, from.before) = (way.target, way.left, way.guard, way.before);
        let sides = sides(circuit, own, way);
        from.go_on(book, own, sides, &mut self.room);
        let prices = Prices::of(circuit, own, &from);
        let mut found = Shortlist::None;
        let mut most = f64::MIN;
        let is_out = prices.goes_through(own, &from);
        for target in others(way.target).take(SHORTLISTED).filter(|_| !is_out) {
            let score = self.try_out(book, own, &from, target, sides, &prices).0;
            if score > most {
                (most, found) = (score, Shortlist::Best(target));
            }
        }
        self.best = from;
        found
    }

    /// Takes the best way, and writes it into the plan. It gives what the car is up to from now on.
    pub(super) fn choose(
        &mut self,
        book: &Book,
        own: &Situation,
        way: &mut Way,
        plan: &mut Plan,
        shortlist: Shortlist,
    ) -> Future {
        let circuit = book.circuit;
        self.look_ahead(own);
        let sides = sides(circuit, own, way);
        way.go_on(book, own, sides, &mut self.room);
        self.lay(book, own, way, 1.0 - sim::TOW);
        let prices = Prices::of(circuit, own, way);
        let (mut most, mut future) = self.judge(book, own, way, true);
        most += prices.worth(circuit, own, way.target);
        self.scores = [None; WAYS];
        self.scores[way.target] = Some(most);
        let mut has_changed = false;
        let goes_through = prices.goes_through(own, way);
        for (k, target) in others(way.target).enumerate().filter(|_| !goes_through) {
            let is_out = matches!(shortlist, Shortlist::Best(best) if k < SHORTLISTED && best != target);
            // Without anybody near, there is only the way back to the line.
            if is_out || (own.rivals.is_empty() && target != 0) {
                continue;
            }
            let (score, its) = self.try_out(book, own, way, target, sides, &prices);
            if score > most {
                (most, future, has_changed) = (score, its, true);
                std::mem::swap(&mut self.tried, &mut self.best);
            }
        }
        if has_changed {
            std::mem::swap(way, &mut self.best);
        }
        self.lay(book, own, way, own.air);
        self.write(circuit, own, way, plan);
        future
    }

    fn look_ahead(&mut self, own: &Situation) {
        self.others.clear();
        self.others.extend(own.rivals.iter().map(|rival| std::array::from_fn(|step| rival.after(step as f64 * STEP))));
    }

    /// What changing to a target is worth, less its price. The way to it is in `tried` then.
    fn try_out(
        &mut self,
        book: &Book,
        own: &Situation,
        from: &Way,
        target: usize,
        sides: (f64, f64),
        prices: &Prices,
    ) -> (f64, Future) {
        let circuit = book.circuit;
        let mut tried = std::mem::replace(&mut self.tried, Way::nowhere());
        tried.turn(circuit, own, from, target);
        tried.keep_beside(circuit, own, sides);
        tried.even_out(circuit, own, sides, &mut self.room);
        // As if in a tow all the way. What there is of one, `judge` sees.
        self.lay(book, own, &tried, 1.0 - sim::TOW);
        let (score, future) = self.judge(book, own, &tried, false);
        let score = score + prices.worth(circuit, own, target);
        self.scores[target] = Some(score);
        self.tried = tried;
        (score - prices.change(circuit, own, target), future)
    }

    fn write(&self, circuit: &Circuit, own: &Situation, way: &Way, plan: &mut Plan) {
        let count = circuit.count();
        let first = circuit.station(own.distance) + count - BEHIND;
        for k in 0..self.spots.len() - 1 {
            let i = (first + k) % count;
            let (points, spot) = (&self.points, &self.spots[k]);
            let from = self.speeds[k.max(BEHIND) - BEHIND];
            let to = self.speeds[(k + 1).max(BEHIND) - BEHIND];
            plan.marks[i] = Mark {
                distance: i as f64 * circuit.spacing(),
                offset: way.offsets[i],
                position: points[k + 3],
                forward: (points[k + 4] - points[k + 2]).normalized_or(FORWARD),
                spacing: spot.spacing,
                bend: spot.bend,
                slope: spot.slope,
                grip: spot.grip,
                speed: from,
                acceleration: divide_or(to * to - from * from, 2.0 * spot.spacing, 0.0),
            };
        }
    }
}

/// The targets that a car could change to. The line is the last one, since it matters most and `choose` always looks at it.
fn others(own: usize) -> impl Iterator<Item = usize> {
    (0..WAYS).rev().filter(move |target| *target != own)
}

/// What a decision found a tick before.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Shortlist {
    /// Nothing, so all ways count.
    None,
    Best(usize),
}

/// What the ways are worth and cost beside what `Desk::judge` says.
pub(super) struct Prices {
    guarded: Option<usize>,
    dives: bool,
    /// Of any change.
    price: f64,
    /// Lower price when returning to `way 0` once clear of a side-by-side fight.
    return_price: f64,
    /// Whether returning to `way 0` right after passing a racing person skips the `SWERVE` back-penalty.
    skip_swerve_to_line: bool,
    before: Option<(usize, u64)>,
}

impl Prices {
    pub(super) fn of(circuit: &Circuit, own: &Situation, way: &Way) -> Prices {
        // Nor does anybody hurry to pass back who has just lapped them.
        let is_behind_leader = own.rivals.iter().any(|rival| rival.laps && rival.gap > 0.0 && rival.gap < NEXT);
        let blue = match (own.is_lapped, is_behind_leader) {
            (true, _) => CHANGE_BLUE,
            (false, true) => CHANGE_LAPPED,
            (false, false) => 0.0,
        };
        let evasive = is_evasive(circuit, own, &way.offsets);
        let change = circuit.form.vigour * (blue + if way.left > 0.0 && !evasive { CHANGE + CHANGE_MOVING } else { CHANGE });
        // With a leader near, its own prices hold. Behind somebody who stands, the ways aren't equally good. And whoever defends
        // may leave that lane again: with a high price they kept a much quicker car behind them for a whole lap.
        let is_usual = own.rivals.is_empty() || blue > 0.0 || way.guard.is_some() || is_blocked(circuit, own);
        let price = if is_usual { change } else { CHANGE_NEAR * change };
        let passed_racing = way.target != 0
            && blue == 0.0
            && way.guard.is_none()
            && own.rivals.iter().any(|rival| rival.is_racing_guess() && rival.gap < -1.0 && rival.gap > -10.0);
        let settled = way.before.is_none_or(|(_, tick)| own.tick.saturating_sub(tick) as f64 * DT > SWERVE_TIME);
        let free_to_line = way.target != 0
            && blue == 0.0
            && way.left <= 0.0
            && settled
            && !own.rivals.iter().any(|rival| rival.gap.abs() < circuit.form.length + 1.0 || rival.speed < CRAWLS);
        let return_price = if passed_racing {
            0.5 * circuit.form.vigour * CHANGE
        } else if free_to_line {
            change
        } else {
            price
        };
        Prices {
            guarded: way.guard.map(|(lane, _)| lane),
            dives: blue == 0.0 && dives(circuit, own, way),
            price,
            return_price,
            skip_swerve_to_line: passed_racing,
            before: way.before,
        }
    }

    /// Whoever is on the inside before a bend, to dive or to defend, stays there. A driver that thinks again on the brakes
    /// loses the place and leaves the door open. Only somebody who stands or crawls ahead is a reason to.
    fn goes_through(&self, own: &Situation, way: &Way) -> bool {
        let is_on = way.target == DIVE && (self.dives || self.guarded == Some(DIVE));
        is_on && !own.is_lapped && !own.rivals.iter().any(|rival| rival.gap > 0.0 && rival.speed < CRAWLS)
    }

    fn worth(&self, circuit: &Circuit, own: &Situation, target: usize) -> f64 {
        if own.is_lapped {
            return ASIDE * aside(circuit, own, target);
        }
        let guards = if self.guarded == Some(target) { GUARD } else { 0.0 };
        if self.dives && target == DIVE { guards.max(ATTACK) } else { guards }
    }

    pub(super) fn change(&self, circuit: &Circuit, own: &Situation, target: usize) -> f64 {
        let since = |tick: u64| own.tick.saturating_sub(tick) as f64 * DT / SWERVE_TIME;
        let back = match self.before {
            Some((before, tick)) if before == target && !(target == 0 && self.skip_swerve_to_line) => {
                SWERVE * circuit.form.vigour * (1.0 - since(tick)).max(0.0)
            }
            _ => 0.0,
        };
        let base = if target == 0 { self.return_price } else { self.price };
        base + back
    }
}

/// Whether a stranger directly ahead on `offsets` is emergency-braking where there is no bend, calling for an immediate
/// evasive lane change.
fn is_evasive(circuit: &Circuit, own: &Situation, offsets: &[f64]) -> bool {
    own.rivals.iter().any(|rival| {
        let own_at = offsets[circuit.station(own.distance + rival.gap)];
        rival.gap > 0.0
            && rival.gap < 38.0
            && (rival.offset - own_at).abs() < circuit.form.width + 0.8
            && rival.future.is_guess
            && !rival.is_racing_guess()
            && rival.brakes_hard(0.0)
    })
}

/// A lone racing person slightly behind beside us whose exit trajectory we can unwind in parallel with. Returns `None`
/// whenever another rival also constrains our sides (3-wide or multi-car battles).
fn unwound_beside<'a>(circuit: &Circuit, own: &Situation<'a>) -> Option<&'a Rival<'a>> {
    let other_side_rival = |candidate: usize| {
        own.rivals.iter().enumerate().any(|(idx, rival)| {
            idx != candidate
                && (rival.gap.abs() < circuit.form.length + 1.5 || rival.is_too_near(&circuit.form, own.speed))
        })
    };
    own.rivals
        .iter()
        .enumerate()
        .find(|&(idx, rival)| {
            rival.is_racing_guess()
                && rival.gap < -0.5
                && rival.gap > -(circuit.form.length + 1.0)
                && (rival.offset - own.offset).abs() >= 0.7 * circuit.form.width
                && !other_side_rival(idx)
        })
        .map(|(_, rival)| rival)
}

/// What a driver has learned before the race.
pub(super) struct Book<'a> {
    pub(super) circuit: &'a Circuit,
    pub(super) limits: &'a Limits,
    /// The whole lap on the line.
    pub(super) lap: &'a Plan,
    /// The greatest speeds on each target.
    pub(super) caps: &'a [Vec<f64>],
}
