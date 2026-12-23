//! Drivers for tests, in place of the devices.

use play::{Command, RawInput, Snapshot, Source};
use s2_powertrain::PowertrainParams;

/// The scripts start over after this many seconds.
const ROUND: f64 = 24.0;
/// Between two shifts.
const SHIFT_PAUSE: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Script {
    /// Launches, shifts up through the gears, brakes, turns left and right, and stops. Then comes a reset and a pause.
    Drive,
    /// The same with a reset, a pause or another camera every few frames.
    Restless,
}

impl Script {
    pub fn named(name: &str) -> Option<Script> {
        match name {
            "drive" => Some(Script::Drive),
            "restless" => Some(Script::Restless),
            _ => None,
        }
    }
}

pub struct Driver {
    script: Script,
    /// Seconds up to the last frame.
    before: f64,
    frames: u64,
    raw: RawInput,
    shifted_at: f64,
}

impl Driver {
    pub fn new(script: Script) -> Driver {
        let raw = RawInput { source: Source::Gamepad, ..RawInput::NONE };
        Driver { script, before: 0.0, frames: 0, raw, shifted_at: 0.0 }
    }

    /// What the driver does `seconds` after the start, going by what the car did last.
    pub fn next(&mut self, seconds: f64, latest: &Snapshot, params: &PowertrainParams, commands: &mut Vec<Command>) -> RawInput {
        let phase = seconds % ROUND;
        (self.raw.steering, self.raw.throttle, self.raw.brake) = if phase < 10.0 {
            (0.0, 1.0, 0.0)
        } else if phase < 12.0 {
            (0.0, 0.0, 0.7)
        } else if phase < 15.0 {
            (0.4, 0.4, 0.0)
        } else if phase < 18.0 {
            (-0.4, 0.4, 0.0)
        } else {
            (0.0, 0.0, 0.8)
        };
        self.shift(seconds, latest, params);
        match self.script {
            Script::Drive => {
                for (at, command) in [
                    (5.0, Command::NextCamera),
                    (22.0, Command::Reset),
                    (23.0, Command::TogglePause),
                    (23.5, Command::TogglePause),
                ] {
                    if self.has_reached(at, seconds) {
                        commands.push(command);
                    }
                }
            }
            Script::Restless => match self.frames % 40 {
                10 | 17 => commands.push(Command::TogglePause),
                25 => commands.push(Command::NextCamera),
                33 => commands.push(Command::Reset),
                _ => {}
            },
        }
        self.before = seconds;
        self.frames += 1;
        self.raw
    }

    /// Whether `at` of this round came since the last frame.
    fn has_reached(&self, at: f64, seconds: f64) -> bool {
        let due = seconds - seconds % ROUND + at;
        self.before < due && due <= seconds
    }

    fn shift(&mut self, seconds: f64, latest: &Snapshot, params: &PowertrainParams) {
        let powertrain = &latest.state.powertrain;
        if seconds - self.shifted_at < SHIFT_PAUSE {
            return;
        }
        let revs = powertrain.engine_speed / params.speed_limit;
        if revs > 0.93 && powertrain.gear < params.gear_ratios.len() as i32 {
            self.raw.shift_up = self.raw.shift_up.wrapping_add(1);
            self.shifted_at = seconds;
        } else if revs < 0.4 && powertrain.gear > 1 {
            self.raw.shift_down = self.raw.shift_down.wrapping_add(1);
            self.shifted_at = seconds;
        }
    }
}
