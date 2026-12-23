//! The present lap against another one.

use math::{clamp, wrap_turn, Vec3};
use session::{Jump, Lapped, Note, Reading};
use tb_types::{Lap, LapTimes, Snapshot, DT};
use timing::Pace;
use trace::{Recorder, View};

use super::table::{Kept, Table};

/// The drive so far is kept for its last hour, in ticks.
const REMEMBERED: u64 = 3_600_000;
/// The gap changes once in so many ticks, or nobody could read it.
const GAP_EVERY: u64 = 200;
/// How long the end of a sector is shown.
const SECTOR_SHOWN: u64 = 4000;
/// After its lap the ghost rolls on for so many seconds, and is gone then.
const ROLLS_ON: f64 = 1.0;

/// How solid the ghost is when nothing is near it.
const SOLID: f64 = 0.45;
/// From the ghost to the player's car in m: gone up to here, and all there from here on. Both begin a lap at the same
/// place, and there the ghost would only be in the way.
const GONE: f64 = 4.0;
const THERE: f64 = 12.0;
/// The same from the ghost to the camera, which mustn't end up inside it.
const GONE_AT_EYE: f64 = 3.0;
const THERE_AT_EYE: f64 = 6.0;

/// What a frame shows of it all.
#[derive(Clone, Debug)]
pub struct Shown {
    /// Those of the reading, but with the best lap that the present one goes against.
    pub times: Option<LapTimes>,
    /// By how many ticks the player got here later than the ghost, and below 0 earlier. `None` without a ghost, and on a
    /// lap that gets no time.
    pub gap: Option<f64>,
    /// The sector that ended a moment ago.
    pub sector: Option<SectorEnd>,
    /// The time of the ghost's lap, also once it is through with that and gone. `None` while there is no lap.
    pub against: Option<u64>,
    /// The ghost's car now, and how solid it is from 0 to 1 before `solidity`.
    pub ghost: Option<(Snapshot, f64)>,
}

impl Shown {
    const NOTHING: Shown = Shown { times: None, gap: None, sector: None, against: None, ghost: None };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectorEnd {
    /// From 1 on.
    pub number: u32,
    pub ticks: u64,
    /// The ghost's time in it.
    pub against: Option<u64>,
    /// The lap counts so far.
    pub is_valid: bool,
    /// And no lap before was as quick in this sector.
    pub is_best: bool,
}

/// What a lap goes against, from its first tick to its last.
#[derive(Clone, Debug, Default)]
struct Goal {
    ghost: Option<std::sync::Arc<Kept>>,
    best: Option<u64>,
    sectors: Vec<u64>,
}

/// The lap that the last reading was on, or whatever else the car did.
struct Present {
    epoch: u64,
    /// The tick in which the lap began.
    began: Option<u64>,
    /// How many laps had a time when it began.
    laps: u64,
    goal: Goal,
    /// Looks at the goal's ghost.
    view: Option<View>,
    /// What the lap went against that ended as this one began.
    before: Option<Goal>,
    /// The gap that is shown, and when it was worked out, in `GAP_EVERY`.
    gap: Option<(u64, f64)>,
}

/// It lasts from the first drive of the game to the last.
pub struct Laps {
    /// Of the track in m, or `None` on a road without laps.
    length: Option<f64>,
    /// The number of the car that the latest note is of.
    car: u64,
    /// Of one that the session has, but hasn't told of yet.
    next_car: Option<u64>,
    /// The present drive.
    recorder: Recorder,
    /// Where the car was in it since the present lap began: the place along the track in m, and the time.
    places: Vec<(f64, u64)>,
    /// By the car's number. There are only as many as the player gave the game.
    tables: Vec<(u64, Table)>,
    present: Option<Present>,
}

impl Laps {
    /// `length` is that of the track, and `car` the number of the car that the session starts with.
    pub fn new(length: Option<f64>, car: u64) -> Laps {
        Laps {
            length,
            car,
            next_car: None,
            recorder: Recorder::new(),
            places: Vec::new(),
            tables: Vec::new(),
            present: None,
        }
    }

    /// The session has been given another car, which counts from its next `Jump::Reload` on.
    pub fn expect_car(&mut self, car: u64) {
        self.next_car = Some(car);
    }

    /// All that happened since the last call.
    pub fn hear(&mut self, notes: &[Note]) {
        for note in notes {
            match note {
                Note::Jump(why) => {
                    self.places.clear();
                    if *why == Jump::Reload {
                        self.car = self.next_car.take().unwrap_or(self.car);
                    }
                    // One path has one car.
                    if matches!(why, Jump::Reload | Jump::Start) {
                        self.recorder = Recorder::new();
                    }
                }
                Note::Sample { sample, is_break } => {
                    self.recorder.push(sample, *is_break);
                    self.recorder.forget_before(sample.time.saturating_sub(REMEMBERED));
                    let is_old = self.places.first().is_some_and(|first| sample.time - first.1 > REMEMBERED);
                    if *is_break || is_old {
                        self.places.clear();
                    }
                    if let Some(place) = sample.snapshot.place {
                        self.places.push((place.distance, sample.time));
                    }
                }
                Note::Lap(lap) => {
                    if lap.is_valid {
                        self.keep(lap);
                    }
                    // The next lap began where this one ended.
                    self.places.retain(|place| place.1 >= lap.end);
                }
            }
        }
    }

