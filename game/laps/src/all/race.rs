//! The present lap against another one.

use math::{clamp, wrap_turn, Vec3};
use session::{Jump, Lapped, Note, PracticeNow, Reading};
use std::sync::Arc;
use store::Store;
use tb_types::{Lap, LapTimes, Snapshot, Weather, DT};
use timing::Pace;
use trace::{Recorder, View};

use lap_head::{Car, Head, Rules};
use super::piece::{Compared, Piece, Stretch};
use super::table::{Goal, Kept, Rival, Table};

/// The drive so far is kept for its last hour, in ticks.
const REMEMBERED: u64 = 3_600_000;
/// Places older than that go once they are older by so much more, in ticks.
const FORGOTTEN_AT_ONCE: u64 = 60_000;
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
    /// By how many ticks the player got here later than the ghost, and below 0 earlier. `None` without a ghost, with one
    /// from an earlier version, and on a lap that gets no time.
    pub gap: Option<f64>,
    /// The sector that ended a moment ago.
    pub sector: Option<SectorEnd>,
    /// What the ghost's lap is and its time, also once it is through with that and gone. `None` while there is no lap. In
    /// the lead-in of an exercise, it is what the attempt will go against.
    pub against: Option<(Rival, u64)>,
    /// The ghost's car now, and how solid it is from 0 to 1 before `solidity`.
    pub ghost: Option<(Snapshot, f64)>,
}

impl Shown {
    pub const NOTHING: Shown = Shown { times: None, gap: None, sector: None, against: None, ghost: None };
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

/// A track with laps.
#[derive(Clone, Debug, PartialEq)]
pub struct Road {
    /// Of its file, without the folder and the ending.
    pub name: String,
    /// See `number_of_track`.
    pub number: u64,
    /// Of the centreline once round, in m.
    pub length: f64,
    /// The same for all of the game's laps, since a drive never changes it.
    pub weather: Weather,
}

/// For a lap that ends now.
#[derive(Clone, Debug, Default)]
pub struct Now {
    /// Since 1970.
    pub seconds: u64,
    /// The same for a file's name, such as `2026-12-23-141502Z`.
    pub stamp: String,
}

/// It lasts from the first drive of the game to the last.
pub struct Laps {
    /// `None` on a road without laps.
    pub(super) road: Option<Road>,
    /// `sim::physics` of the weather, and the program's name for the files.
    pub(super) physics: u64,
    program: String,
    /// The car that the latest note is of.
    pub(super) car: Arc<Car>,
    /// One that the session has, but hasn't told of yet.
    next_car: Option<Arc<Car>>,
    /// The present drive, and the laps in it that got a time.
    pub(super) recorder: Recorder,
    pub(super) lapped: Vec<Lapped>,
    /// Where the car was in it since the present lap began: the place along the track in m, and the time.
    places: Vec<(f64, u64)>,
    /// One for each name of a car. There are only as many as the player gave the game.
    pub(super) tables: Vec<Table>,
    present: Option<Present>,
    piece: Piece,
}

impl Laps {
    /// `car` is the one that the session starts with.
    pub fn new(road: Option<Road>, car: Arc<Car>, physics: u64, program: &str) -> Laps {
        let mut laps = Laps {
            road,
            physics,
            program: String::from(program),
            car: car.clone(),
            next_car: None,
            recorder: Recorder::new(),
            lapped: Vec::new(),
            places: Vec::new(),
            tables: Vec::new(),
            present: None,
            piece: Piece::new(),
        };
        laps.meet(&car);
        laps
    }

    fn meet(&mut self, car: &Car) {
        if let Some(road) = &self.road {
            if self.tables.iter().all(|table| table.car != car.name) {
                self.tables.push(Table::new(&road.name, &car.name));
            }
        }
    }

    /// The session has been given another car, or this one with another setup. It counts from the next `Jump::Reload` on.
    pub fn expect_car(&mut self, car: Arc<Car>) {
        self.meet(&car);
        self.next_car = Some(car);
    }

    /// Another session takes the place of the one so far, whose notes have all been heard. It begins with the car that the
    /// old one was given last.
    pub fn change_session(&mut self) {
        self.car = self.next_car.take().unwrap_or(self.car.clone());
    }

    /// The car that the session was given last.
    pub fn last_car(&self) -> &Arc<Car> {
        self.next_car.as_ref().unwrap_or(&self.car)
    }

