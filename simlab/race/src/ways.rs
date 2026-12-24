//! Racecraft: compares the ways through the next seconds, and takes the best one.

use driver::{window, Entry, Mark, Plan, Spot};
use math::{clamp, divide_or, vec3, Vec3, FORWARD};

use crate::road::{Circuit, TARGETS};

pub const LENGTH: f64 = 3.96;
pub const WIDTH: f64 = 1.74;
/// How far a racer looks ahead, in steps of `STEP` s.
pub const STEPS: usize = 30;
pub const STEP: f64 = 0.2;
/// Between two cars that are beside each other, between their sides in m, while neither moves across and while one does.
const APART: f64 = 0.5;
const APART_MOVING: f64 = 0.8;
/// The sideways acceleration of a move in m/s^2, and its least and greatest time in s.
const MOVE_PUSH: f64 = 2.5;
const MOVE_TIMES: (f64, f64) = (1.3, 3.5);
/// The window in m, and the marks that a driver needs behind the car.
const WINDOW: (f64, f64) = (120.0, 400.0);
const BEHIND: usize = 3;
/// How hard a follower counts on braking in m/s^2, and what it keeps from the car ahead, in m and in s.
const FOLLOW_BRAKES: f64 = 5.0;
const FOLLOW_GAP: f64 = 0.9;
const FOLLOW_TIME: f64 = 0.12;
/// What counts besides the way that is made, in m: getting past a car, staying off the line for each m, changing one's
/// mind, and for each m/s at the end.
const PAST: f64 = 6.0;
const OFF_LINE: f64 = 0.4;
const CHANGE: f64 = 2.5;
/// And that again while a move is under way.
const CHANGE_MOVING: f64 = 2.5;
/// A way into the place of another car costs so much for each step, and more the earlier that is.
const CLASH: f64 = 40.0;
/// What a car that comes across leaves behind it, in m, and for each m/s that the other one is quicker.
const CUT_GAP: f64 = 2.0;
const CUT_TIME: f64 = 0.6;
const SPEED_WORTH: f64 = 1.2;

/// Where a car will be at each step: its progress and its offset.
#[derive(Clone, Copy)]
pub struct Future {
    pub tick: u64,
    pub progress: [f64; STEPS + 1],
    pub offset: [f64; STEPS + 1],
    /// Whether it is on the way from one place across the track to another.
    pub is_moving: bool,
}

/// Another car, as it is taken to be now.
#[derive(Clone, Copy)]
pub struct Seen {
    pub progress: f64,
    pub offset: f64,
    pub speed: f64,
    pub future: Future,
}

impl Seen {
    /// Progress, offset and speed after `time` s, by what it is up to and by where it really is.
    fn after(&self, time: f64, tick: u64) -> (f64, f64, f64) {
        let age = (tick - self.future.tick) as f64 * 1e-3;
        let (then, then_offset, speed) = self.future.at(age + time);
        let (now, now_offset, _) = self.future.at(age);
        let fading = clamp(1.0 - time, 0.0, 1.0);
        (then + self.progress - now, then_offset + fading * (self.offset - now_offset), speed)
    }
}

impl Future {
    pub fn at(&self, time: f64) -> (f64, f64, f64) {
        let at = clamp(time / STEP, 0.0, STEPS as f64);
        let low = (at as usize).min(STEPS - 1);
        let share = at - low as f64;
        let speed = (self.progress[low + 1] - self.progress[low]) / STEP;
        let more = (time - STEPS as f64 * STEP).max(0.0) * speed;
        (
            math::blend(self.progress[low], self.progress[low + 1], share) + more,
            math::blend(self.offset[low], self.offset[low + 1], share),
            speed,
        )
    }

    /// Keeps speed and offset.
    pub fn steady(tick: u64, progress: f64, offset: f64, speed: f64) -> Future {
        let mut future = Future { tick, progress: [progress; STEPS + 1], offset: [offset; STEPS + 1], is_moving: false };
        for i in 0..STEPS + 1 {
            future.progress[i] += speed * STEP * i as f64;
        }
        future
    }
}

