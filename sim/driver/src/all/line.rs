//! A racing line within the track's width, by geometry alone.
//!
//! This is Rémi Coulom's method, known as K1999. Each point moves across the track until the line bends there as much
//! as its neighbours do on average, or until it is at an edge. The curvature then changes evenly between the places
//! where the line touches the edges, which is what a fast line looks like. It works on every 64th station first and
//! then on ever more of them, so that long bends settle quickly.

use math::{blend, clamp, divide_or, Vec3};

use super::course::{Course, Station, STRIDE};

/// Rounds over the whole track with the finest stations. Coarser ones get more.
const ROUNDS: f64 = 100.0;
/// While stations are left out, the line keeps away from the edges by what a bend of this radius in m would need.
const HIDDEN_RADIUS: f64 = 100.0;

/// `even_out` begins with every so many stations.
const STEPS: usize = 8;

/// Where the middle of the car may be at one station, as offsets from the centreline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Room {
    pub(super) low: f64,
    pub(super) high: f64,
}

/// `margin` is what the car's middle keeps from the edge of the asphalt in m.
pub(super) fn room(station: &Station, margin: f64) -> Room {
    let (low, high) = (margin - station.width_right, station.width_left - margin);
    // On a track that is too narrow it takes the middle.
    if low < high { Room { low, high } } else { Room { low: 0.5 * (low + high), high: 0.5 * (low + high) } }
}

pub(super) fn place(station: &Station, offset: f64) -> Vec3 {
    station.position + station.left * offset
}

/// Of the circle through three points as seen from above, in 1/m and positive in a left turn.
pub(super) fn curvature(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let (x1, y1, x2, y2) = (b.x - a.x, b.y - a.y, c.x - b.x, c.y - b.y);
    let (x3, y3) = (c.x - a.x, c.y - a.y);
    let sides = ((x1 * x1 + y1 * y1) * (x2 * x2 + y2 * y2) * (x3 * x3 + y3 * y3)).sqrt();
    divide_or(2.0 * (x1 * y2 - y1 * x2), sides, 0.0)
}

pub(super) fn distance(a: Vec3, b: Vec3) -> f64 {
    let (x, y) = (b.x - a.x, b.y - a.y);
    (x * x + y * y).sqrt()
}

struct Work<'a> {
    stations: &'a [Station],
    rooms: Vec<Room>,
    offsets: Vec<f64>,
    points: Vec<Vec3>,
}

/// The offset of the line from the centreline at each station, positive to the left.
pub fn racing_line(course: &Course, margin: f64) -> Vec<f64> {
    let stations = &course.stations;
    let count = stations.len();
    let mut work = Work {
        stations,
        rooms: Vec::with_capacity(count),
        offsets: Vec::with_capacity(count),
        points: Vec::with_capacity(count),
    };
    for station in stations {
        let room = room(station, margin);
        let offset = clamp(0.0, room.low, room.high);
        work.rooms.push(room);
        work.offsets.push(offset);
        work.points.push(place(station, offset));
    }
    // At least eight points make a sensible round.
    let mut step = STRIDE;
    while step > 1 && count / step < 8 {
        step /= 2;
    }
    loop {
        let rounds = (ROUNDS * (step as f64).sqrt()) as usize;
        for _ in 0..rounds {
            work.smooth(step);
        }
        if step == 1 {
            break;
        }
        work.fill(step);
        step /= 2;
    }
    work.offsets
}

impl Work<'_> {
    /// Moves every `step`th point once.
    fn smooth(&mut self, step: usize) {
        let count = self.points.len();
        let mut own = 0;
        while own < count {
            let before = (own + count - step) % count;
            let (first, after) = ((before + count - step) % count, (own + step) % count);
            let last = (after + step) % count;
            let points = &self.points;
            let bend_before = curvature(points[first], points[before], points[own]);
            let bend_after = curvature(points[own], points[after], points[last]);
            let (to_before, to_after) = (distance(points[before], points[own]), distance(points[own], points[after]));
            let wanted = divide_or(to_after * bend_before + to_before * bend_after, to_before + to_after, 0.0);
            let kept = to_before * to_after / (8.0 * HIDDEN_RADIUS);
            self.adjust(before, own, after, wanted, kept);
            own += step;
        }
    }

    /// Puts the points between every `step`th one onto a line that bends evenly from one to the next.
    fn fill(&mut self, step: usize) {
        let count = self.points.len();
        let mut own = 0;
        while own < count {
            let (before, after) = ((own + count - step) % count, (own + step) % count);
            let last = (after + step) % count;
            let from = curvature(self.points[before], self.points[own], self.points[after]);
            let to = curvature(self.points[own], self.points[after], self.points[last]);
            for back in 1..step {
                let between = own + step - back;
                let share = (step - back) as f64 / step as f64;
                self.adjust(own, between, after, blend(from, to, share), 0.0);
            }
            own += step;
        }
    }

    /// Moves a point across the track so that the line bends by `wanted` there. `kept` is what it keeps from its edges.
    fn adjust(&mut self, before: usize, own: usize, after: usize, wanted: f64, kept: f64) {
        let station = &self.stations[own];
        let Room { low, high } = self.rooms[own];
        let kept = kept.min(0.5 * (high - low));
        let room = (low + kept, high - kept);
        if let Some(offset) = bent(station, self.points[before], self.points[after], wanted, self.offsets[own], room) {
            self.offsets[own] = offset;
            self.points[own] = place(station, offset);
        }
    }
}