    /// `None` on a road without laps.
    pub(super) fn rules(&self) -> Option<Rules> {
        self.road.as_ref().map(|road| Rules { weather: road.weather, physics: self.physics, car: self.car.number, track: road.number })
    }

    pub(super) fn table(&self) -> Option<&Table> {
        self.tables.iter().find(|table| table.car == self.car.name)
    }

    pub(super) fn table_mut(&mut self) -> Option<&mut Table> {
        let name = &self.car.name;
        self.tables.iter_mut().find(|table| table.car == *name)
    }

    /// All that happened since the last call.
    pub fn hear(&mut self, notes: &[Note], now: &Now) {
        for note in notes {
            match note {
                Note::Jump(why) => {
                    self.places.clear();
                    if *why == Jump::Reload {
                        self.car = self.next_car.take().unwrap_or(self.car.clone());
                    }
                    // One path has one car.
                    if matches!(why, Jump::Reload | Jump::Start) {
                        self.recorder = Recorder::new();
                        self.lapped.clear();
                    }
                }
                Note::Sample { sample, is_break } => {
                    self.recorder.push(sample, *is_break);
                    let first = sample.time.saturating_sub(REMEMBERED);
                    self.recorder.forget_before(first);
                    self.lapped.retain(|lap| lap.end >= first);
                    if *is_break {
                        self.places.clear();
                    }
                    // Not in each call, since the others move up.
                    if self.places.first().is_some_and(|place| place.1 + FORGOTTEN_AT_ONCE < first) {
                        self.places.retain(|place| place.1 >= first);
                    }
                    if let Some(place) = sample.snapshot.place {
                        self.places.push((place.distance, sample.time));
                    }
                }
                Note::Lap(lap) => {
                    self.lapped.push(*lap);
                    if lap.is_valid {
                        self.keep(lap, now);
                    }
                    // The next lap began where this one ended.
                    self.places.retain(|place| place.1 >= lap.end);
                }
                Note::Piece { sample, is_break } => self.piece.see(sample, *is_break),
                Note::Practice(note) => self.piece.hear(note, self.road.as_ref().map_or(0.0, |road| road.length)),
                Note::Begun | Note::Hit(_) => {}
            }
        }
    }

    /// A lap whose path has a hole can't be driven against, so it only shows as the last one.
    fn keep(&mut self, lap: &Lapped, now: &Now) {
        let from = lap.end - lap.ticks;
        let (Some(road), Some(rules)) = (&self.road, self.rules()) else { return };
        let Some(path) = self.recorder.path().and_then(|drive| drive.piece(from, lap.end)) else { return };
        let of_lap = self.places.iter().filter(|place| place.1 >= from && place.1 <= lap.end);
        let Some(pace) = Pace::new(road.length, of_lap.map(|place| (place.0, place.1 - from))) else { return };
        let head = Head {
            rules,
            track: road.name.clone(),
            car: Car::clone(&self.car),
            setup_name: self.car.setup_name(),
            program: self.program.clone(),
            time: now.seconds,
            ticks: lap.ticks,
            splits: lap.splits.as_slice().to_vec(),
            aids: lap.aids,
            is_automatic: lap.is_automatic,
        };
        let kept = Kept { ticks: lap.ticks, splits: lap.splits, path, pace };
        if let Some(table) = self.table_mut() {
            table.add(head, kept, &now.stamp);
        }
    }

    fn goal(&self) -> Goal {
        match (self.table(), self.rules()) {
            (Some(table), Some(rules)) => table.goal(rules),
            _ => Goal::default(),
        }
    }

    /// The time in ticks of what the present lap goes against: the ghost's, or else the best one. Until a lap begins it is
    /// that of the next one, which changes when the files have been read. `epoch` is that of the latest reading.
    pub fn time_to_beat(&self, epoch: u64) -> Option<u64> {
        match &self.present {
            Some(present) if present.epoch == epoch && present.began.is_some() => present.goal.time(),
            _ => self.goal().time(),
        }
    }

    /// Once per frame, for the files. Whatever comes from them counts from the next lap on.
    pub fn pass(&mut self, store: &Store) {
        let (rules, length) = (self.rules(), self.road.as_ref().map_or(0.0, |road| road.length));
        let name = self.car.name.clone();
        for table in &mut self.tables {
            let rules = if table.car == name { rules } else { None };
            table.pass(store, rules, length);
        }
    }

