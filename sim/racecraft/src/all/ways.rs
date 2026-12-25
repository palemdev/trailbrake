//! Racecraft: compares the ways through the next seconds, and takes the best one.
//!
//! Following, passing, staying side by side and going back to the line all come from this one comparison.

use driver::{window, Entry, Limits, Mark, Plan, Spot};
use math::{blend, clamp, divide_or, vec3, Vec3, FORWARD};

use super::circuit::{bend, Circuit, TARGETS};
use super::future::{Future, Rival, STEP, STEPS};
use super::{follow, LENGTH, WIDTH};

/// Between two cars that are beside each other, between their sides in m, while neither moves across and while one does.
const APART: f64 = 0.5;
const APART_MOVING: f64 = 0.8;
/// Cars that are beside each other, or will be so soon in s, each keep to their side of a line between them, with so much
/// from it to a car's side in m, and twice as much beside somebody who doesn't say what they are up to. They do so for
/// so long ahead, and are free again bit by bit over the next seconds.
const SOON: f64 = 0.8;
const SIDE_GAP: f64 = 0.3;
const SIDE_TIME: f64 = 2.0;
const FREE_TIME: f64 = 2.0;
/// The sideways acceleration of a move in m/s^2, and its least and greatest time in s.
const MOVE_PUSH: f64 = 2.5;
const MOVE_TIMES: (f64, f64) = (1.3, 3.5);
/// For each m across, a slow car goes at least so many m forward.
const STEEPEST: f64 = 7.0;
/// The length in m of what is renewed at a time.
const RENEWS: f64 = 60.0;
/// How much of the way ahead gets new speeds: so many s, but at least and at most so many m.
const WINDOW_TIME: f64 = 6.0;
const WINDOW: (f64, f64) = (120.0, 400.0);
/// The marks that a driver needs behind the car.
const BEHIND: usize = 3;
/// What counts besides the way that is made, in m: getting past a car, staying off the line for each m, and changing
/// one's mind, which costs that much again while a move is under way.
const PAST: f64 = 6.0;
const OFF_LINE: f64 = 0.4;
const CHANGE: f64 = 2.5;
const CHANGE_MOVING: f64 = 5.0;
/// Defending a place is worth so many m, against somebody this close behind in m, while so many m are left until the
/// brakes at least and at most.
const GUARD: f64 = 6.0;
const GUARD_GAP: f64 = 22.0;
const GUARD_ROOM: (f64, f64) = (60.0, 220.0);
/// For each m/s at the end.
const SPEED_WORTH: f64 = 1.2;
/// A way into the place of another car costs so much for each step, and more the earlier that is.
const CLASH: f64 = 40.0;
/// What a car that comes across leaves behind it, in m, and for each m/s that the other one is quicker.
const CUT_GAP: f64 = 2.0;
const CUT_TIME: f64 = 0.6;
/// Whoever moves behind another car and has to brake harder than this in m/s^2 for it has nothing left if that one brakes
/// too. It costs so much for each m/s.
const GENTLE: f64 = 6.0;
const HURRY: f64 = 2.0;
/// No car slows down more than this in m/s^2.
const HARDEST: f64 = 11.0;

/// Where a car goes: an offset at each station.
#[derive(Clone, Debug)]
pub(super) struct Way {
    pub(super) target: usize,
    pub(super) offsets: Vec<f64>,
    /// So many m are left until its move is over, or it is below 0.
    pub(super) left: f64,
    /// The lane on which it defends its place, and the station of the bend that it does so for.
    pub(super) guard: Option<(usize, usize)>,
}

impl Way {
    pub(super) fn along(circuit: &Circuit, target: usize) -> Way {
        Way { target, offsets: circuit.targets[target].clone(), left: 0.0, guard: None }
    }

