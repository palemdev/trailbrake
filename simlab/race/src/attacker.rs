//! Somebody who starts behind the opponents and wants past them. It has a line of its own, sees the others as a person
//! does, and goes for the side that is open. The opponents know as little about it as about a player.

use driver::{Course, Driver, Hands, Limits, Plan, Style};
use math::clamp;
use race::{Fate, Order};
use racecraft::{Circuit, Contest};
use tb_types::{Aids, DT};

use crate::whole::{course_of, Ring};

/// Its line keeps so many m from its side to the edge of the road, and it keeps so many when it goes past somebody.
const LINE_MARGIN: f64 = 0.73;
const MARGIN: f64 = 0.33;
/// Between another car's side and its own when it goes past, and what still counts as being in its way, in m.
const BESIDE: f64 = 0.56;
const IN_THE_WAY: f64 = 0.26;
/// It decides once in so many ticks, and looks so many steps of so many s ahead.
const THINKS: u64 = 200;
const STEPS: usize = 20;
const STEP: f64 = 0.2;
/// How hard it counts on braking behind another car in m/s^2, and what it keeps from that one in m and in s. A person
/// drives closer to others than the opponents do.
const BRAKES: f64 = 7.0;
const GAP: f64 = 0.6;
const TIME: f64 = 0.15;
/// Of a recorded drive: how hard it counts on braking behind another car, what is left between them, and the m in which it
/// goes over to the opponents' line at the end.
const LATE: f64 = 11.0;
const LAST: f64 = 0.4;
const ENDS: f64 = 150.0;
/// It sees the others up to so many m behind and ahead.
const SEES: (f64, f64) = (7.0, 70.0);

/// What it has learned before the race. All starts can use it.
pub struct Skill {
    course: Course,
    limits: Limits,
    plan: Plan,
    /// Whose practised grip it counts on, on any way that it takes. Without one, on the calculated grip.
    practised: Option<(Circuit, f64)>,
    /// It keeps to its way, and brakes only for whoever it would drive into the back of.
    is_stubborn: bool,
    /// Its way begins on the grid.
    has_start: bool,
}

impl Skill {
    pub fn new(ring: &Ring) -> Skill {
        let (course, limits) = (course_of(ring.circuit.track()), Limits::of(&ring.car()));
        let plan = Plan::new(&course, &limits, &Style { margin: LINE_MARGIN, ..Style::FAST });
        Skill { course, limits, plan, practised: None, is_stubborn: false, has_start: false }
    }

    /// On the opponents' own line and at their pace. The calculated one is some 3 s a lap slower, and the practised one
    /// with the same grip everywhere 0.5 s.
    pub fn practised(ring: &Ring) -> Skill {
        Skill::sharing(ring, 1.0)
    }

    /// The same with a share of their grip.
    pub fn sharing(ring: &Ring, share: f64) -> Skill {
        let (course, limits) = (course_of(ring.circuit.track()), Limits::of(&ring.car()));
        Skill { plan: ring.circuit.plan_beside(share, &[]), course, limits, practised: Some((ring.circuit.clone(), share)), is_stubborn: false, has_start: false }
    }

    /// The same for somebody who keeps to that line whatever the others do.
    pub fn stubborn(ring: &Ring, share: f64) -> Skill {
        Skill { is_stubborn: true, ..Skill::sharing(ring, share) }
    }

