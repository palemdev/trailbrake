//! One lap or one attempt, by where the car was.

use std::fmt::Write;

use tb_types::{Snapshot, KMH_PER_M_S};
use trace::{Path, View};

use coach::page::MOST_VALUES;
use coach::Corner;

/// A look at the car so often, in ticks of 1 ms.
const EVERY: u64 = 10;
/// Less than this on a pedal is a foot that rests on it.
const PRESSED: f64 = 0.05;
const FULL: f64 = 0.95;
/// Braking that stops for no longer goes on, in looks.
const PAUSE: usize = 25;
/// What slows the car by less than this, in km/h, is a dab at the pedal.
const DAB: f64 = 4.0;
/// So far before a corner its braking is looked for, in m.
const BEFORE: f64 = 400.0;
/// A curve has a value for every metre, as long as there is room for them.
const APART: f64 = 1.0;
/// No table has more numbers, or the agent's app would cut it off.
const MOST_NUMBERS: usize = 6000;
const S: f64 = 0.001;

#[derive(Clone, Copy)]
struct Look {
    /// Along the track in m. It goes on growing over the start line.
    place: f64,
    /// Since the start of the path, in ticks.
    ticks: f64,
    speed: f64,
    throttle: f64,
    brake: f64,
    gear: i32,
    offset: f64,
}

pub struct Drive {
    view: View,
    looks: Vec<Look>,
    /// Of the track once round.
    round: f64,
}

/// What there is to see at each place besides the usual: its name for the agent, its title for the player, and its digits after
/// the point.
pub const CHANNELS: [(&str, &str, usize, fn(&Snapshot) -> f64); 21] = [
    ("engine_rpm", "Engine, rpm", 0, |car| car.engine_speed * 60.0 / std::f64::consts::TAU),
    ("acceleration_ahead_g", "Acceleration ahead, g", 2, |car| car.acceleration.x / G),
    ("acceleration_left_g", "Acceleration to the left, g", 2, |car| car.acceleration.y / G),
    ("grip_used_front", "Grip used in front, 1 is all", 2, |car| car.wheels[0].grip_used.max(car.wheels[1].grip_used)),
    ("grip_used_rear", "Grip used at the rear, 1 is all", 2, |car| car.wheels[2].grip_used.max(car.wheels[3].grip_used)),
    ("slip_ratio_front", "Slip of the front tyres", 3, |car| widest(car.wheels[0].slip_ratio, car.wheels[1].slip_ratio)),
    ("slip_ratio_rear", "Slip of the rear tyres", 3, |car| widest(car.wheels[2].slip_ratio, car.wheels[3].slip_ratio)),
    ("slip_angle_front", "Slip angle in front, degrees", 1, |car| widest(car.wheels[0].slip_tangent, car.wheels[1].slip_tangent).atan().to_degrees()),
    ("slip_angle_rear", "Slip angle at the rear, degrees", 1, |car| widest(car.wheels[2].slip_tangent, car.wheels[3].slip_tangent).atan().to_degrees()),
    ("load_front_left", "Load front left, N", 0, |car| car.wheels[0].load),
    ("load_front_right", "Load front right, N", 0, |car| car.wheels[1].load),
    ("load_rear_left", "Load rear left, N", 0, |car| car.wheels[2].load),
    ("load_rear_right", "Load rear right, N", 0, |car| car.wheels[3].load),
    ("tyre_temperature_front", "Front tyres, degrees Celsius", 0, |car| 0.5 * (car.wheels[0].tread_temperature + car.wheels[1].tread_temperature)),
    ("tyre_temperature_rear", "Rear tyres, degrees Celsius", 0, |car| 0.5 * (car.wheels[2].tread_temperature + car.wheels[3].tread_temperature)),
    ("tyre_condition_front", "Condition of the front tyres, 1 is new", 3, |car| car.wheels[0].condition.min(car.wheels[1].condition)),
    ("tyre_condition_rear", "Condition of the rear tyres, 1 is new", 3, |car| car.wheels[2].condition.min(car.wheels[3].condition)),
    ("turning_deg_s", "Turning, degrees a second", 1, |car| car.body.angular_velocity.z.to_degrees()),
    ("abs_works", "ABS at work", 0, |car| if car.aids.brakes.iter().any(|cap| *cap < car.control.brake) { 1.0 } else { 0.0 }),
    ("traction_control_works", "Traction control at work", 0, |car| if car.aids.throttle < car.control.throttle { 1.0 } else { 0.0 }),
    ("height", "Height, m", 1, |car| car.body.position.z),
];
const G: f64 = 9.81;

