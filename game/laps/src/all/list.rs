//! What the pages show of the laps, and watching one again.

use store::{Problem, Store};
use tb_types::{Aids, CarInfo};
use trace::Path;

use super::race::Laps;
use super::table::{Failure, Loading, Opened};

/// A lap in the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Of its file. It names the lap in all calls.
    pub name: String,
    pub ticks: u64,
    pub splits: Vec<u64>,
    pub aids: Aids,
    pub is_automatic: bool,
    /// Empty if the file doesn't say.
    pub setup: String,
    /// In seconds since 1970.
    pub time: u64,
    /// It was driven with the present driving, car and track, so its time compares.
    pub is_current: bool,
    /// The track is the same, so that its car can drive on it.
    pub is_same_track: bool,
    pub is_picked: bool,
    /// The next lap goes against it.
    pub is_ghost: bool,
    /// Its path can't be read.
    pub is_broken: bool,
}

/// All laps of the present car on this track in this weather.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    /// First those that can be compared, and from the quickest on.
    pub lines: Vec<Line>,
    /// The best sectors together, if there is a lap for each.
    pub ideal: Option<u64>,
    pub is_reading: bool,
    /// Files that are damaged or no laps, and those of newer versions of the game.
    pub unreadable: usize,
    pub newer: usize,
    /// Those that were too many to be read.
    pub unread_files: usize,
}

/// A lap or a drive to watch.
#[derive(Clone, Debug)]
pub struct Film {
    pub path: Path,
    pub car: CarInfo,
    /// Of the car's file.
    pub car_name: String,
    /// The laps in it that got a time, in order.
    pub laps: Vec<Timed>,
    pub has_track: bool,
}

/// In the time of the path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timed {
    pub start: u64,
    pub end: u64,
    pub is_valid: bool,
}

/// A film on its way from the disk.
pub struct Opening {
    loading: Option<Loading>,
    length: f64,
    name: String,
    /// Without a folder, the disk stays busy forever.
    can_wait: bool,
    /// The disk had too much to do, and will have less.
    is_put_off: bool,
}

impl Opening {
    /// `None` until it is there, or it is known why not. Only the first time after that.
    pub fn take(&mut self) -> Option<Result<Film, String>> {
        match self.loading.take()?.pass(self.length) {
            Ok(loading) => {
                self.loading = Some(loading);
                None
            }
            Err(Ok(Opened { head, kept })) => {
                let laps = vec![Timed { start: kept.path.start(), end: kept.path.end(), is_valid: true }];
                Some(Ok(Film { path: kept.path, car: head.car.info, car_name: head.car.name, laps, has_track: true }))
            }
            Err(Err(Failure::Disk(Problem::Busy))) if self.can_wait => {
                self.is_put_off = true;
                None
            }
            Err(Err(failure)) => Some(Err(failure.told())),
        }
    }

    /// The lap that has to be asked for once more.
    pub fn put_off(&self) -> Option<&str> {
        if self.is_put_off { Some(&self.name) } else { None }
    }
}

impl Laps {
    pub fn has_track(&self) -> bool {
        self.road.is_some()
    }

    pub fn list(&self) -> List {
        let (Some(table), Some(rules)) = (self.table(), self.rules()) else { return List::default() };
        let ghost = table.rival(rules).map(|(_, entry)| entry.name.as_str());
        let mut lines = Vec::new();
        for entry in table.entries.iter().filter(|entry| entry.head.rules.weather == rules.weather) {
            let head = &entry.head;
            lines.push(Line {
                name: entry.name.clone(),
                ticks: head.ticks,
                splits: head.splits.clone(),
                aids: head.aids,
                is_automatic: head.is_automatic,
                setup: head.setup_name.clone(),
                time: head.time,
                is_current: head.rules == rules,
                is_same_track: head.rules.track == rules.track,
                is_picked: table.picked.as_deref() == Some(entry.name.as_str()),
                is_ghost: ghost == Some(entry.name.as_str()),
                is_broken: entry.is_broken,
            });
        }
        lines.sort_by_key(|line| (!line.is_current, line.ticks, line.time));
        let sectors = table.sectors(rules);
        // A track with more sectors than a lap keeps has none.
        let is_whole = lines.iter().any(|line| line.is_current && line.splits.iter().sum::<u64>() == line.ticks);
        let ideal = if is_whole { Some(sectors.iter().sum()) } else { None };
        List { lines, ideal, is_reading: table.is_reading(), unreadable: table.unreadable, newer: table.newer, unread_files: table.unread_files }
    }

    /// In ticks: the best one that can be compared.
    pub fn best(&self) -> Option<u64> {
        self.list().lines.first().filter(|line| line.is_current).map(|line| line.ticks)
    }

    /// The ghost of the next laps. `None` is the best lap, whichever that is.
    pub fn pick(&mut self, name: Option<&str>) {
        if let Some(table) = self.table_mut() {
            table.pick(name);
        }
    }

    pub fn delete(&mut self, name: &str) {
        if let Some(table) = self.table_mut() {
            table.delete(name);
        }
    }

    /// A lap to watch. It is there at once if its path is in memory.
    pub fn film(&self, store: &Store, name: &str) -> Result<Film, Opening> {
        let length = self.road.as_ref().map_or(0.0, |road| road.length);
        let opening = |loading, can_wait| Opening { loading, length, name: String::from(name), can_wait, is_put_off: false };
        let Some(table) = self.table() else { return Err(opening(None, false)) };
        if let Some(entry) = table.entry(name) {
            if let Some(kept) = &entry.kept {
                let laps = vec![Timed { start: kept.path.start(), end: kept.path.end(), is_valid: true }];
                let (car, car_name) = (entry.head.car.info.clone(), entry.head.car.name.clone());
                return Ok(Film { path: kept.path.clone(), car, car_name, laps, has_track: true });
            }
        }
        Err(opening(Some(table.fetch(store, name)), table.has_folder))
    }

    /// Whether there is anything of this drive to watch.
    pub fn has_drive(&self) -> bool {
        self.recorder.length() > 0
    }

    /// The drive so far, or its last hour. `None` until the car has moved.
    pub fn this_drive(&self) -> Option<Film> {
        let path = self.recorder.path().filter(|path| path.end() > path.start())?;
        let mut laps = Vec::new();
        for lap in &self.lapped {
            let start = lap.end - lap.ticks;
            if start >= path.start() {
                laps.push(Timed { start, end: lap.end, is_valid: lap.is_valid });
            }
        }
        Some(Film { path, car: self.car.info.clone(), car_name: self.car.name.clone(), laps, has_track: self.has_track() })
    }
}
