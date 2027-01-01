//! What the game is doing, for the agent.

use tb_text::{read_leniently, Writer};
use tb_types::Weather;

use super::VERSION;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Now {
    /// When this was written, in seconds since 1970. The game counts as closed if that is long ago.
    pub time: u64,
    pub program: String,
    /// Names of files, without the folder and the ending.
    pub track: String,
    pub car: String,
    pub weather: Weather,
    /// The player reads speeds in miles per hour, and else in km/h.
    pub is_mph: bool,
    /// The player lets the agent see laps and set exercises.
    pub is_agent_on: bool,
    /// The plan whose exercise runs, and its number there from 1 on.
    pub running: Option<(String, u32)>,
}

const ON: [&str; 2] = ["off", "on"];
const SPEEDS: [&str; 2] = ["km/h", "mph"];
/// The year 9999.
const LAST_TIME: f64 = 253_402_300_799.0;

impl Now {
    pub fn text(&self) -> String {
        let mut to = Writer::new();
        to.number("game", "version", VERSION);
        to.number("game", "time", self.time as f64);
        to.words("game", "program", &self.program);
        to.words("game", "track", &self.track);
        to.words("game", "car", &self.car);
        to.words("game", "weather", self.weather.name());
        to.words("game", "speeds", SPEEDS[self.is_mph as usize]);
        to.words("game", "agent", ON[self.is_agent_on as usize]);
        if let Some((plan, number)) = &self.running {
            to.words("game", "plan", plan);
            to.number("game", "exercise", f64::from(*number));
        }
        to.finish("What Trailbrake is doing, for the player's AI agent.")
    }

    /// Takes any text. The agent counts as off if that can't be read.
    pub fn read(text: &str) -> Now {
        read_leniently(text, |from| {
            let mut words = |name: &str| from.words_if("game", name).unwrap_or_default();
            let (program, track, car, plan) = (words("program"), words("track"), words("car"), words("plan"));
            // A game from before there was any other doesn't say it.
            let weather = Weather::named(&words("weather")).unwrap_or(Weather::Dry);
            let number = from.number_or("game", "exercise", 0.0, 0.0, super::MOST_EXERCISES as f64) as u32;
            Now {
                time: from.number_or("game", "time", 0.0, 0.0, LAST_TIME) as u64,
                program,
                track,
                car,
                weather,
                is_mph: from.choice_or("game", "speeds", &SPEEDS, 0) == 1,
                is_agent_on: from.choice_or("game", "agent", &ON, 0) == 1,
                running: if plan.is_empty() || number == 0 { None } else { Some((plan, number)) },
            }
        })
        .value
    }
}
