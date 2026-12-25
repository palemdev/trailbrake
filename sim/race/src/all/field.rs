//! What changes in a race.

use sim::{Observer, Presence, State, Together};
use tb_types::{ControlInput, Snapshot, TrackPoint};

use super::digest::Digest;
use super::progress::Progress;
use super::race::RESULTS_AFTER;
use super::Wish;

/// A third fault within so many ticks puts a car out, as it ends a single drive.
const FAULT_WINDOW: u64 = 10_000;

/// See the top of the crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Lights,
    Racing,
    Over,
    Ended,
}

/// How a car finished.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finish {
    /// Since the lights went out.
    pub ticks: u64,
    /// How far past the line it was then in m, which decides between two in the same tick.
    pub past: f64,
    /// The laps that it had done.
    pub laps: u32,
}

/// What a car is up to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fate {
    /// There is no car at this place.
    Empty,
    /// On the brakes, until the lights go out.
    Held,
    Racing,
    /// Off the road since this tick, until there is a place for it.
    Waiting { since: u64 },
    /// Its place is fixed. It may drive on, and leaves the road with the first fault.
    Finished(Finish),
    /// Off the road for good.
    Out,
}

/// One car in the race.
#[derive(Clone, Debug)]
pub struct Runner {
    pub(super) fate: Fate,
    pub(super) is_on_road: bool,
    pub(super) progress: Progress,
    /// Where it was last on the asphalt with all wheels, in m since the line at the start of the race.
    pub(super) good: f64,
    /// The ticks of the last two faults, the older one first.
    pub(super) recent_faults: [Option<u64>; 2],
    pub(super) snapshot: Snapshot,
    pub(super) observer: Observer,
}

impl Runner {
    pub fn fate(&self) -> Fate {
        self.fate
    }

    /// Whether others can see and touch it. Else its snapshot is from when it was last there.
    pub fn is_on_road(&self) -> bool {
        self.is_on_road
    }

    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    /// From the end of the last tick. Being put back begins a new epoch.
    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn place(&self) -> Option<TrackPoint> {
        self.snapshot.place
    }

    pub(super) fn fault(&mut self, tick: u64) {
        self.is_on_road = false;
        if matches!(self.fate, Fate::Finished(_)) {
            return;
        }
        let is_third = self.recent_faults[0].is_some_and(|first| tick - first <= FAULT_WINDOW);
        self.recent_faults = [self.recent_faults[1], Some(tick)];
        self.fate = if is_third { Fate::Out } else { Fate::Waiting { since: tick } };
    }
}

/// The whole race as it is between two ticks.
pub struct Field {
    pub(super) tick: u64,
    pub(super) phase: Phase,
    /// The tick in which the phase began.
    pub(super) since: u64,
    pub(super) lights_out: u64,
    /// Somebody has done all laps.
    pub(super) is_flag_out: bool,
    /// When the first of those who are awaited finished.
    pub(super) first_home: Option<u64>,
    pub(super) runners: Vec<Runner>,
    pub(super) states: Vec<State>,
    pub(super) has_left: Vec<bool>,
    // Made anew in each tick.
    pub(super) inputs: Vec<ControlInput>,
    pub(super) presences: Vec<Presence>,
    pub(super) together: Together,
    /// Kept in order from tick to tick, which decides nothing.
    pub(super) order: Vec<usize>,
    /// Of the track in m.
    pub(super) length: f64,
}

impl Field {
    pub(super) fn new(runners: Vec<Runner>, states: Vec<State>, grid: &[usize], length: f64) -> Field {
        let count = runners.len();
        let mut order = grid.to_vec();
        order.reserve_exact(count - grid.len());
        Field {
            tick: 0,
            phase: Phase::Ready,
            since: 0,
            lights_out: 0,
            is_flag_out: false,
            first_home: None,
            runners,
            states,
            has_left: vec![false; count],
            inputs: vec![ControlInput::NONE; count],
            presences: vec![Presence::Absent; count],
            together: Together::new(count),
            order,
            length,
        }
    }

    /// Since the lights came on.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Since the lights went out, in ticks. It is 0 before that.
    pub fn time(&self) -> u64 {
        if self.lights_out == 0 { 0 } else { self.tick - self.lights_out }
    }

    /// 3 s after the race is over for all who are awaited.
    pub fn are_results_open(&self) -> bool {
        match self.phase {
            Phase::Over => self.tick - self.since >= RESULTS_AFTER,
            phase => phase == Phase::Ended,
        }
    }

    /// One for each place.
    pub fn runners(&self) -> &[Runner] {
        &self.runners
    }

    /// The cars' physics, one for each place. That of a car that isn't on the road is from when it was.
    pub fn states(&self) -> &[State] {
        &self.states
    }

    /// Who hit whom in the last tick, what each car felt, and its tow.
    pub fn together(&self) -> &Together {
        &self.together
    }

    /// The places of all cars from the first to the last. Finished cars go by their laps and then by their time, others by
    /// their progress. One that still drives is ahead of a finished one if it will have more laps at the line. Those that
    /// are out come last, by progress.
    pub fn order(&self) -> &[usize] {
        &self.order
    }

    /// Over all that the next tick goes by.
    pub fn hash(&self) -> u64 {
        let mut digest = Digest::new();
        for word in [self.tick, self.phase as u64, self.since, self.lights_out, self.is_flag_out as u64] {
            digest.add(word);
        }
        digest.add(self.first_home.map_or(0, |tick| tick + 1));
        for (place, runner) in self.runners.iter().enumerate() {
            // It names every field, so that a new one can't be forgotten. The observer only counts the snapshots' epochs
            // and turns the wheels for the picture.
            let Runner { fate, is_on_road, progress, good, recent_faults, snapshot, observer: _ } = runner;
            match *fate {
                Fate::Empty => digest.add(0),
                Fate::Held => digest.add(1),
                Fate::Racing => digest.add(2),
                Fate::Waiting { since } => [3, since].iter().for_each(|word| digest.add(*word)),
                Fate::Finished(Finish { ticks, past, laps }) => {
                    [4, ticks, past.to_bits(), laps as u64].iter().for_each(|word| digest.add(*word));
                }
                Fate::Out => digest.add(5),
            }
            digest.add(*is_on_road as u64 + 2 * self.has_left[place] as u64);
            progress.words().iter().for_each(|word| digest.add(*word));
            digest.add_float(*good);
            recent_faults.iter().for_each(|fault| digest.add(fault.map_or(0, |tick| tick + 1)));
            digest.add(snapshot.epoch);
            digest.add(sim::hash(&self.states[place]));
        }
        digest.value()
    }

    pub(super) fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.since = self.tick;
    }

    pub(super) fn take_wish(&mut self, place: usize, wish: Wish) {
        let runner = &mut self.runners[place];
        match (wish, runner.fate) {
            (Wish::None, _) | (_, Fate::Empty) => {}
            (Wish::PutBack | Wish::Away, Fate::Racing) => {
                runner.fate = Fate::Waiting { since: self.tick };
                runner.is_on_road = false;
            }
            (Wish::PutBack | Wish::Away, _) => {}
            (Wish::Leave, fate) => {
                if !matches!(fate, Fate::Finished(_)) {
                    runner.fate = Fate::Out;
                }
                runner.is_on_road = false;
                self.has_left[place] = true;
            }
        }
    }

    /// What was asked for so far moves no gear any more.
    pub(super) fn forget_shifts(&mut self, place: usize, given: &ControlInput) {
        let powertrain = &mut self.states[place].powertrain;
        (powertrain.seen_up, powertrain.seen_down) = (given.shift_up, given.shift_down);
    }
}