    /// The way and the speeds of a recorded drive: a line of the file for each place, with the metres since the start line,
    /// which are below 0 on the grid, the offset and the speed. Where the drive is over, it goes on as the opponents do.
    pub fn recorded(ring: &Ring, path: &str) -> Result<Skill, String> {
        let mut skill = Skill::practised(ring);
        let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
        let mut places: Vec<[f64; 3]> = Vec::new();
        for line in text.lines() {
            let numbers: Vec<f64> = line.split_whitespace().filter_map(|word| word.parse().ok()).collect();
            let &[metres, offset, speed] = numbers.as_slice() else { return Err(format!("{path}: {line}")) };
            places.push([metres, offset, speed]);
        }
        let (Some(first), Some(last)) = (places.first().copied(), places.last().copied()) else {
            return Err(format!("{path} is empty"));
        };
        let (count, length) = (skill.plan.marks.len(), skill.course.length);
        let mut offsets: Vec<f64> = skill.plan.marks.iter().map(|mark| mark.offset).collect();
        let mut speeds = vec![0.0; count];
        for i in 0..count {
            let at = i as f64 * length / count as f64;
            // Also a little behind the grid, or the way would begin with a kink.
            let at = if at > length + first[0] - 50.0 { at - length } else { at };
            let k = places.partition_point(|place| place[0] < at).clamp(1, places.len() - 1);
            let (from, to) = (places[k - 1], places[k]);
            let share = clamp(math::divide_or(at - from[0], to[0] - from[0], 0.0), 0.0, 1.0);
            let over = eased((at - last[0]) / ENDS);
            offsets[i] = math::blend(math::blend(from[1], to[1], share), offsets[i], over);
            speeds[i] = if at < last[0] { math::blend(from[2], to[2], share) } else { 0.0 };
        }
        skill.plan = skill.along(&offsets);
        // They were quicker here than practice says that one can be, or slower behind somebody.
        for (mark, speed) in skill.plan.marks.iter_mut().zip(&speeds) {
            mark.speed = mark.speed.max(*speed);
        }
        for i in 0..count {
            let next = skill.plan.marks[(i + 1) % count].speed;
            let mark = &mut skill.plan.marks[i];
            mark.acceleration = math::divide_or(next * next - mark.speed * mark.speed, 2.0 * mark.spacing, 0.0);
        }
        (skill.is_stubborn, skill.has_start) = (true, true);
        Ok(skill)
    }

    /// The speeds on a way.
    fn along(&self, offsets: &[f64]) -> Plan {
        let Some((circuit, share)) = &self.practised else { return Plan::along(&self.course, &self.limits, offsets, 1.0) };
        let beside: Vec<f64> = offsets.iter().zip(&self.plan.marks).map(|(offset, mark)| offset - mark.offset).collect();
        circuit.plan_beside(*share, &beside)
    }

    fn station(&self, distance: f64) -> usize {
        let count = self.course.stations.len();
        ((distance.rem_euclid(self.course.length) / self.course.length * count as f64) as usize).min(count - 1)
    }

    fn line(&self, distance: f64) -> f64 {
        self.plan.marks[self.station(distance)].offset
    }

    /// The offsets between which its middle may be.
    fn room(&self, station: usize) -> (f64, f64) {
        let station = &self.course.stations[station];
        let margin = 0.5 * self.limits.width + MARGIN;
        (margin - station.width_right, station.width_left - margin)
    }

    /// How much quicker it can get in a step.
    fn gains(&self, speed: f64) -> f64 {
        let row = self.limits.at(speed);
        let push = self.limits.forces(self.limits.gear_at(speed), speed).0 / self.limits.mass;
        (push.min(row.push) - row.resistance).max(0.0) * STEP
    }
}

/// Where a car is and how fast, `gap` m ahead along the track.
#[derive(Clone, Copy)]
struct Car {
    gap: f64,
    offset: f64,
    speed: f64,
}

pub struct Attacker<'a> {
    skill: &'a Skill,
    /// Its way as an offset at each station, and the speeds on it.
    offsets: Vec<f64>,
    plan: Plan,
    driver: Driver,
    has_begun: bool,
}