    /// Makes this the way from another one to a target.
    fn turn(&mut self, circuit: &Circuit, own: &Situation, from: &Way, target: usize) {
        let (count, spacing) = (circuit.count(), circuit.spacing());
        let near = circuit.station(own.distance);
        let speed = own.speed.max(6.0);
        // It begins where the car will be once the hands have moved.
        let lag = (0.15 * speed / spacing) as usize + 1;
        let middle = (near + (speed / spacing) as usize) % count;
        let to = &circuit.targets[target];
        let across = (to[middle] - from.offsets[middle]).abs();
        let time = clamp((5.8 * across / MOVE_PUSH).sqrt(), MOVE_TIMES.0, MOVE_TIMES.1);
        let length = (speed * time).max(STEEPEST * across);
        self.offsets.copy_from_slice(&from.offsets);
        for k in lag..count * 3 / 4 {
            let i = (near + k) % count;
            let share = ((k - lag) as f64 * spacing / length).min(1.0);
            self.offsets[i] += share * share * (3.0 - 2.0 * share) * (to[i] - self.offsets[i]);
        }
        (self.target, self.left, self.guard) = (target, length, from.guard);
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

    /// Keeps to the side of those who are beside the car.
    fn keep_beside(&mut self, circuit: &Circuit, own: &Situation, (low, high): (f64, f64)) {
        if low == f64::MIN && high == f64::MAX {
            return;
        }
        let (count, spacing) = (circuit.count(), circuit.spacing());
        let near = circuit.station(own.distance);
        let speed = own.speed.max(8.0);
        let (until, free) = ((SIDE_TIME * speed / spacing) as usize, (FREE_TIME * speed / spacing) as usize + 1);
        for k in 0..until + free {
            let i = (near + k) % count;
            let (right, left) = circuit.room(i);
            // The road's edges come first, and with others on both sides the middle between them.
            let kept = if low > high { 0.5 * (low + high) } else { clamp(self.offsets[i], low, high) };
            let share = (k.saturating_sub(until)) as f64 / free as f64;
            let held = 1.0 - share * share * (3.0 - 2.0 * share);
            self.offsets[i] += held * (clamp(kept, right, left) - self.offsets[i]);
        }
    }
}

/// The offsets that the cars beside this one leave it.
pub(super) fn sides(circuit: &Circuit, own: &Situation) -> (f64, f64) {
    let (right, left) = circuit.room(circuit.station(own.distance));
    let (mut low, mut high) = (f64::MIN, f64::MAX);
    for rival in own.rivals {
        let half = 0.5 * WIDTH + if rival.future.is_guess { 2.0 * SIDE_GAP } else { SIDE_GAP };
        let aside = rival.offset - own.offset;
        let soon = rival.gap + (rival.speed - own.speed) * SOON;
        let is_beside = rival.gap.abs().min(soon.abs()) < LENGTH + 1.0 || rival.gap * soon < 0.0;
        if !is_beside || aside.abs() < 0.7 * WIDTH {
            continue;
        }
        let middle = own.offset + 0.5 * aside;
        // Nobody is pushed off the road.
        if aside > 0.0 {
            high = high.min(middle.min(left - half).max(right + half) - half);
        } else {
            low = low.max(middle.max(right + half).min(left - half) + half);
        }
    }
    (low, high)
}

/// The lane to defend on, before a bend with somebody close behind. It is chosen once for each bend, and kept until there.
pub(super) fn guard(book: &Book, own: &Situation, way: &Way) -> Option<(usize, usize)> {
    let Book { circuit, caps, .. } = book;
    let (count, near) = (circuit.count(), circuit.station(own.distance));
    if let Some((lane, bend)) = way.guard {
        if (bend + count - near) % count < count / 2 {
            return Some((lane, bend));
        }
    }
    let is_chased = own.rivals.iter().any(|rival| {
        rival.gap < -(LENGTH + 1.0) && rival.gap > -GUARD_GAP && rival.speed > own.speed - 1.0
    });
    let is_beside = own.rivals.iter().any(|rival| rival.gap.abs() < LENGTH + 1.0);
    if !is_chased || is_beside {
        return None;
    }
    // Where the brakes come, and the slowest place after it.
    let caps = &caps[0];
    let first = (GUARD_ROOM.0 / circuit.spacing()) as usize;
    let brakes = (0..(GUARD_ROOM.1 / circuit.spacing()) as usize).find(|k| caps[(near + k) % count] < own.speed + 1.0)?;
    if brakes < first {
        return None;
    }
    let mut bend = near + brakes;
    while caps[(bend + 1) % count] <= caps[bend % count] && bend < near + count / 2 {
        bend += 1;
    }
    let bend = bend % count;
    if caps[bend] > 0.75 * own.speed {
        return None;
    }
    let (right, left) = circuit.room(bend);
    Some((if circuit.targets[0][bend] > 0.5 * (left + right) { 4 } else { 2 }, bend))
}

/// All that a driver decides by.
pub(super) struct Situation<'a> {
    pub(super) tick: u64,
    pub(super) distance: f64,
    pub(super) offset: f64,
    pub(super) speed: f64,
    /// From 0 on.
    pub(super) gear: usize,
    /// The share of the drag that it feels.
    pub(super) air: f64,
    /// Of the grip that practice has found.
    pub(super) share: f64,
    pub(super) rivals: &'a [Rival<'a>],
}

