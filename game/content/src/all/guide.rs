//! The racing line on the road, as the player wants to see it: whose line it is, and by which pace it says where to brake.

use crate::files::{making, Making};
use crate::racing::{is_practised, read_circuit};
use driver::Limits;
pub use roadline::Line;
use std::sync::Arc;
use tb_types::Road;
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

    /// `place` is the car's distance along the track in m, and its speed in m/s. `goal` is the time in s of the lap that the
    /// player drives against, unless they are to have this `pace`.
    pub fn dashes(&mut self, amount: Amount, place: (f64, f64), goal: Option<f64>, pace: Option<usize>) -> Vec<Dash> {
        if self.coming.as_ref().is_some_and(|coming| coming.is_done()) {
            self.line = self.coming.take().and_then(|made| made.take().ok()).flatten();
        }
        let Some(line) = self.line.as_ref().filter(|_| amount != Amount::Off) else { return Vec::new() };
        dashes_of(line, pace.unwrap_or_else(|| line.pace_for(goal)), place, amount)
    }
}

/// Its way is that of the dry in every weather, and it brakes for the grip that there is beside the pools. It takes some ms. `None` without a good line of this car for this track.
pub fn line_of_car(car_path: &str, path: &str, track: Track) -> Option<Line> {
    if !is_practised(path, car_path) {
        return None;
    }
    let weather = track.weather();
    let (circuit, [_, _, text]) = read_circuit(Arc::new(track), path, car_path).ok()?;
    let car = car_file::parse_car(&text).ok()?.for_weather(weather);
    Some(Line::new(&circuit, Limits::in_weather(&car, weather)))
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