/// The one that is further from 0.
fn widest(one: f64, other: f64) -> f64 {
    if one.abs() > other.abs() { one } else { other }
}

/// What a drive has of a piece of the track, as it counts places itself.
struct Part {
    /// Where the piece begins.
    base: f64,
    begin: f64,
    end: f64,
}

/// What a corner was like. Places are along the track.
struct Passage {
    /// Where braking for it began, how fast the car was there, and by how much it slowed the car. A pause ends one.
    braking: Vec<(f64, f64, f64)>,
    into: f64,
    lowest: f64,
    lowest_at: f64,
    gear: i32,
    /// Where the pedal was all the way down again.
    full_throttle: Option<f64>,
    out: f64,
    /// In m to the left: into it, at the lowest speed, and out of it.
    offsets: [f64; 3],
    seconds: f64,
}

impl Drive {
    /// `None` if the path isn't on a track.
    pub fn new(path: Path, round: f64) -> Option<Drive> {
        let (start, end) = (path.start(), path.end());
        let mut view = View::new(path);
        let mut looks: Vec<Look> = Vec::new();
        let mut raw = 0.0;
        let mut ticks = 0;
        loop {
            let car = view.at((start + ticks) as f64).snapshot;
            if let Some(place) = car.place {
                let along = match looks.last() {
                    // A lap may begin a few cm before the line.
                    None if place.distance > round - 5.0 => place.distance - round,
                    None => place.distance,
                    Some(last) => {
                        let step = (place.distance - raw).rem_euclid(round);
                        last.place + if step > 0.5 * round { step - round } else { step }
                    }
                };
                raw = place.distance;
                looks.push(Look {
                    place: along,
                    ticks: ticks as f64,
                    speed: car.body.velocity.length() * KMH_PER_M_S,
                    throttle: car.control.throttle,
                    brake: car.control.brake,
                    gear: car.gear,
                    offset: place.offset,
                });
            }
            if start + ticks >= end {
                break;
            }
            ticks = (ticks + EVERY).min(end - start);
        }
        if looks.len() < 2 { None } else { Some(Drive { view, looks, round }) }
    }

    fn first(&self) -> f64 {
        self.looks[0].place
    }

    fn last(&self) -> f64 {
        self.looks.iter().fold(self.first(), |last, look| last.max(look.place))
    }

    /// A place of the track as this drive counts them. One that it hasn't got is after its end.
    fn along(&self, place: f64) -> f64 {
        let along = self.first() + (place - self.first()).rem_euclid(self.round);
        // A lap may begin a few cm after the line. Its place 0 is there, and not at the end, but 1 m before the line is at the end.
        let is_just_before = (self.first() - 5.0..self.first()).contains(&place);
        if is_just_before || (along > self.last() && along - self.round > self.first() - 5.0) { self.first() } else { along }
    }

    fn is_round(&self) -> bool {
        self.last() - self.first() > self.round - 5.0
    }

    /// Where a whole lap begins, it ends as well.
    fn is_end_of_round(&self, place: f64) -> bool {
        let off = (place - self.first()).rem_euclid(self.round);
        self.is_round() && off.min(self.round - off) < 0.5
    }

    /// The first look that is as far along, and how far between the one before and it that place is.
    fn at(&self, along: f64) -> Option<(usize, f64)> {
        let after = self.looks.iter().position(|look| look.place >= along)?;
        if after == 0 {
            return Some((0, 1.0));
        }
        let (a, b) = (self.looks[after - 1].place, self.looks[after].place);
        Some((after, if b > a { (along - a) / (b - a) } else { 1.0 }))
    }

    /// In ticks since the start.
    fn ticks_at(&self, along: f64) -> Option<f64> {
        let (after, share) = self.at(along)?;
        let b = self.looks[after].ticks;
        let a = if after == 0 { b } else { self.looks[after - 1].ticks };
        Some(a + share * (b - a))
    }

    /// In s since the start, at a place of the track. On the line where a lap begins and ends, `is_end` says which one it is.
    pub fn time_at(&self, place: f64, is_end: bool) -> Option<f64> {
        if is_end && self.is_end_of_round(place) {
            return Some(self.seconds());
        }
        self.ticks_at(self.along(place)).map(|ticks| ticks * S)
    }

    /// From where to where it goes, for the agent.
    pub fn extent(&self) -> String {
        format!("It goes from {:.0} m to {:.0} m.", self.on_track(self.first()), self.on_track(self.last()))
    }