/// What a tow takes off the drag, by its most: `behind` m from nose to tail, and `aside` m to the side.
fn tow(behind: f64, aside: f64) -> f64 {
    if !(-1.0..40.0).contains(&behind) {
        return 0.0;
    }
    (1.0 - behind.max(0.0) / 40.0) * clamp(1.5 - aside / WIDTH, 0.0, 1.0)
}

/// Room for what one look at a way needs. All drivers share it, one after the other.
#[derive(Debug)]
pub(super) struct Desk {
    points: Vec<Vec3>,
    bends: Vec<f64>,
    spots: Vec<Spot>,
    speeds: Vec<f64>,
    /// The way that is looked at, and the best one of the others.
    tried: Way,
    best: Way,
}

impl Desk {
    pub(super) fn new(circuit: &Circuit) -> Desk {
        let most = (WINDOW.1 / circuit.spacing()) as usize + 20;
        Desk {
            points: Vec::with_capacity(most),
            bends: Vec::with_capacity(most),
            spots: Vec::with_capacity(most),
            speeds: Vec::with_capacity(most),
            tried: Way::along(circuit, 0),
            best: Way::along(circuit, 0),
        }
    }

    /// Lays the way from `BEHIND` stations before the car on, and works out its speeds.
    fn lay(&mut self, book: &Book, own: &Situation, way: &Way, ahead: usize, air: f64) {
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
        for k in 0..ahead + BEHIND {
            let i = (first + 3 + k) % count;
            let (here, next) = (points[k + 3], points[k + 4]);
            let spacing = vec3(next.x - here.x, next.y - here.y, 0.0).length().max(0.1);
            let raw = &self.bends[k..k + 5];
            let bend = (raw[0] + 2.0 * raw[1] + 3.0 * raw[2] + 2.0 * raw[3] + raw[4]) / 9.0;
            let grip = circuit.grip(i, way.offsets[i], own.share);
            self.spots.push(Spot { spacing, bend, slope: lap.marks[i].slope, grip });
        }
        let last = (first + 3 + ahead + BEHIND - 1) % count;
        let entry = Entry { speed: own.speed, gear: own.gear, air };
        window(limits, &self.spots[BEHIND..], &entry, caps[way.target][last], &mut self.speeds);
    }

