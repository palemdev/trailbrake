//! A film that plays: which moment is shown. It knows no pictures and no pages.

use tb_types::{Lap, DT};
use trace::{Sample, View};

use super::list::Film;

/// Back to a lap's beginning, unless it has only just begun. In ticks.
const JUST_BEGUN: f64 = 2000.0;

/// All times are in ticks since the film's beginning.
pub struct Playing {
    view: View,
    car_name: String,
    /// Where laps begin and end, from the film's own beginning on.
    marks: Vec<f64>,
    is_lap: bool,
    has_track: bool,
    last_sector: u32,
    /// In the path's time.
    start: f64,
    length: f64,
    time: f64,
    moves: bool,
    /// The ticks around the present time. Their epochs are those of the picture.
    previous: Sample,
    latest: Sample,
    /// The path's own epoch, and that of the picture, which also changes with every leap.
    seen_epoch: u64,
    epoch: u64,
}

impl Playing {
    /// It begins at once.
    pub fn new(film: Film) -> Playing {
        let Film { path, car_name, laps, has_track, .. } = film;
        let start = path.start() as f64;
        let length = path.end() as f64 - start;
        let mut marks = vec![0.0];
        for lap in &laps {
            for time in [lap.start as f64 - start, lap.end as f64 - start] {
                if time > marks[marks.len() - 1] && time < length {
                    marks.push(time);
                }
            }
        }
        let is_lap = laps.len() == 1 && laps[0].start == path.start() && laps[0].end == path.end();
        let mut view = View::new(path);
        let last = if length >= 1.0 { view.at(start + length - 1.0).lap } else { Lap::None };
        let last_sector = if let Lap::Timed { sector, .. } = last { sector } else { 0 };
        let first = view.at(start);
        let seen_epoch = first.snapshot.epoch;
        let mut playing = Playing {
            view,
            car_name,
            marks,
            is_lap,
            has_track,
            last_sector,
            start,
            length,
            time: 0.0,
            moves: true,
            previous: first,
            latest: first,
            seen_epoch,
            epoch: 1,
        };
        playing.look();
        playing
    }

    fn look(&mut self) {
        let latest = self.time.ceil().min(self.length);
        self.latest = self.view.at(self.start + latest);
        // Also at a whole tick, since a lap's last one is already at the beginning of the next lap.
        self.previous = self.view.at(self.start + (latest - 1.0).max(0.0));
        // Where the car leaps in between, there is nothing to blend.
        if self.previous.snapshot.epoch != self.latest.snapshot.epoch {
            self.previous = self.latest;
        }
        if self.latest.snapshot.epoch != self.seen_epoch {
            self.seen_epoch = self.latest.snapshot.epoch;
            self.epoch += 1;
        }
        self.latest.snapshot.epoch = self.epoch;
        self.previous.snapshot.epoch = self.epoch;
    }

    /// Unless it is stopped. At the end it stops.
    pub fn go_on(&mut self, seconds: f64) {
        if self.moves {
            self.time = (self.time + seconds / DT).min(self.length);
            self.moves = self.time < self.length;
            self.look();
        }
    }

    /// Without the way there, so the cameras begin afresh.
    pub fn leap(&mut self, time: f64) {
        self.time = math::clamp(time, 0.0, self.length);
        self.epoch += 1;
        self.look();
    }

    pub fn stop(&mut self) {
        self.moves = false;
    }

    /// Stops or goes on. From the end it begins again.
    pub fn toggle(&mut self) {
        self.moves = !self.moves;
        if self.moves && self.time >= self.length {
            self.leap(0.0);
        }
    }

    /// To where this lap begins, or the one before if this one has only just begun.
    pub fn back(&mut self) {
        let before = self.marks.iter().filter(|mark| **mark + JUST_BEGUN < self.time).last();
        self.leap(before.copied().unwrap_or(0.0));
    }

    /// To where the next lap begins.
    pub fn on(&mut self) {
        if let Some(next) = self.marks.iter().find(|mark| **mark > self.time).copied() {
            self.leap(next);
        }
    }

    pub fn time(&self) -> f64 {
        self.time
    }

    pub fn length(&self) -> f64 {
        self.length
    }

    pub fn moves(&self) -> bool {
        self.moves
    }

    /// It is a lap from line to line, and not a drive.
    pub fn is_lap(&self) -> bool {
        self.is_lap
    }

    /// On the plane there are no laps.
    pub fn has_track(&self) -> bool {
        self.has_track
    }

    pub fn car_name(&self) -> &str {
        &self.car_name
    }

    /// The ticks before and after the present time.
    pub fn around(&self) -> (&Sample, &Sample) {
        (&self.previous, &self.latest)
    }

    /// The clock. At the end of a lap, it shows that one's time, and not that the next one has begun.
    pub fn lap(&self) -> Lap {
        match (self.previous.lap, self.latest.lap) {
            (_, Lap::Timed { ticks, .. }) if ticks > 0 || !self.is_lap || self.time < 1.0 => self.latest.lap,
            (Lap::Timed { sector, is_valid, .. }, Lap::Timed { .. }) => {
                Lap::Timed { ticks: self.length as u64, sector: sector.max(self.last_sector), is_valid }
            }
            (_, lap) => lap,
        }
    }

    /// How far it is from the one to the other, 0 to 1.
    pub fn share(&self) -> f64 {
        if self.time == self.time.floor() { 1.0 } else { self.time - self.time.floor() }
    }
}