    /// When the other one was where this one is, in ticks since its own start.
    fn theirs(&self, other: &Drive, along: f64) -> Option<f64> {
        // Two laps count alike. By the place on the track, nobody could tell the beginning from the end.
        let is_alike = self.is_round() && other.is_round() && (self.first() - other.first()).abs() < 5.0;
        let there = if is_alike { along } else { other.along(self.on_track(along)) };
        // They end at the same line, but each a few cm after it.
        let over = there - other.last();
        if over.abs() < 1.0 && (over > 0.0 || along >= self.last() - 1e-9) {
            return other.ticks_at(other.last());
        }
        other.ticks_at(there)
    }

    /// How many seconds later than the other this one is at a place, each since its own start.
    fn gap(&self, other: &Drive, along: f64) -> Option<f64> {
        Some((self.ticks_at(along)? - self.theirs(other, along)?) * S)
    }

    pub fn seconds(&self) -> f64 {
        self.looks[self.looks.len() - 1].ticks * S
    }

    /// Both as this drive counts places: all of it without an end or a beginning.
    fn stretch(&self, from: Option<f64>, to: Option<f64>) -> (f64, f64) {
        let begin = from.map_or(self.first(), |from| self.along(from)).max(self.first());
        let end = to.map_or(self.last(), |to| {
            let end = begin + (to - begin).rem_euclid(self.round);
            if end == begin || self.is_end_of_round(to) { self.last() } else { end.min(self.last()) }
        });
        (begin, end)
    }

    /// A line every few metres. `other` is one to compare it with.
    pub fn table(&mut self, from: Option<f64>, to: Option<f64>, every: f64, channels: &[usize], mut other: Option<&mut Drive>) -> String {
        let (begin, end) = self.stretch(from, to);
        if self.at(begin).is_none() {
            return format!("There is nothing of it from that place on. {}\n", self.extent());
        }
        let mut text = String::from("place, time, speed, throttle, brake, steering, gear, offset");
        for channel in channels {
            let _ = write!(text, ", {}", CHANNELS[*channel].0);
        }
        if other.is_some() {
            text.push_str(", gap, other_speed, other_throttle, other_brake, other_gear, other_offset");
        }
        text.push('\n');
        let columns = 8 + channels.len() + if other.is_some() { 6 } else { 0 };
        let most = MOST_NUMBERS / columns;
        // Even places are easier to compare. The first and the last one are as asked for.
        let mut along = begin;
        for row in 0.. {
            if row >= most {
                let _ = writeln!(text, "This is as much as fits. Go on with from = {:.1}, or ask for fewer places.", self.on_track(along));
                break;
            }
            let Some(ticks) = self.ticks_at(along) else { break };
            let start = self.view.path().start() as f64;
            let car = self.view.at(start + ticks).snapshot;
            let control = car.control;
            let place = self.on_track(along);
            let _ = write!(
                text,
                "{place:.1}, {:.3}, {:.1}, {:.2}, {:.2}, {:.2}, {}, {:.2}",
                ticks * S,
                car.body.velocity.length() * KMH_PER_M_S,
                control.throttle,
                control.brake,
                control.steering,
                car.gear,
                car.place.map_or(0.0, |place| place.offset),
            );
            for channel in channels {
                let (_, _, digits, value) = CHANNELS[*channel];
                let _ = write!(text, ", {:.digits$}", value(&car));
            }
            if let Some(other) = other.as_deref_mut() {
                if let Some(theirs) = self.theirs(other, along) {
                    let car = other.view.at(other.view.path().start() as f64 + theirs).snapshot;
                    let (speed, offset) = (car.body.velocity.length() * KMH_PER_M_S, car.place.map_or(0.0, |place| place.offset));
                    let (throttle, brake) = (car.control.throttle, car.control.brake);
                    let _ = write!(text, ", {:+.3}, {speed:.1}, {throttle:.2}, {brake:.2}, {}, {offset:.2}", (ticks - theirs) * S, car.gear);
                }
            }
            text.push('\n');
            if along >= end {
                break;
            }
            along = (((along / every + 1e-6).floor() + 1.0) * every).min(end);
        }
        text
    }

    /// Where a chart begins on the track if nothing else is asked for, and how long it is up to the end of this drive.
    pub fn extent_from(&self, from: Option<f64>) -> (f64, f64) {
        if self.is_round() {
            // Its ends are a few cm beside the line.
            let from = from.unwrap_or(0.0);
            return (from, if from < self.round { self.round - from } else { self.round });
        }
        let from = from.unwrap_or(self.on_track(self.first()));
        (from, (self.last() - from).rem_euclid(self.round))
    }