/// What a tow takes off the drag, by its most: `behind` m from nose to tail, and `aside` m to the side.
pub fn tow(behind: f64, aside: f64) -> f64 {
    if !(-1.0..40.0).contains(&behind) {
        return 0.0;
    }
    (1.0 - behind.max(0.0) / 40.0) * clamp(1.5 - aside / WIDTH, 0.0, 1.0)
}

/// The most speed behind a car with this speed, whose middle is `gap` m ahead.
pub fn follow(gap: f64, speed: f64, own: f64) -> f64 {
    let room = gap - LENGTH - FOLLOW_GAP - FOLLOW_TIME * own;
    if room > 0.0 { (speed * speed + 2.0 * FOLLOW_BRAKES * room).sqrt() } else { (speed + 1.5 * room).max(0.0) }
}

/// Where the car goes: an offset at each station, for more than the window.
#[derive(Clone)]
pub struct Way {
    pub target: usize,
    pub offsets: Vec<f64>,
    /// The progress at which its move is over.
    pub settled: f64,
}

pub struct Situation<'a> {
    pub tick: u64,
    pub progress: f64,
    pub offset: f64,
    pub speed: f64,
    pub gear: usize,
    pub air: f64,
    /// How much of the drag a tow takes at most.
    pub tow: f64,
    pub share: f64,
    pub others: &'a [Seen],
    /// The targets that it may take.
    pub allowed: [bool; TARGETS],
    /// The time that a move takes in s, if that isn't left to the racer.
    pub move_time: Option<f64>,
    /// Whether it looks speeds up instead of working them out.
    pub looks_up: bool,
}

/// What one look at a way needs.
#[derive(Default)]
pub struct Desk {
    points: Vec<Vec3>,
    raw: Vec<f64>,
    spots: Vec<Spot>,
    speeds: Vec<f64>,
}

struct Judged {
    score: f64,
    future: Future,
}

impl Desk {
    /// Lays the way from `BEHIND` stations before the car on, and works out its speeds.
    fn lay(&mut self, road: &Circuit, base: &Plan, caps: &[Vec<f64>], s: &Situation, way: &Way, ahead: usize, air: f64) {
        let count = road.count();
        let near = road.station(s.progress);
        let first = near + count - BEHIND - 3;
        self.points.clear();
        self.raw.clear();
        self.spots.clear();
        for k in 0..ahead + BEHIND + 6 {
            let i = (first + k) % count;
            self.points.push(road.course.stations[i].position + road.course.stations[i].left * way.offsets[i]);
        }
        let points = &self.points;
        for k in 1..points.len() - 1 {
            self.raw.push(bend(points[k - 1], points[k], points[k + 1]));
        }
        for k in 0..ahead + BEHIND {
            let i = (first + 3 + k) % count;
            let (own, next) = (points[k + 3], points[k + 4]);
            let spacing = vec3(next.x - own.x, next.y - own.y, 0.0).length().max(0.1);
            let r = &self.raw[k..k + 5];
            let bend = (r[0] + 2.0 * r[1] + 3.0 * r[2] + 2.0 * r[3] + r[4]) / 9.0;
            let grip = road.grip(i, way.offsets[i], s.share);
            self.spots.push(Spot { spacing, bend, slope: base.marks[i].slope, grip });
        }
        let last = (first + 3 + ahead + BEHIND - 1) % count;
        let entry = Entry { speed: s.speed, gear: s.gear, air };
        window(&road.limits, &self.spots[BEHIND..], &entry, caps[way.target][last], &mut self.speeds);
    }