    /// Some lap isn't on the disk yet. The game has to pass on until it is.
    pub fn is_saving(&self) -> bool {
        self.tables.iter().any(|table| table.is_saving())
    }

    /// What the player has to hear about the files, only once.
    pub fn take_notice(&mut self) -> Option<String> {
        self.tables.iter_mut().find_map(|table| table.take_notice())
    }

    /// The attempts that ended since the last call: the number of the exercise, see `session::Beginning`, that of the attempt,
    /// and its path as a file. 0 is the drive that the exercise was made of. Those of exercises that nobody wants are dropped.
    pub fn take_attempts(&mut self, is_wanted: impl Fn(u32) -> bool) -> Vec<(u32, u32, Vec<u8>)> {
        // The drives of one exercise have one weather, but a lap that one is compared with may have another.
        let head = self.road.as_ref().map_or(String::new(), |road| format!("[attempt]\nweather = {}\n", road.weather.name()));
        let ended = self.piece.take_ended().into_iter().filter(|(lesson, _, _)| is_wanted(*lesson));
        ended.filter_map(|(lesson, number, path)| Some((lesson, number, trace::file::write(&head, &path)?))).collect()
    }

    /// Of the exercise: how the attempt of this number, if it is the last one, and the first drive from its start got from each
    /// of these places to the next. They are in m after the start, and rise.
    pub fn stretches(&self, number: u32, borders: &[f64]) -> Option<(Vec<Stretch>, Vec<Stretch>)> {
        self.piece.stretches(number, borders)
    }

    /// What goes with this reading.
    pub fn follow(&mut self, reading: &Reading) -> Shown {
        self.follow_ahead(reading, 0.0)
    }

    /// The same, but in an exercise the ghost sets off so many ticks before the driver and loses that until the end, so that it
    /// can be seen.
    pub fn follow_ahead(&mut self, reading: &Reading, head_start: f64) -> Shown {
        if let PracticeNow::On(now) = &reading.practice {
            let Compared { gap, against, ghost } = self.piece.follow(now, reading.share, head_start);
            let against = against.map(|(number, ticks)| (Rival::Attempt(number), ticks));
            return Shown { gap, against, ghost, ..Shown::NOTHING };
        }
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
            let view = goal.ghost.as_ref().map(|(_, ghost)| View::new(ghost.path.clone()));
            self.present = Some(Present { epoch: latest.epoch, began, laps, goal, view, before, gap: None });
        }
        let Some(present) = &mut self.present else { return Shown::NOTHING };
        let ticks = if let Lap::Timed { ticks, .. } = times.lap { Some(ticks) } else { None };
        present.gap = match (ticks, present.goal.measure(), latest.place) {
            (Some(ticks), Some(ghost), Some(place)) if reading.details.is_whole => {
                // A car that rolls back over the line is at the end of the track, but on the same lap.
                let length = self.road.as_ref().map_or(0.0, |road| road.length);
                let is_behind = reading.details.current.as_slice().is_empty() && place.distance > 0.5 * length;
                gap(&present.gap, &ghost.pace, ticks, if is_behind { 0.0 } else { place.distance })
            }
            _ => None,
        };
        let ghost = match (ticks, &present.goal.ghost, &mut present.view) {
            (Some(ticks), Some((_, ghost)), Some(view)) => {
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
            against: ticks.and(present.goal.ghost.as_ref()).map(|(rival, ghost)| (*rival, ghost.ticks)),
            ghost,
        }
    }
}

/// The one from before, or a new one if it is time.
pub(super) fn gap(before: &Option<(u64, f64)>, pace: &Pace, ticks: u64, distance: f64) -> Option<(u64, f64)> {
    let turn = ticks / GAP_EVERY;
    match before {
        Some(gap) if gap.0 == turn => Some(*gap),
        _ => Some((turn, ticks as f64 - pace.ticks_at(distance))),
    }
}

/// `time` is since its lap began, in ticks. The path may go on beyond that.
pub(super) fn ghost_at(view: &mut View, ticks: u64, time: f64) -> Option<(Snapshot, f64)> {
    let start = view.path().start() as f64;
    let mut car = view.at(start + time.min(ticks as f64)).snapshot;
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
    let against = goal.measure().and_then(|ghost| ghost.splits.as_slice().get(index).copied());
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