    /// How this drive passes a piece of the track. A whole lap that the start line cuts there has two parts of it, first its end and
    /// then its beginning. Of any other drive it is the one where the piece begins, or else the longest. Nothing shorter than 1 m counts.
    fn passes(&self, from: f64, length: f64) -> Vec<Part> {
        let (first, last) = (self.first(), self.last());
        let part = |base: f64| Part { base, begin: base.max(first), end: (base + length).min(last) };
        let bases = [from + self.round, from, from - self.round];
        let mut parts: Vec<Part> = bases.into_iter().map(part).filter(|part| part.end - part.begin >= 1.0).collect();
        if !self.is_round() {
            parts.sort_by_key(|part| if part.begin - part.base < 1.0 { i64::MIN } else { (part.begin - part.end) as i64 });
            parts.truncate(1);
        }
        parts
    }

    /// From where to where it has something of a piece of the track, in m after that begins. `None` if it has nothing.
    pub fn covers(&self, from: f64, length: f64) -> Option<(f64, f64)> {
        let parts = self.passes(from, length);
        let (first, last) = (parts.first()?, parts.last()?);
        Some((first.begin - first.base, last.end - last.base))
    }

    /// In ticks since its start, so far after the beginning of the piece. The second number goes on growing over the line.
    fn ticks_in(&self, parts: &[Part], after: f64) -> Option<(f64, f64)> {
        let at = parts.iter().rposition(|part| after >= part.begin - part.base).unwrap_or(0);
        let part = parts.get(at)?;
        let ticks = self.ticks_at((part.base + after).max(part.begin).min(part.end))?;
        Some((ticks, ticks + at as f64 * self.looks[self.looks.len() - 1].ticks))
    }

    /// The curve of `of` on a piece of the track: where its first and its last value are, in m after the piece begins, and all of
    /// them, spread evenly.
    pub fn values(&mut self, from: f64, length: f64, of: impl Fn(&Snapshot) -> f64) -> Option<(f64, f64, Vec<f64>)> {
        let (begin, end) = self.covers(from, length)?;
        let parts = self.passes(from, length);
        let start = self.view.path().start() as f64;
        let mut values = Vec::new();
        for after in spread(begin, end) {
            let (ticks, _) = self.ticks_in(&parts, after)?;
            values.push(of(&self.view.at(start + ticks).snapshot));
        }
        Some((begin, end, values))
    }

    /// The same for the time that it loses to another one, as far as both have the piece.
    pub fn lost(&self, other: &Drive, from: f64, length: f64) -> Option<(f64, f64, Vec<f64>)> {
        let ((begin, end), (their_begin, their_end)) = (self.covers(from, length)?, other.covers(from, length)?);
        let (begin, end) = (begin.max(their_begin), end.min(their_end));
        if end - begin < 1.0 {
            return None;
        }
        let (parts, their_parts) = (self.passes(from, length), other.passes(from, length));
        let gap = |after: f64| Some((self.ticks_in(&parts, after)?.1 - other.ticks_in(&their_parts, after)?.1) * S);
        let gaps = spread(begin, end).into_iter().map(gap).collect::<Option<Vec<f64>>>()?;
        Some((begin, end, gaps.iter().map(|gap| gap - gaps[0]).collect()))
    }

    fn on_track(&self, along: f64) -> f64 {
        along.rem_euclid(self.round)
    }

    /// The looks from its beginning to its end. `None` if the drive has only a part of it.
    fn within(&self, corner: &Corner) -> Option<(usize, usize)> {
        let from = self.along(corner.from);
        let to = from + (corner.to - corner.from).rem_euclid(self.round);
        let (into, out) = (self.at(from)?.0, self.at(to)?.0);
        (out > into).then_some((into, out))
    }

    fn slowest(&self, (into, out): (usize, usize)) -> usize {
        (into..=out).min_by(|a, b| self.looks[*a].speed.total_cmp(&self.looks[*b].speed)).unwrap_or(into)
    }