    /// Drives along the way in thought, behind and beside the others.
    fn judge(&mut self, road: &Circuit, caps: &[Vec<f64>], s: &Situation, way: &Way) -> Judged {
        let count = road.count();
        let near = road.station(s.progress);
        let at = |progress: f64| {
            let past = ((progress - s.progress) / road.spacing).max(0.0);
            (past as usize, past - past.floor())
        };
        let is_moving = s.progress < way.settled;
        let mut future = Future::steady(s.tick, s.progress, s.offset, 0.0);
        future.is_moving = is_moving;
        let (mut progress, mut speed, mut cost) = (s.progress, s.speed, 0.0);
        for step in 1..STEPS + 1 {
            // Both are compared where they are as the step begins.
            let time = (step - 1) as f64 * STEP;
            let (k, share) = at(progress);
            let (planned, stretch) = if s.looks_up {
                let i = (near + k) % count;
                (caps[way.target][i], 1.0 - way.offsets[i] * centre_bend(road, i))
            } else {
                let k = k.min(self.speeds.len() - 2);
                (math::blend(self.speeds[k], self.speeds[k + 1], share), self.spots[k + BEHIND].spacing / road.spacing)
            };
            // Whoever was held up can't be back at the plan's speed at once.
            let gear = road.limits.gear_at(speed);
            let row = road.limits.at(speed);
            let i = (near + k) % count;
            let offset = way.offsets[i];
            let mut towed: f64 = 0.0;
            for other in s.others {
                let (its, its_offset, _) = other.after(time, s.tick);
                towed = towed.max(tow(its - progress - LENGTH, (its_offset - offset).abs()));
            }
            let rolling = road.limits.at(0.0).resistance;
            let resistance = rolling + (row.resistance - rolling) * (1.0 - s.tow * towed);
            let own_mass = road.limits.gears.get(gear).map_or(road.limits.mass, |gear| gear.mass);
            let push = (road.limits.forces(gear, speed).0 / own_mass).min(row.push) - resistance;
            let mut wanted = planned.min(speed + push.max(0.0) * STEP);
            for other in s.others {
                let (its, its_offset, its_speed) = other.after(time, s.tick);
                let (gap, aside) = (its - progress, (its_offset - offset).abs());
                let apart = if is_moving || other.future.is_moving { APART_MOVING } else { APART };
                if aside > WIDTH + apart {
                    continue;
                }
                let was_ahead = other.progress - s.progress > 0.6 * LENGTH;
                if gap.abs() < LENGTH + 0.3 {
                    // Right behind a car, on its way, braking is enough.
                    if was_ahead && (other.offset - s.offset).abs() < WIDTH && gap > 0.0 {
                        wanted = wanted.min(follow(gap, its_speed, speed));
                        cost += 1.0;
                    } else {
                        cost += CLASH * (1.0 - 0.5 * time / (STEPS as f64 * STEP));
                    }
                } else if gap > 0.0 {
                    wanted = wanted.min(follow(gap, its_speed, speed));
                } else if gap > -(LENGTH + CUT_GAP + CUT_TIME * (its_speed - speed).max(0.0))
                    && (other.offset - s.offset).abs() > WIDTH
                {
                    // It would have to brake for the car that comes across.
                    cost += 0.5 * CLASH;
                }
            }
            wanted = wanted.max(speed - 11.0 * STEP);
            progress += 0.5 * (speed + wanted) * STEP / stretch.max(0.3);
            speed = wanted;
            let (k, _) = at(progress);
            future.progress[step] = progress;
            future.offset[step] = way.offsets[(near + k) % count];
        }
        let (k, _) = at(progress);
        let i = (near + k) % count;
        let mut score = progress - s.progress + SPEED_WORTH * speed - cost;
        score -= OFF_LINE * (way.offsets[i] - road.offsets[0][i]).abs();
        for other in s.others {
            let ahead = other.progress - s.progress;
            if ahead > 0.0 && ahead < 45.0 {
                let (its, _, _) = other.after(STEPS as f64 * STEP, s.tick);
                score += PAST * clamp((progress - its + LENGTH) / (2.0 * LENGTH), 0.0, 1.0);
            }
        }
        Judged { score, future }
    }