impl<'a> Attacker<'a> {
    pub fn new(ring: &Ring, skill: &'a Skill) -> Attacker<'a> {
        Attacker {
            skill,
            offsets: skill.plan.marks.iter().map(|mark| mark.offset).collect(),
            plan: skill.plan.clone(),
            driver: Driver::new(&skill.limits, &sim::info(&ring.car()), Hands::QUICK, DT),
            has_begun: false,
        }
    }

    /// `seat` is its own.
    pub fn order(&mut self, contest: &Contest, seat: usize) -> Order {
        let (field, skill) = (contest.field(), self.skill);
        let runner = &field.runners()[seat];
        let (true, Some(place), false) = (runner.is_on_road(), runner.place(), runner.fate() == Fate::Held) else {
            return Order::NONE;
        };
        let speed = runner.snapshot().body.velocity.length();
        let own = Car { gap: 0.0, offset: place.offset, speed };
        let mut others = Vec::with_capacity(field.runners().len());
        for (i, other) in field.runners().iter().enumerate() {
            let (true, Some(its)) = (i != seat && other.is_on_road(), other.place()) else { continue };
            let away = its.distance - place.distance;
            let gap = away - (away / skill.course.length).round() * skill.course.length;
            if gap > -SEES.0 && gap < SEES.1 {
                others.push(Car { gap, offset: its.offset, speed: other.snapshot().body.velocity.length() });
            }
        }
        others.sort_by(|a, b| a.gap.total_cmp(&b.gap));
        if !self.has_begun {
            self.has_begun = true;
            // Whoever begins at speed is on the line already.
            if speed < 8.0 && !skill.has_start {
                self.leave_the_grid(place.distance, place.offset);
            }
        } else if field.tick() % THINKS == 0 && speed > 8.0 && !skill.is_stubborn {
            self.decide(place.distance, &own, &others);
        }
        let mut input = self.driver.drive(&self.plan, runner.snapshot());
        if speed < 20.0 && field.time() < 4_000 {
            (input.throttle, input.brake) = (1.0, 0.0);
        }
        for other in &others {
            let there = self.offsets[skill.station(place.distance + other.gap)];
            let aside = (other.offset - there).abs().min((other.offset - own.offset).abs());
            if skill.is_stubborn {
                let room = (other.gap - skill.limits.length - LAST).max(0.0);
                let most = (other.speed * other.speed + 2.0 * LATE * room).sqrt();
                if other.gap > 0.8 * skill.limits.length && aside < skill.limits.width - 0.1 && speed > most {
                    input.throttle = 0.0;
                    input.brake = input.brake.max((0.7 * (speed - most)).min(1.0));
                }
                continue;
            }
            let most = behind(other.gap - skill.limits.length, other.speed, speed);
            if other.gap > 2.5 && aside < skill.limits.width + 0.16 && speed > most {
                input.throttle = 0.0;
                input.brake = input.brake.max((0.7 * (speed - most)).min(1.0));
            }
        }
        input.aids = Aids::ALL;
        Order { input, ..Order::NONE }
    }

    /// Along its column at first, and bit by bit to the line.
    fn leave_the_grid(&mut self, distance: f64, offset: f64) {
        let (skill, count) = (self.skill, self.offsets.len());
        let near = skill.station(distance);
        for k in 0..count / 2 {
            let i = (near + k) % count;
            let way = k as f64 * skill.course.length / count as f64;
            self.offsets[i] = math::blend(offset, self.offsets[i], eased((way - 30.0) / 150.0));
        }
        self.plan = skill.along(&self.offsets);
    }

    /// Goes on as before, or back to its line, or past one of the next cars on one side.
    fn decide(&mut self, distance: f64, own: &Car, others: &[Car]) {
        let skill = self.skill;
        let mut aims = vec![None];
        for other in others.iter().filter(|other| other.gap > 0.0).take(4) {
            let (right, left) = skill.room(skill.station(distance + other.gap));
            let beside = skill.limits.width + BESIDE;
            for aim in [other.offset - beside, other.offset + beside] {
                if aim > right && aim < left {
                    aims.push(Some(aim));
                }
            }
        }
        // Another way has to be better by 2 m.
        let mut best = self.judge(distance, own, others, &self.offsets, &self.plan) + 2.0;
        for aim in aims {
            let offsets = self.way(distance, own.speed, aim);
            let plan = skill.along(&offsets);
            let score = self.judge(distance, own, others, &offsets, &plan);
            if score > best {
                (best, self.offsets, self.plan) = (score, offsets, plan);
            }
        }
    }

    /// The way to an offset, which it holds for 2 s, and then back to the line. Without one, it goes there at once.
    fn way(&self, distance: f64, speed: f64, aim: Option<f64>) -> Vec<f64> {
        let (skill, count) = (self.skill, self.offsets.len());
        let spacing = skill.course.length / count as f64;
        let near = skill.station(distance);
        let to = |station: usize| {
            let (right, left) = skill.room(station);
            clamp(aim.unwrap_or(skill.plan.marks[station].offset), right, left)
        };
        let mut offsets = self.offsets.clone();
        let middle = (near + (speed / spacing) as usize) % count;
        let across = (to(middle) - offsets[middle]).abs();
        let time = clamp((5.8 * across / 2.5).sqrt(), 1.3, 3.5);
        let long = (speed.max(6.0) * time).max(7.0 * across);
        let lag = (0.15 * speed / spacing) as usize + 1;
        for k in lag..count * 3 / 4 {
            let i = (near + k) % count;
            let way = (k - lag) as f64 * spacing;
            offsets[i] += eased(way / long) * (to(i) - offsets[i]);
            if aim.is_some() {
                let back = eased((way - long - 2.0 * speed) / (3.0 * speed));
                offsets[i] += back * (skill.plan.marks[i].offset - offsets[i]);
            }
        }
        offsets
    }

    /// How far it gets on a way in the next seconds, in m, less what stands in it.
    fn judge(&self, distance: f64, own: &Car, others: &[Car], offsets: &[f64], plan: &Plan) -> f64 {
        let skill = self.skill;
        let (mut made, mut speed, mut cost) = (0.0, own.speed, 0.0);
        let mut its: Vec<(f64, f64)> = others.iter().map(|other| (other.gap, other.speed)).collect();
        for _ in 0..STEPS {
            let mut wanted = plan.marks[skill.station(distance + made)].speed.min(speed + skill.gains(speed));
            for (other, (gap, its_speed)) in others.iter().zip(&mut its) {
                // Whoever is on the line goes on along it, and others along the road.
                let (line, there) = (skill.line(distance + other.gap), distance + *gap);
                let is_on_line = (other.offset - line).abs() < 2.0;
                let its_offset = if is_on_line { skill.line(there) + other.offset - line } else { other.offset };
                let ahead = *gap - made;
                if (its_offset - offsets[skill.station(there)]).abs() < skill.limits.width + IN_THE_WAY {
                    if ahead.abs() < skill.limits.length {
                        // Right behind a car, braking is enough.
                        let is_behind = other.gap > 0.6 * skill.limits.length
                            && (other.offset - own.offset).abs() < skill.limits.width + 0.16;
                        cost += if is_behind { 1.0 } else { 10.0 };
                    }
                    if ahead > 0.0 {
                        wanted = wanted.min(behind(ahead - skill.limits.length, *its_speed, speed));
                    }
                }
                let most = skill.plan.marks[skill.station(there)].speed;
                *its_speed = most.min(*its_speed + skill.gains(*its_speed));
                *gap += *its_speed * STEP;
            }
            // Nor does it brake harder than it can.
            wanted = wanted.max(speed - 10.0 * STEP).max(0.0);
            made += 0.5 * (speed + wanted) * STEP;
            speed = wanted;
        }
        let there = distance + made;
        made + speed - cost - 0.3 * (offsets[skill.station(there)] - skill.line(there)).abs()
    }
}

/// From 0 to 1, without a jolt.
fn eased(share: f64) -> f64 {
    let share = clamp(share, 0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// The most speed behind a car with this speed, whose tail is `gap` m ahead.
fn behind(gap: f64, speed: f64, own: f64) -> f64 {
    let room = gap - GAP - TIME * own;
    if room > 0.0 { (speed * speed + 2.0 * BRAKES * room).sqrt() } else { (speed + 1.5 * room).max(0.0) }
}
