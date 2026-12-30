//! Where cars will be in the next seconds.

use math::{blend, clamp};
use race::Digest;
use tb_types::DT;

use super::circuit::Circuit;
use super::sights::Sight;
use super::Form;

/// How far a driver looks ahead, in steps of `STEP` s.
pub(super) const STEPS: usize = 30;
pub(super) const STEP: f64 = 0.2;
/// Whoever moves across the track goes on for so long, ever more slowly, in s.
const DRIFTS: f64 = 1.0;
/// Whoever brakes goes on with that for so long, in s. It was 1 s, and then the ones behind left the line, and 10 m/s, for
/// each tap on the brakes. For whoever is slower than `FIGHTS`, and may stop, it still is.
const BRAKES: f64 = 0.35;
const BRAKES_SLOW: f64 = 1.0;
/// Whoever goes towards the line at a crawl, or by more than so many m across for each m along the road, comes back from
/// beside the road. They go on with that for so long, in s, but not beyond the line.
const STEEP: f64 = 0.3;
const CROSSES: f64 = 3.0;
/// Whoever slows down by at least so much, in m/s^2, before a bend goes on with that until they are as slow as the bend asks.
const FOR_A_BEND: f64 = 3.0;
/// They are taken to get so slow, as a share of what the bend allows somebody of their pace. With 0.84 the ones behind gave
/// the line up in every braking zone, for a lane that was slower than the person was.
const FLOOR: f64 = 0.97;
/// Whoever slows down by no more than this, in m/s^2, isn't on the brakes and may be on the throttle at once.
const COASTS: f64 = 1.0;
/// A car that slides across the road gets at least so much slower, in m/s^2.
const SLIDES: f64 = 5.0;
/// The time in which it comes back to the line, in s, and a speed in m/s below which it doesn't.
const COMES_BACK: f64 = 8.0;
pub(super) const CRAWLS: f64 = 5.0;

/// What a car is up to: for each step the way along the track from where it was, and the offset, both in m.
///
/// An opponent tells the others what it has decided, as one sees from a car's nose and speed what its driver wants. For
/// everybody else it is a guess.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Future {
    /// When it began.
    pub(super) tick: u64,
    pub(super) way: [f64; STEPS + 1],
    pub(super) offset: [f64; STEPS + 1],
    /// Whether it is on the way from one place across the track to another.
    pub(super) is_moving: bool,
    /// Nobody has told it.
    pub(super) is_guess: bool,
    /// So many m more than usual it takes to each side, since it slides or stands across the road.
    pub(super) wide: f64,
    /// Of a guess: the way of somebody who doesn't get quicker. Whoever is ahead of them reckons with that one.
    pub(super) steady: Option<[f64; STEPS + 1]>,
    /// Of a guess about somebody who brakes: the least speed in m/s that the road asks for until they would stand, or 0.
    pub(super) bend: f64,
}

impl Future {
    pub(super) fn standing(tick: u64, offset: f64) -> Future {
        let way = [0.0; STEPS + 1];
        Future { tick, way, offset: [offset; STEPS + 1], is_moving: false, is_guess: false, wide: 0.0, steady: None, bend: 0.0 }
    }