    /// Takes the best way, and writes it into the plan. Gives what the car is up to from now on, and whether it changed
    /// its mind.
    pub fn choose(
        &mut self,
        road: &Circuit,
        base: &Plan,
        caps: &[Vec<f64>],
        s: &Situation,
        way: &mut Way,
        plan: &mut Plan,
    ) -> (Future, bool) {
        let ahead = (clamp(6.0 * s.speed, WINDOW.0, WINDOW.1) / road.spacing) as usize + 2;
        let mut best: Option<(Judged, Option<Way>)> = None;
        for option in 0..TARGETS + 1 {
            // The first is to go on as before.
            let other = if option == 0 {
                None
            } else if option - 1 == way.target || !s.allowed[option - 1] {
                continue;
            } else {
                Some(moved(road, s, way, option - 1))
            };
            let this = other.as_ref().unwrap_or(way);
            if !s.looks_up {
                // As if in a tow all the way. What there is of one, `judge` sees.
                self.lay(road, base, caps, s, this, ahead, 1.0 - s.tow);
            }
            let mut judged = self.judge(road, caps, s, this);
            judged.score -= if option == 0 {
                0.0
            } else if s.progress < way.settled {
                CHANGE + CHANGE_MOVING
            } else {
                CHANGE
            };
            if option == 0 && !s.allowed[way.target] {
                judged.score -= 1000.0;
            }
            if best.as_ref().is_none_or(|(found, _)| judged.score > found.score) {
                best = Some((judged, other));
            }
        }
        let Some((judged, other)) = best else { return (Future::steady(s.tick, s.progress, s.offset, s.speed), false) };
        let has_changed = other.is_some();
        if let Some(other) = other {
            *way = other;
        }
        self.lay(road, base, caps, s, way, ahead, s.air);
        self.write(road, s, way, plan);
        (judged.future, has_changed)
    }

    fn write(&self, road: &Circuit, s: &Situation, way: &Way, plan: &mut Plan) {
        let count = road.count();
        let first = road.station(s.progress) + count - BEHIND;
        for k in 0..self.spots.len() - 1 {
            let i = (first + k) % count;
            let (points, spot) = (&self.points, &self.spots[k]);
            let from = self.speeds[k.max(BEHIND) - BEHIND];
            let to = self.speeds[(k + 1).max(BEHIND) - BEHIND];
            plan.marks[i] = Mark {
                distance: i as f64 * road.spacing,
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

/// Of the centreline, from its stations.
fn centre_bend(road: &Circuit, i: usize) -> f64 {
    let count = road.count();
    let at = |k: usize| road.course.stations[k % count].position;
    bend(at(i + count - 1), at(i), at(i + 1))
}

fn moved(road: &Circuit, s: &Situation, way: &Way, target: usize) -> Way {
    let count = road.count();
    let near = road.station(s.progress);
    let speed = s.speed.max(6.0);
    let lag = (0.15 * speed / road.spacing) as usize + 1;
    let middle = (near + (speed / road.spacing) as usize) % count;
    let across = (road.offsets[target][middle] - way.offsets[middle]).abs();
    let time = clamp((5.8 * across / MOVE_PUSH).sqrt(), MOVE_TIMES.0, MOVE_TIMES.1);
    let length = s.move_time.unwrap_or(time) * speed;
    let mut offsets = way.offsets.clone();
    for k in lag..count * 3 / 4 {
        let i = (near + k) % count;
        let share = ((k - lag) as f64 * road.spacing / length).min(1.0);
        let share = share * share * (3.0 - 2.0 * share);
        offsets[i] += share * (road.offsets[target][i] - offsets[i]);
    }
    Way { target, offsets, settled: s.progress + length }
}

fn bend(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let (x1, y1, x2, y2) = (b.x - a.x, b.y - a.y, c.x - b.x, c.y - b.y);
    let (x3, y3) = (c.x - a.x, c.y - a.y);
    let sides = ((x1 * x1 + y1 * y1) * (x2 * x2 + y2 * y2) * (x3 * x3 + y3 * y3)).sqrt();
    divide_or(2.0 * (x1 * y2 - y1 * x2), sides, 0.0)
}