    /// A lap whose path has a hole can't be driven against, so it only shows as the last one.
    fn keep(&mut self, lap: &Lapped) {
        let from = lap.end - lap.ticks;
        let Some(length) = self.length else { return };
        let Some(path) = self.recorder.path().and_then(|drive| drive.piece(from, lap.end)) else { return };
        let of_lap = self.places.iter().filter(|place| place.1 >= from && place.1 <= lap.end);
        let Some(pace) = Pace::new(length, of_lap.map(|place| (place.0, place.1 - from))) else { return };
        let car = self.car;
        let kept = Kept { ticks: lap.ticks, splits: lap.splits, path, pace };
        match self.tables.iter_mut().find(|table| table.0 == car) {
            Some((_, table)) => table.add(kept),
            None => {
                let mut table = Table::default();
                table.add(kept);
                self.tables.push((car, table));
            }
        }
    }

    fn goal(&self) -> Goal {
        match self.tables.iter().find(|table| table.0 == self.car) {
            Some((_, table)) => Goal {
                ghost: table.best.clone(),
                best: table.best.as_ref().map(|best| best.ticks),
                sectors: table.sectors.clone(),
            },
            None => Goal::default(),
        }
    }

    /// What goes with this reading.
    pub fn follow(&mut self, reading: &Reading) -> Shown {
        let Some(times) = reading.laps else { return Shown::NOTHING };
        let latest = &reading.latest;
        let began = match times.lap {
            Lap::Timed { ticks, .. } => Some(latest.tick.saturating_sub(ticks)),
            _ => None,
        };
        let is_same = self.present.as_ref().is_some_and(|now| now.epoch == latest.epoch && now.began == began);
        if !is_same {
            let goal = self.goal();
            let laps = reading.details.laps;
            let before = match self.present.take() {
                Some(old) if old.laps != laps => Some(old.goal),
                _ => None,
            };
            let view = goal.ghost.as_ref().map(|ghost| View::new(ghost.path.clone()));
            self.present = Some(Present { epoch: latest.epoch, began, laps, goal, view, before, gap: None });
        }
        let Some(present) = &mut self.present else { return Shown::NOTHING };
        let ticks = if let Lap::Timed { ticks, .. } = times.lap { Some(ticks) } else { None };
        present.gap = match (ticks, &present.goal.ghost, latest.place) {
            (Some(ticks), Some(ghost), Some(place)) if reading.details.is_whole => {
                gap(&present.gap, &ghost.pace, ticks, place.distance)
            }
            _ => None,
        };
        let ghost = match (ticks, &present.goal.ghost, &mut present.view) {
            (Some(ticks), Some(ghost), Some(view)) => {
                // The picture is between the last two ticks, and so is the ghost.
                let time = (ticks as f64 - 1.0 + reading.share).max(0.0);
                ghost_at(view, ghost.ticks, time)
            }
            _ => None,
        };
        Shown {
            times: Some(LapTimes { best: present.goal.best, ..times }),
            gap: present.gap.map(|gap| gap.1),
            sector: sector(present, reading, &times),
            against: ticks.and(present.goal.ghost.as_ref()).map(|ghost| ghost.ticks),
            ghost,
        }
    }
}

/// The one from before, or a new one if it is time.
fn gap(before: &Option<(u64, f64)>, pace: &Pace, ticks: u64, distance: f64) -> Option<(u64, f64)> {
    let turn = ticks / GAP_EVERY;
    match before {
        Some(gap) if gap.0 == turn => Some(*gap),
        _ => Some((turn, ticks as f64 - pace.ticks_at(distance))),
    }
}

/// `time` is since its lap began, in ticks.
fn ghost_at(view: &mut View, ticks: u64, time: f64) -> Option<(Snapshot, f64)> {
    let start = view.path().start() as f64;
    let mut car = view.at(start + time).snapshot;
    let beyond = (time - ticks as f64).max(0.0) * DT;
    if beyond >= ROLLS_ON {
        return None;
    }
    car.body.position += car.body.velocity * beyond;
    for wheel in &mut car.wheels {
        wheel.angle = wrap_turn(wheel.angle + wheel.spin * beyond);
    }
    Some((car, 1.0 - beyond / ROLLS_ON))
}

fn sector(present: &Present, reading: &Reading, times: &LapTimes) -> Option<SectorEnd> {
    let Lap::Timed { ticks, is_valid, .. } = times.lap else { return None };
    let current = reading.details.current.as_slice();
    // Right after the line, it is the last sector of the lap before.
    let (splits, since, goal, is_valid) = if current.is_empty() {
        let last = times.last?;
        (reading.details.last.as_slice(), ticks, present.before.as_ref()?, last.is_valid)
    } else {
        (current, ticks.saturating_sub(current.iter().sum()), &present.goal, is_valid)
    };
    let index = splits.len().checked_sub(1)?;
    if since >= SECTOR_SHOWN {
        return None;
    }
    let against = goal.ghost.as_ref().and_then(|ghost| ghost.splits.as_slice().get(index).copied());
    let is_best = is_valid && goal.sectors.get(index).is_none_or(|best| splits[index] < *best);
    Some(SectorEnd { number: index as u32 + 1, ticks: splits[index], against, is_valid, is_best })
}

/// How solid to draw a ghost that is `there` according to `Shown`: less, the nearer it is to the player's car and to the
/// camera. `eye` is where the camera is, if that is known.
pub fn solidity(there: f64, ghost: Vec3, car: Vec3, eye: Option<Vec3>) -> f64 {
    let beside = clamp(((ghost - car).length() - GONE) / (THERE - GONE), 0.0, 1.0);
    let ahead = eye.map_or(1.0, |eye| {
        clamp(((ghost - eye).length() - GONE_AT_EYE) / (THERE_AT_EYE - GONE_AT_EYE), 0.0, 1.0)
    });
    SOLID * there * beside.min(ahead)
}