    /// Of a car whose driver nobody knows. It takes the bends as the line does, bit by bit comes nearer to it, and gets
    /// quicker as far as its engine and the road allow. If it brakes or moves across the track, it goes on with that for a
    /// moment first. Without the throttle, everybody at the exit of a bend would seem to stay slow.
    /// `caps` are the greatest speeds of the best driver on the line, scaled in bends by `pace`. Without them, every
    /// braking zone would come as a surprise.
    pub(super) fn guess(tick: u64, circuit: &Circuit, caps: &[f64], pace: f64, sight: &Sight) -> Future {
        let pace = clamp(pace, 0.78, 1.02);
        // Two people stood across the road, and somebody quick took the room between them for wide enough.
        let wide = if sight.slides {
            0.5 * (circuit.form.length - circuit.form.width)
        } else if sight.speed.abs() < CRAWLS {
            circuit.form.reaches(sight.turned)
        } else {
            0.0
        };
        let mut future = Future { is_guess: true, wide, ..Future::standing(tick, sight.offset) };
        // Whoever slides does so until they stand.
        let usual = if sight.speed > FIGHTS { BRAKES } else { BRAKES_SLOW };
        let (slows, brakes) = if sight.slides { (sight.slows.max(SLIDES), f64::MAX) } else { (sight.slows, usual) };
        // Others brake earlier than the best driver, whose `caps` are still high there.
        let stop = if slows > FOR_A_BEND { 0.5 * sight.speed * sight.speed / slows } else { 0.0 };
        let stops = (stop / circuit.spacing()) as usize;
        let near = circuit.station(sight.distance);
        let bend = (0..stops).fold(f64::MAX, |least, k| least.min(caps[(near + k) % caps.len()] * pace));
        // Kinematic deceleration actually needed for any bend within stopping distance (allowing ~7% slower apex for
        // an unknown racing driver whose pace isn't measured yet). If they are braking much harder than any upcoming
        // bend requires (e.g. emergency brake-check on a straight or S-bend, stopping to stand, or braking way early),
        // treat it as a full stop rather than flooring their prediction at the bend speed.
        let target_pace = if pace >= 0.99 { 0.94 } else { pace };
        let mut needed = 0.0_f64;
        for k in 1..stops.max(1) {
            let cap = caps[(near + k) % caps.len()] * target_pace;
            if cap < sight.speed {
                let dist = k as f64 * circuit.spacing();
                needed = needed.max((sight.speed * sight.speed - cap * cap) / (2.0 * dist));
            }
        }
        let for_bend = stops > 0 && bend < 0.96 * sight.speed && slows <= 1.30 * needed + 1.2;
        let bend_floor = FLOOR * bend;
        let (mut way, mut speed) = (0.0, sight.speed);
        let (mut steady, mut kept, mut kept_speed) = ([0.0; STEPS + 1], 0.0, sight.speed);
        let line = |way: f64| circuit.targets[0][circuit.station(sight.distance + way)];
        let beside = sight.offset - line(0.0);
        // One that stands, crawls or slides doesn't follow the line.
        let is_moving = sight.speed > CRAWLS && !sight.slides;
        let aside = if is_moving { sight.aside - (line(0.5 * speed) - line(0.0)) * 2.0 } else { sight.aside };
        let is_steep = sight.speed.abs() <= CRAWLS || sight.aside.abs() > STEEP * sight.speed.abs();
        let crosses = is_steep && !sight.slides && sight.aside * beside < 0.0;
        let mut reached_bend = false;
        let mut kept_reached_bend = false;
        for step in 1..STEPS + 1 {
            let next = |way: f64, speed: f64, pushes: bool, reached: &mut bool| {
                let cap = (caps[circuit.station(sight.distance + way)] * pace).max(0.0);
                let is_braking = if for_bend {
                    !*reached && speed > bend_floor
                } else {
                    (step - 1) as f64 * STEP < brakes || speed > bend
                };
                let floor = if for_bend { bend_floor } else { 0.0 };
                let mut next = if is_braking && speed > floor { (speed - slows * STEP).max(floor) } else { speed };
                if for_bend && next <= bend_floor {
                    *reached = true;
                }
                let accelerates = if for_bend {
                    !*reached && slows <= COASTS && next <= bend
                } else {
                    !is_braking || slows <= COASTS && next <= bend
                };
                if pushes && is_moving && next > 0.0 && accelerates {
                    next += circuit.pull(next) * STEP;
                }
                next.min(cap)
            };
            (speed, kept_speed) = (
                next(way, speed, true, &mut reached_bend),
                next(kept, kept_speed, false, &mut kept_reached_bend),
            );
            kept += kept_speed * STEP;
            steady[step] = kept;
            way += speed * STEP;
            future.way[step] = way;
            let time = step as f64 * STEP;
            let drifted = time.min(DRIFTS) * (1.0 - 0.5 * time.min(DRIFTS) / DRIFTS);
            let (right, left) = circuit.room(circuit.station(sight.distance + way));
            let (right, left) = (right.min(sight.offset), left.max(sight.offset));
            future.offset[step] = if crosses {
                let there = sight.offset + sight.aside * time.min(CROSSES);
                clamp(there, sight.offset.min(line(way)), sight.offset.max(line(way)))
            } else {
                let turned = if is_moving { line(way) + beside * (1.0 - time / COMES_BACK) } else { sight.offset };
                clamp(turned + aside * drifted, right, left)
            };
        }
        Future { steady: Some(steady), bend: if stops > 0 { bend } else { 0.0 }, ..future }
    }