    /// Drives along the way in thought, behind and beside the others. It gives what the way is worth in m.
    fn judge(&self, book: &Book, own: &Situation, way: &Way) -> (f64, Future) {
        let Book { circuit, limits, .. } = book;
        let (count, spacing) = (circuit.count(), circuit.spacing());
        let near = circuit.station(own.distance);
        let is_moving = way.left > 0.0;
        let mut future = Future { is_moving, ..Future::standing(own.tick, own.offset) };
        let (mut made, mut speed, mut cost) = (0.0, own.speed, 0.0);
        let rolling = limits.at(0.0).resistance;
        for step in 1..STEPS + 1 {
            // All are compared where they are as the step begins.
            let time = (step - 1) as f64 * STEP;
            let past = made / spacing;
            let k = (past as usize).min(self.speeds.len() - 2);
            let planned = blend(self.speeds[k], self.speeds[k + 1], clamp(past - k as f64, 0.0, 1.0));
            let stretch = self.spots[k + BEHIND].spacing / spacing;
            let offset = way.offsets[(near + past as usize) % count];
            let mut towed: f64 = 0.0;
            for rival in own.rivals {
                let (its, its_offset, _) = rival.after(time);
                towed = towed.max(tow(its - made - LENGTH, (its_offset - offset).abs()));
            }
            // Whoever was held up can't be back at the plan's speed at once.
            let row = limits.at(speed);
            let gear = limits.gear_at(speed);
            let resistance = rolling + (row.resistance - rolling) * (1.0 - sim::TOW * towed);
            let mass = limits.gears.get(gear).map_or(limits.mass, |gear| gear.mass);
            let push = (limits.forces(gear, speed).0 / mass).min(row.push) - resistance;
            let mut wanted = planned.min(speed + push.max(0.0) * STEP);
            // What is left of the speed if it brakes for others without any hurry.
            let gentle = speed - GENTLE * STEP;
            for rival in own.rivals {
                let (its, its_offset, its_speed) = rival.after(time);
                let (gap, aside) = (its - made, (its_offset - offset).abs());
                let apart = if is_moving || rival.future.is_moving { APART_MOVING } else { APART };
                if aside > WIDTH + apart + rival.future.wide {
                    continue;
                }
                if gap.abs() < LENGTH + 0.3 {
                    // Right behind a car, on its way, braking is enough.
                    if rival.gap > 0.6 * LENGTH && (rival.offset - own.offset).abs() < WIDTH && gap > 0.0 {
                        wanted = wanted.min(follow(gap, its_speed, speed));
                        cost += 1.0;
                    } else {
                        cost += CLASH * (1.0 - 0.5 * time / (STEPS as f64 * STEP));
                    }
                } else if gap > 0.0 {
                    let most = follow(gap, its_speed, speed);
                    if (rival.offset - own.offset).abs() > WIDTH {
                        cost += HURRY * (gentle.min(planned) - most).max(0.0);
                    }
                    wanted = wanted.min(most);
                } else if gap > -(LENGTH + CUT_GAP + CUT_TIME * (its_speed - speed).max(0.0))
                    && (rival.offset - own.offset).abs() > WIDTH
                {
                    // It would have to brake for the car that comes across.
                    cost += 0.5 * CLASH;
                }
            }
            wanted = wanted.max(speed - HARDEST * STEP).max(0.0);
            made += 0.5 * (speed + wanted) * STEP / stretch.max(0.3);
            speed = wanted;
            future.way[step] = made;
            future.offset[step] = way.offsets[(near + (made / spacing) as usize) % count];
        }
        let i = (near + (made / spacing) as usize) % count;
        let mut score = made + SPEED_WORTH * speed - cost;
        score -= OFF_LINE * (way.offsets[i] - circuit.targets[0][i]).abs();
        for rival in own.rivals {
            if rival.gap > 0.0 && rival.gap < 45.0 {
                let (its, _, _) = rival.after(STEPS as f64 * STEP);
                score += PAST * clamp((made - its + LENGTH) / (2.0 * LENGTH), 0.0, 1.0);
            }
        }
        (score, future)
    }

    /// Takes the best way, and writes it into the plan. It gives what the car is up to from now on.
    pub(super) fn choose(&mut self, book: &Book, own: &Situation, way: &mut Way, plan: &mut Plan) -> Future {
        let circuit = book.circuit;
        let ahead = (clamp(WINDOW_TIME * own.speed, WINDOW.0, WINDOW.1) / circuit.spacing()) as usize + 2;
        let sides = sides(circuit, own);
        // To go on as before.
        way.renew(circuit, own);
        way.keep_beside(circuit, own, sides);
        self.lay(book, own, way, ahead, 1.0 - sim::TOW);
        way.guard = guard(book, own, way);
        let worth = |target: usize| if way.guard.is_some_and(|(lane, _)| lane == target) { GUARD } else { 0.0 };
        let (mut most, mut future) = self.judge(book, own, way);
        most += worth(way.target);
        let change = if way.left > 0.0 { CHANGE + CHANGE_MOVING } else { CHANGE };
        let mut has_changed = false;
        for target in 0..TARGETS {
            // Without anybody near, there is only the way back to the line.
            if target == way.target || (own.rivals.is_empty() && target != 0) {
                continue;
            }
            let mut tried = std::mem::replace(&mut self.tried, Way { target, offsets: Vec::new(), left: 0.0, guard: None });
            tried.turn(circuit, own, way, target);
            tried.keep_beside(circuit, own, sides);
            // As if in a tow all the way. What there is of one, `judge` sees.
            self.lay(book, own, &tried, ahead, 1.0 - sim::TOW);
            let (mut score, its) = self.judge(book, own, &tried);
            score += worth(target);
            self.tried = tried;
            if score - change > most {
                (most, future, has_changed) = (score - change, its, true);
                std::mem::swap(&mut self.tried, &mut self.best);
            }
        }
        if has_changed {
            std::mem::swap(way, &mut self.best);
        }
        self.lay(book, own, way, ahead, own.air);
        self.write(circuit, own, way, plan);
        future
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

/// What a driver has learned before the race.
pub(super) struct Book<'a> {
    pub(super) circuit: &'a Circuit,
    pub(super) limits: &'a Limits,
    /// The whole lap on the line.
    pub(super) lap: &'a Plan,
    /// The greatest speeds on each target.
    pub(super) caps: &'a [Vec<f64>],
}