/// The offset at a station with which a line between two points bends by `wanted` there, within a room. One that is outside
/// it already, at `old`, only gets nearer.
fn bent(station: &Station, from: Vec3, to: Vec3, wanted: f64, old: f64, (low, high): (f64, f64)) -> Option<f64> {
    const NUDGE: f64 = 1e-3;
    let (along_x, along_y) = (to.x - from.x, to.y - from.y);
    // Where the straight line between the neighbours crosses the station.
    let across = along_x * station.left.y - along_y * station.left.x;
    let off = along_x * (station.position.y - from.y) - along_y * (station.position.x - from.x);
    let straight = clamp(divide_or(-off, across, 0.0), -200.0, 200.0);
    let slope = curvature(from, place(station, straight + NUDGE), to) / NUDGE;
    if slope.abs() < 1e-9 {
        return None;
    }
    Some(clamp(straight + wanted / slope, old.min(low), old.max(high)))
}

/// A stretch of a way that `even_out` leaves as it is at the end, in stations, so that it goes on without a kink.
const END: usize = 16;

/// Makes a stretch of a way bend as evenly as its rooms allow, by the same method as `racing_line`, but with few rounds and
/// both ends as they are. `offsets` and `rooms` are those of the stations from `first` on, at most a lap. The first `fixed`
/// offsets stay, which should be 16 or more, and so do the last 16. `points` is only a place to work in, and needs room for
/// as many. With fewer rooms than offsets nothing changes.
pub fn even_out(
    course: &Course,
    first: usize,
    rooms: &[(f64, f64)],
    offsets: &mut [f64],
    points: &mut Vec<Vec3>,
    fixed: usize,
    rounds: usize,
) {
    let (count, own) = (course.stations.len(), offsets.len());
    if count == 0 || rooms.len() < own || own > count {
        return;
    }
    let first = first % count;
    let station = |k: usize| &course.stations[if first + k < count { first + k } else { first + k - count }];
    points.clear();
    for (k, offset) in offsets.iter().enumerate() {
        points.push(place(station(k), *offset));
    }
    let mut step = STEPS;
    // At last there is nothing between two of them, but moving each station too takes as long as all before, and brings nothing.
    while step > 1 {
        // As many of these steps fit in, and the last one needs two more behind it.
        let steps = own.saturating_sub(END + 1 + fixed) / step;
        if steps >= 6 {
            for _ in 0..rounds {
                for j in 1..steps - 1 {
                    let at = fixed + j * step;
                    let around = [at - step, at, at + step, at + 2 * step].map(|k| points[k]);
                    let one = curvature(points[at.saturating_sub(2 * step)], around[0], around[1]);
                    let two = curvature(around[1], around[2], around[3]);
                    let (a, b) = (distance(around[0], around[1]), distance(around[1], around[2]));
                    let wanted = divide_or(b * one + a * two, a + b, 0.0);
                    if let Some(offset) = bent(station(at), around[0], around[2], wanted, offsets[at], rooms[at]) {
                        offsets[at] = offset;
                        points[at] = place(station(at), offset);
                    }
                }
            }
            // What lies between these goes onto a line that bends evenly from one to the next.
            for j in 0..steps - 1 {
                let at = fixed + j * step;
                let (before, own, after, then) = (points[at.saturating_sub(step)], points[at], points[at + step], points[at + 2 * step]);
                let (one, two) = (curvature(before, own, after), curvature(own, after, then));
                for back in 1..step {
                    let k = at + step - back;
                    let wanted = blend(one, two, (step - back) as f64 / step as f64);
                    if let Some(offset) = bent(station(k), own, after, wanted, offsets[k], rooms[k]) {
                        offsets[k] = offset;
                        points[k] = place(station(k), offset);
                    }
                }
            }
        }
        step /= 2;
    }
}