    /// The way, the offset and the speed `time` s after the beginning.
    pub(super) fn at(&self, time: f64) -> (f64, f64, f64) {
        let (way, speed) = along(&self.way, time);
        (way, along(&self.offset, time.min(STEPS as f64 * STEP)).0, speed)
    }

    pub(super) fn add_to(&self, digest: &mut Digest) {
        digest.add(4 * self.tick + 2 * self.is_guess as u64 + self.is_moving as u64);
        self.way.iter().chain(&self.offset).chain(self.steady.iter().flatten()).chain([&self.wide, &self.bend]).for_each(|number| digest.add_float(*number));
    }
}

/// Where somebody is `time` s after the beginning, who is there at the end of each step, and how fast that changes. Beyond
/// the end it goes on like that.
fn along(there: &[f64; STEPS + 1], time: f64) -> (f64, f64) {
    let at = clamp(time / STEP, 0.0, STEPS as f64);
    let low = (at as usize).min(STEPS - 1);
    let speed = (there[low + 1] - there[low]) / STEP;
    let more = (time - STEPS as f64 * STEP).max(0.0) * speed;
    (blend(there[low], there[low + 1], at - low as f64) + more, speed)
}

/// Whoever is slower than this in m/s may be in trouble, and isn't fought.
const FIGHTS: f64 = 8.0;
/// Somebody whose middle is so many m further than one's own is ahead, and gets room at their rear wheel.
pub(super) const LEADS: f64 = 0.8;
/// Somebody brakes hard who gets slower by more than this in m/s^2 over the next `BRAKES_SOON` s.
const BRAKES_HARD: f64 = 3.0;
const BRAKES_SOON: f64 = 0.6;
/// For `Form::last_room` it counts how slow somebody has told to be in so many s.
const SLOWS: [f64; 4] = [0.5, 1.0, 2.0, 3.0];
/// Whoever has told to crawl in the next s is about to stop. It looks so many times for that, every so many s.
const HALTS: (usize, f64) = (7, 0.5);
/// Where they may be by then, in so many s. The last is as long as it took until they met: with less, touring cars stayed on
/// the throttle beside a stranger who braked early at the other side, and then came across to the apex.
const MOVES_OVER: [f64; 7] = [0.0, 0.3, 0.6, 0.9, 1.7, 2.5, 3.5];
/// So much more room in m than others has to be beside them, before somebody goes there.
const BESIDE: f64 = 1.8;
/// A slow car that is off its way comes back to it within so many m.
const BACK_ON_WAY: f64 = 12.0;

/// Another car, as a driver takes it to be.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rival<'a> {
    /// Its middle is so far ahead along the track in m, or behind if it is below 0.
    pub(super) gap: f64,
    /// Across the track in m, along it in m/s, and moving across it in m/s (positive to the left).
    pub(super) offset: f64,
    pub(super) speed: f64,
    pub(super) aside: f64,
    pub(super) future: &'a Future,
    /// Of `future`, in s.
    pub(super) age: f64,
    /// Whether it has told to crawl at any time.
    pub(super) crawls: bool,
    /// It is about a lap further, and the rules are on: it is let past, and stays past.
    pub(super) laps: bool,
    /// It is about a lap behind, and the rules are on: it makes way.
    pub(super) makes_way: bool,
    /// It has no speed, although the lights have long been out, and this car is slow. So there is time to go round it.
    pub(super) stands: bool,
    /// If it stands, by how much more than half its width it reaches to each side in m, since it may stand across the road.
    pub(super) reaches: f64,
    /// So many m more than usual it takes to each side, see `takes`.
    pub(super) wide: f64,
}

