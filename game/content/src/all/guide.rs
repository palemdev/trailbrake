//! The racing line on the road, as the player wants to see it: whose line it is, and by which pace it says where to brake.

use crate::files::{making, Making};
use crate::racing::{is_practised, read_circuit};
use driver::Limits;
use roadline::Line;
use std::sync::Arc;
use track::Track;
use view::Dash;

/// What the player wants to see of it, in the order of the setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amount {
    Off,
    /// Only where to brake.
    Braking,
    Whole,
}

impl Amount {
    pub const ALL: [Amount; 3] = [Amount::Off, Amount::Braking, Amount::Whole];
}

/// The line of one car on the track. It is read once somebody wants to see it.
#[derive(Default)]
pub struct Guide {
    /// The number of the car.
    car: Option<usize>,
    coming: Option<Making<Option<Line>>>,
    /// `None` for a car or a track that nobody has practised with.
    line: Option<Line>,
    pace: usize,
    /// The epoch and the number of the lap that the pace is for.
    lap: Option<(u64, u64)>,
}

impl Guide {
    /// The player drives this car from now on, whose file has this path. `path` is the track's.
    pub fn choose(&mut self, car: usize, car_path: &str, path: &str, track: &Track) {
        if self.car == Some(car) {
            return;
        }
        *self = Guide { car: Some(car), ..Guide::default() };
        let (car_path, path, track) = (String::from(car_path), String::from(path), track.clone());
        self.coming = Some(making(move || line_of_car(&car_path, &path, track)));
    }

    /// Where the car is on its way: its epoch, the laps before this one, the distance along the track in m, and its speed in m/s. `goal` is the time
    /// in s of the lap that the player drives against, and is asked for only when a lap begins.
    pub fn dashes(&mut self, amount: Amount, (epoch, laps): (u64, u64), (distance, speed): (f64, f64), goal: impl FnOnce() -> Option<f64>) -> Vec<Dash> {
        if self.coming.as_ref().is_some_and(|coming| coming.is_done()) {
            self.line = self.coming.take().and_then(|made| made.take().ok()).flatten();
            self.lap = None;
        }
        let Some(line) = self.line.as_ref().filter(|_| amount != Amount::Off) else { return Vec::new() };
        if self.lap != Some((epoch, laps)) {
            self.lap = Some((epoch, laps));
            self.pace = line.pace_for(goal());
        }
        dashes_of(line, self.pace, (distance, speed), amount)
    }
}

/// It takes some ms. `None` without a good line of this car for this track.
pub fn line_of_car(car_path: &str, path: &str, track: Track) -> Option<Line> {
    if !is_practised(path, car_path) {
        return None;
    }
    let (circuit, [_, _, text]) = read_circuit(Arc::new(track), path, car_path).ok()?;
    Some(Line::new(&circuit, Limits::of(&car_file::parse_car(&text).ok()?)))
}

/// What somebody at this distance and with this speed sees of a line, for the picture.
pub fn dashes_of(line: &Line, pace: usize, (distance, speed): (f64, f64), amount: Amount) -> Vec<Dash> {
    let ahead = line.ahead(pace, distance, speed, amount == Amount::Whole).into_iter();
    let dash = |seen: roadline::Seen| {
        let roadline::Dash { position, forward, normal } = seen.dash;
        Dash { position, forward, normal, heat: seen.heat, solid: seen.solid }
    };
    ahead.map(dash).collect()
}
