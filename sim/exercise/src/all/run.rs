//! One drive through the piece, the first one or an attempt: how far it is, what is wrong with it, and its key speeds.

use math::FORWARD;
use tb_types::Snapshot;

/// The most that the car's place can move in a tick, in m. `timing` says why it is so much.
const REACH: f64 = 5.0;
/// In m/s. Below it a car goes too slowly, and a car that slides backward more slowly may still catch itself.
const CREEPING: f64 = 2.0;
/// So many ticks in a row it may creep.
const PATIENCE: u32 = 1000;
/// In m along the track.
const MOST_BACK: f64 = 10.0;
/// The brake counts from this share of the pedal's way on, and once it has been there for so many ticks.
const BRAKING: f64 = 0.1;
const BRAKES_LAST: u32 = 100;

/// Why a drive through the piece doesn't count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The simulation failed.
    Fault,
    OffTrack,
    /// The car moves more than 90 degrees away from where it points.
    Backwards,
    /// By 10 m along the track.
    CameBack,
    /// For a second.
    TooSlow,
    /// Three times as long as the first drive through, and 10 s more.
    TooLong,
}

/// Where the driver began to brake.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Braking {
    Never,
    /// The pedal was down when the piece began.
    FromTheStart,
    /// In m from the start along the track.
    At(f64),
}

/// What tells two drives through the same piece apart. Speeds are in m/s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keys {
    pub braking: Braking,
    pub lowest_speed: f64,
    /// At the end point, or as far as the car got.
    pub last_speed: f64,
}

/// How a drive got to its furthest place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub ticks: u64,
    pub keys: Keys,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Run {
    /// Of the track once round, in m.
    length: f64,
    /// The car's distance on the track in the last tick that had one.
    place: f64,
    pub(super) ticks: u64,
    /// From the start along the track in m, below 0 behind it.
    pub(super) progress: f64,
    /// The most that `progress` has been, and how the car got there first.
    pub(super) furthest: f64,
    pub(super) mark: Mark,
    keys: Keys,
    /// Ticks in a row in which the car creeps, and in which the pedal is down.
    creeping: u32,
    braking: u32,
    /// `progress` when the pedal went down last. `None` if it was down at the start.
    braked_at: Option<f64>,
}

impl Run {
    /// `start` is the car in the tick before the first one, at `place` on a track of `length`.
    pub(super) fn new(length: f64, place: f64, start: &Snapshot) -> Run {
        let speed = start.body.velocity.length();
        let keys = Keys { braking: Braking::Never, lowest_speed: speed, last_speed: speed };
        Run {
            length,
            place,
            ticks: 0,
            progress: 0.0,
            furthest: 0.0,
            mark: Mark { ticks: 0, keys },
            keys,
            creeping: 0,
            braking: if is_braking(start) { 1 } else { 0 },
            braked_at: None,
        }
    }

    /// Call it for each tick. The first reason that fits, if something is wrong now. It may be asked further after that.
    pub(super) fn after(&mut self, seen: &Snapshot) -> Option<Reason> {
        self.ticks += 1;
        let has_jumped = self.go_on(seen);
        self.note_keys(seen);
        if self.progress > self.furthest {
            self.furthest = self.progress;
            self.mark = Mark { ticks: self.ticks, keys: self.keys };
        }
        let speed = self.keys.last_speed;
        self.creeping = if speed < CREEPING { self.creeping + 1 } else { 0 };
        let ahead = seen.body.orientation.rotate(FORWARD).dot(seen.body.velocity);
        if seen.fault.is_some() {
            Some(Reason::Fault)
        } else if has_jumped || timing::is_off(seen) {
            Some(Reason::OffTrack)
        } else if ahead < 0.0 && speed > CREEPING {
            Some(Reason::Backwards)
        } else if self.furthest - self.progress >= MOST_BACK {
            Some(Reason::CameBack)
        } else if self.creeping >= PATIENCE {
            Some(Reason::TooSlow)
        } else {
            None
        }
    }

    /// Whether the place has jumped. The way there counts all the same.
    fn go_on(&mut self, seen: &Snapshot) -> bool {
        let Some(place) = &seen.place else { return false };
        let step = place.distance - self.place;
        // The short way round, so that the line is nothing special.
        let step = step - self.length * (step / self.length).round();
        self.place = place.distance;
        self.progress += step;
        !(step.abs() <= REACH)
    }

    fn note_keys(&mut self, seen: &Snapshot) {
        let speed = seen.body.velocity.length();
        self.keys.last_speed = speed;
        self.keys.lowest_speed = self.keys.lowest_speed.min(speed);
        if !is_braking(seen) {
            self.braking = 0;
            return;
        }
        if self.braking == 0 {
            self.braked_at = Some(self.progress);
        }
        self.braking = self.braking.saturating_add(1);
        if self.braking >= BRAKES_LAST && self.keys.braking == Braking::Never {
            self.keys.braking = self.braked_at.map_or(Braking::FromTheStart, Braking::At);
        }
    }
}

fn is_braking(seen: &Snapshot) -> bool {
    seen.control.brake > BRAKING
}