impl Rival<'_> {
    /// How many m more than usual a car takes to each side. An opponent that has spun tells its way again as soon as it no
    /// longer slides, but it may still stand across the road.
    pub(super) fn takes(form: &Form, sight: &Sight, future: &Future) -> f64 {
        if sight.speed.abs() < CRAWLS { future.wide.max(form.reaches(sight.turned)) } else { future.wide }
    }

    /// Whether a way with these offsets leads past this car, which stands, with so much `room` in m between the sides. The
    /// driver is `error` m to the left of that way now.
    pub(super) fn is_passed(&self, circuit: &Circuit, offsets: &[f64], distance: f64, error: f64, room: f64) -> bool {
        let Form { length, width, .. } = circuit.form;
        let (from, to) = ((self.gap - length - 0.5).max(0.0), self.gap + length);
        let steps = ((to - from).max(0.0) / circuit.spacing()) as usize + 1;
        (0..steps + 1).all(|k| {
            let way = from + k as f64 * circuit.spacing();
            let left = error * (1.0 - way / BACK_ON_WAY).max(0.0);
            (offsets[circuit.station(distance + way)] + left - self.offset).abs() > width + self.reaches + room
        })
    }

    pub(super) fn of<'a>(sight: &Sight, gap: f64, future: &'a Future, tick: u64) -> Rival<'a> {
        let age = tick.saturating_sub(future.tick) as f64 * DT;
        Rival {
            gap,
            offset: sight.offset,
            speed: sight.speed,
            aside: sight.aside,
            future,
            age,
            crawls: (0..STEPS).any(|step| (future.way[step + 1] - future.way[step]) / STEP < CRAWLS),
            laps: false,
            makes_way: false,
            stands: false,
            reaches: 0.0,
            wide: future.wide,
        }
    }

    /// Its gap from where the driver is now, its offset and its speed in `time` s: by what it is up to, and in the
    /// beginning also by where it really is. A stranger ahead gets quicker, or everybody would back off at the exit of a
    /// bend. One behind doesn't: with that, every other way looked blocked as soon as somebody came from behind, and in
    /// 59 instead of 10 of 128 races the quicker of two opponents was held up by the slower one for a whole lap.
    pub(super) fn after(&self, time: f64) -> (f64, f64, f64) {
        let way = self.future.steady.as_ref().filter(|_| self.gap <= 0.0).unwrap_or(&self.future.way);
        let ((then, speed), (now, _)) = (along(way, self.age + time), along(way, self.age));
        let (then_offset, now_offset) = (self.future.at(self.age + time).1, self.future.at(self.age).1);
        let fading = clamp(1.0 - time, 0.0, 1.0);
        (self.gap + then - now, then_offset + fading * (self.offset - now_offset), speed)
    }

    /// The most speed for a car behind it, in `time` s, when that one has made `made` m, is at `distance` and drives with
    /// `speed`. `lost` is what `Circuit::brakes_lose` says there. `Form::follow` is for whoever says nothing. This is for an
    /// opponent, which has told what it is up to.
    pub(super) fn most_behind_told(&self, form: &Form, lost: (f64, f64), speed: f64, time: f64, made: f64) -> f64 {
        let now = along(&self.future.way, self.age).0;
        let after = |soon: f64| {
            let (then, speed) = along(&self.future.way, self.age + time + soon);
            if time > 0.0 {
                return (self.gap + then - now - made, speed);
            }
            // That it gets quicker counts only once it does. One that was on the grass, or had been hit, told so and didn't.
            (self.gap + (then - now).min(self.speed * soon) - made, speed.min(self.speed))
        };
        let told = form.follow_told(speed, lost, after);
        // Behind one that will stop there may be nowhere to go, so it keeps more.
        if self.crawls && (0..HALTS.0).any(|k| after(k as f64 * HALTS.1).1 < CRAWLS) {
            let (gap, its) = after(0.0);
            return told.min(form.follow(gap, if time > 0.0 { its } else { self.speed }.max(0.0), speed, false));
        }
        told
    }

    /// The most speed behind a racing person directly ahead, using their predicted trajectory and the car's real
    /// speed-dependent braking.
    pub(super) fn most_behind_racing(
        &self,
        form: &Form,
        lost: (f64, f64),
        bends_pad: f64,
        speed: f64,
        time: f64,
        made: f64,
    ) -> f64 {
        let now = along(&self.future.way, self.age).0;
        let after = |soon: f64| {
            let (then, its_speed) = along(&self.future.way, self.age + time + soon);
            if time > 0.0 {
                return (self.gap + then - now - made, its_speed);
            }
            (self.gap + (then - now).min(self.speed * soon) - made, its_speed.min(self.speed))
        };
        let brakes = self.brakes_hard(time);
        form.follow_racing(speed, lost, bends_pad, brakes, after)
    }

    /// Whether a car with this speed that comes behind it could no longer brake for it. That says nothing about one that stands
    /// or comes the wrong way.
    pub(super) fn is_too_near(&self, form: &Form, speed: f64) -> bool {
        let least = SLOWS.iter().fold(self.speed, |least, &time| least.min(self.after(time).2));
        self.speed > CRAWLS && self.gap > 0.6 * form.length && self.gap < form.last_room(speed, self.speed, least)
    }

    /// Whether it is an opponent who stands right behind this car, which sets off first then. Such a one had told that it would
    /// drive past, but waited too, and both stood behind a parked car for 20 s.
    pub(super) fn waits_behind(&self, length: f64) -> bool {
        self.stands && !self.future.is_guess && self.gap < -length
    }

    /// Whether it gets slower quickly in `time` s.
    pub(super) fn brakes_hard(&self, time: f64) -> bool {
        let then = if time > 0.0 { self.after(time).2 } else { self.speed };
        then - self.after(time + BRAKES_SOON).2 > BRAKES_HARD * BRAKES_SOON
    }

    /// Whether it is a stranger who brakes hard in `time` s while close enough to matter, and may then stay in front of
    /// a car at this offset, or come there. Nobody goes beside them until there is room.
    pub(super) fn shuts(&self, time: f64, offset: f64, width: f64) -> bool {
        if self.gap > 45.0 {
            return false;
        }
        let there = self.after(time).1;
        let apart = |soon: f64| (there + self.drift(time + soon) - self.drift(time) - offset).abs();
        let is_near = |&soon: &f64| apart(soon) - BESIDE < width + 0.2 + self.wide;
        self.future.is_guess && self.brakes_hard(time) && MOVES_OVER.iter().any(is_near)
    }

    /// Whether this is a person racing normally, rather than standing, crawling, sliding, coming the wrong way, or
    /// braking hard where there is no bend (or well below the bend speed).
    pub(super) fn is_racing_guess(&self) -> bool {
        if !self.future.is_guess || self.stands || self.wide > 0.0 || self.speed < CRAWLS {
            return false;
        }
        let soon_slow = self.after(1.0).2;
        let synthetic_brake = self.future.steady.is_none() && self.future.bend == 0.0;
        !(self.brakes_hard(0.0) && (synthetic_brake || soon_slow < 0.78 * self.future.bend))
    }

    /// Whether a person beside us in a slow hairpin is only trailing off gently (rather than stopping), so parallel
    /// door-to-door racing holds its lane without relaxing longitudinal following behind them.
    pub(super) fn is_beside_racing_guess(&self) -> bool {
        if self.is_racing_guess() {
            return true;
        }
        if !self.future.is_guess || self.stands || self.wide > 0.0 || self.speed < CRAWLS {
            return false;
        }
        let soon_slow = self.after(1.0).2;
        self.future.bend > 0.0 && self.future.bend < 26.0 && soon_slow > 10.0 && self.speed - soon_slow <= 6.5
    }

    /// Whether this is a person who races: they drive, the right way round, don't slide, and aren't about to lap it. Nobody gives way to them: an
    /// opponent keeps to its own way as if they weren't there, and only heeds their back and their rear wheels. That goes for
    /// whoever stands on the brakes too. When it didn't, the ones behind took fright at each bend.
    pub(super) fn is_fought(&self) -> bool {
        self.future.is_guess && !self.stands && !self.laps && self.wide <= 0.0 && self.speed > FIGHTS
    }

    /// The most speed behind a person who races, in `time` s, when the car behind has made `made` m. `lost` is what
    /// `Circuit::brakes_lose` says there.
    pub(super) fn most_behind_fought(&self, form: &Form, lost: (f64, f64), speed: f64, time: f64, made: f64) -> f64 {
        let now = along(&self.future.way, self.age).0;
        let after = |soon: f64| {
            let (then, its_speed) = along(&self.future.way, self.age + time + soon);
            if time > 0.0 {
                return (self.gap + then - now - made, its_speed);
            }
            (self.gap + (then - now).min(self.speed * soon) - made, its_speed.min(self.speed))
        };
        form.follow_fought(speed, lost, after)
    }

    /// How far it moves to the left in the next `time` s.
    pub(super) fn drift(&self, time: f64) -> f64 {
        self.future.at(self.age + time).1 - self.future.at(self.age).1
    }
}
