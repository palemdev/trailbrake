//! The car with a setup: from the text of its file to what the session takes.

use crate::complain;
use replay::CarFile;
use setups::{Dressed, Setups};
use sim::Car;
use std::thread;
use std::time::{Duration, Instant};
use store::Store;
use tb_types::{CarInfo, Weather};

/// How long the first drive waits for the setup of the last game. The note that names it has been read while the track was
/// loading, and its file is a small one.
const RECALL_MS: u64 = 500;

/// What a setup changes. The shapes of the car stay.
pub struct Worn {
    pub car: Car,
    /// `None` if it is too long for a recording.
    pub file: Option<CarFile>,
    pub info: CarInfo,
}

impl Worn {
    /// On the tyres for this weather. The setups give only what makes a car, so an error would be a bug, and the car stays as it is.
    pub fn of(dressed: &Dressed, weather: Weather) -> Result<Worn, String> {
        let car = car_file::parse_car(&dressed.text).map_err(|error| format!("the setup makes no car: {error}"))?.for_weather(weather);
        let info = sim::info_in(&car, weather);
        Ok(Worn { car, file: CarFile::new(&dressed.text), info })
    }
}

/// The car that the first drive begins with: `own` with the setup of the last game, if it had one. What comes too late, the
/// car gets on the start screen.
pub fn first(own: Worn, weather: Weather, setups: &mut Setups, store: &Store) -> Worn {
    let began = Instant::now();
    loop {
        if let Some(dressed) = setups.pass(store, true) {
            return match Worn::of(&dressed, weather) {
                Ok(worn) => worn,
                Err(message) => {
                    complain(&message);
                    own
                }
            };
        }
        if !setups.is_recalling() || began.elapsed() >= Duration::from_millis(RECALL_MS) {
            return own;
        }
        store.turn();
        thread::sleep(Duration::from_millis(1));
    }
}