    /// `before` is the corner before it. What is braked up to its slowest point is for that one.
    fn passage(&self, corner: &Corner, before: &Corner) -> Option<Passage> {
        let (into, out) = self.within(corner)?;
        let slowest = self.slowest((into, out));
        let of = |at: usize| &self.looks[at];
        let least = of(into).place - BEFORE;
        let begin = self.looks.iter().position(|look| look.place >= least)?;
        let begin = self.within(before).map(|its| self.slowest(its)).filter(|its| *its < into).map_or(begin, |its| its.max(begin));
        let mut braking = Vec::new();
        let mut present: Option<(usize, usize)> = None;
        for at in begin..=slowest {
            if of(at).brake > PRESSED {
                present = Some((present.map_or(at, |(first, _)| first), at));
            }
            if let Some((first, last)) = present.filter(|(_, last)| at - last >= PAUSE || at == slowest) {
                // The car goes on slowing a moment after the pedal.
                let after = (last + 5).min(slowest);
                let lost = of(first).speed - of(after).speed;
                if lost >= DAB {
                    braking.push((self.on_track(of(first).place), of(first).speed, lost));
                }
                present = None;
            }
        }
        let end = of(out).place + BEFORE;
        let full = (slowest..self.looks.len()).take_while(|at| of(*at).place < end).find(|at| of(*at).throttle >= FULL);
        Some(Passage {
            braking,
            into: of(into).speed,
            lowest: of(slowest).speed,
            lowest_at: self.on_track(of(slowest).place),
            gear: of(slowest).gear,
            full_throttle: full.map(|at| self.on_track(of(at).place)),
            out: of(out).speed,
            offsets: [of(into).offset, of(slowest).offset, of(out).offset],
            seconds: (of(out).ticks - of(into).ticks) * S,
        })
    }

    /// A line for each corner of a stretch, and more for the `other` drive, with the time that this one loses in the corner and
    /// between two of them. All these together are what it loses on the stretch.
    pub fn corners(&self, corners: &[Corner], from: Option<f64>, to: Option<f64>, other: Option<&Drive>) -> String {
        let (begin, end) = self.stretch(from, to);
        let mut text = String::new();
        // In the order in which this drive comes to them.
        let mut order: Vec<usize> = (0..corners.len()).collect();
        order.sort_by(|a, b| self.along(corners[*a].from).total_cmp(&self.along(corners[*b].from)));
        let mut since = begin;
        let lost = |a: f64, b: f64| other.and_then(|other| Some(self.gap(other, b)? - self.gap(other, a)?));
        for at in order {
            let (corner, before) = (&corners[at], &corners[(at + corners.len() - 1) % corners.len()]);
            let into = self.along(corner.from);
            if into < begin - 1.0 || into >= end {
                continue;
            }
            let Some(passage) = self.passage(corner, before) else { continue };
            let out = (into + (corner.to - corner.from).rem_euclid(self.round)).min(end);
            if let Some(lost) = lost(since, into) {
                let _ = writeln!(text, "- on the way to {}: {lost:+.3} s", corner.name);
            }
            let _ = writeln!(text, "{}: {}", corner.name, told(&passage));
            if let Some(theirs) = other.and_then(|other| other.passage(corner, before)) {
                let _ = writeln!(text, "  the other: {}", told(&theirs));
            }
            if let Some(lost) = lost(into, out) {
                let _ = writeln!(text, "- in {}: {lost:+.3} s", corner.name);
            }
            since = out;
        }
        if let Some(lost) = lost(since, end).filter(|_| end > since) {
            let _ = writeln!(text, "- from there to {:.0} m: {lost:+.3} s", self.on_track(end));
        }
        text
    }
}

/// Both ends and what is between them.
fn spread(begin: f64, end: f64) -> Vec<f64> {
    let steps = (((end - begin) / APART).ceil() as usize).clamp(1, MOST_VALUES - 1);
    (0..=steps).map(|at| if at == steps { end } else { begin + (end - begin) * at as f64 / steps as f64 }).collect()
}

fn told(passage: &Passage) -> String {
    let Passage { braking, into, lowest, lowest_at, gear, full_throttle, out, offsets, seconds } = passage;
    let phases: Vec<String> = braking.iter().map(|(at, speed, lost)| format!("from {at:.0} m at {speed:.0} km/h by {lost:.0} km/h")).collect();
    let braking = if phases.is_empty() { String::from("no braking") } else { format!("braking {}", phases.join(", and again ")) };
    let full = full_throttle.map_or(String::from("no full throttle after it"), |at| format!("full throttle from {at:.0} m"));
    let [first, middle, last] = offsets;
    format!(
        "{braking}, in at {into:.0} km/h, lowest {lowest:.1} km/h at {lowest_at:.0} m in gear {gear}, {full}, out at {out:.0} km/h, \
         offsets {first:.1} / {middle:.1} / {last:.1} m, {seconds:.3} s."
    )
}
