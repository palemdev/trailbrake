//! Sector times, and where the best lap was at each time. The clock doesn't depend on any of it.

use crate::clock::{Clock, Course, News, Stage};

/// So many sectors have times of their own. Laps are timed on a track with more sectors too.
pub const SPLITS: usize = 8;
/// The best lap is remembered at so many places at most.
const MARKS: u64 = 1024;
/// They are at least so far apart, in units, which makes them at most 6 in a tick.
const SPACING: u64 = 1_000_000;

/// The times of a lap's sectors, from the first one on, as far as they were completed and `SPLITS` goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Splits {
    ticks: [u64; SPLITS],
    count: usize,
}

impl Splits {
    pub const NONE: Splits = Splits { ticks: [0; SPLITS], count: 0 };

    /// In ticks. On a track of at most `SPLITS` sectors, those of a completed lap add up to its time.
    pub fn as_slice(&self) -> &[u64] {
        &self.ticks[..self.count.min(SPLITS)]
    }
}

/// More than `LapTimes` says, for the display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Details {
    /// Of the lap that the car is on. A sector that was skipped and those after it have no times.
    pub current: Splits,
    /// Of `LapTimes::last`.
    pub last: Splits,
    /// Of the lap in `LapTimes::best`. Each of its sectors may have been quicker in another lap.
    pub best: Splits,
    /// In ticks: how much later the car is than the best lap was at the same place, and below 0 if it is ahead. `None`
    /// if there is no best lap, or if the lap will get no time.
    pub difference: Option<i64>,
    /// In ticks: `LapTimes::last` less the best lap before it. It is below 0 if that lap was quicker.
    pub last_difference: Option<i64>,
}

impl Details {
    pub const NONE: Details = Details {
        current: Splits::NONE,
        last: Splits::NONE,
        best: Splits::NONE,
        difference: None,
        last_difference: None,
    };
}

/// All memory is taken at the start.
#[derive(Clone, Debug)]
pub struct Record {
    current: Splits,
    last: Splits,
    best: Splits,
    last_difference: Option<i64>,
    /// When the last sector that was completed ended, in ticks from the line.
    split_at: u64,
    /// Between two marks, in units.
    spacing: u64,
    /// The ticks from the line until the car first got to each mark. The first mark is the line at the beginning and
    /// the last one the line at the end. Those from `next` on are from an earlier lap.
    marks: Vec<u64>,
    next: usize,
    /// The same for the best lap, once there is one.
    best_marks: Vec<u64>,
    best_ticks: Option<u64>,
}

impl Record {
    pub fn new(course: &Course) -> Record {
        let spacing = SPACING.max(course.length() / MARKS + 1);
        let count = (course.length() - 1) / spacing + 2;
        let marks = vec![0; count as usize];
        Record {
            current: Splits::NONE,
            last: Splits::NONE,
            best: Splits::NONE,
            last_difference: None,
            split_at: 0,
            spacing,
            best_marks: marks.clone(),
            marks,
            next: 1,
            best_ticks: None,
        }
    }

    /// Call it after each call of `Clock::after`, with its news.
    pub fn after(&mut self, clock: &Clock, news: News) {
        if let News::Completed { lap, is_best } = news {
            self.last_difference = self.best_ticks.map(|best| lap.ticks as i64 - best as i64);
            self.split(clock.course().starts().len() + 1, lap.ticks);
            self.last = self.current;
            if is_best {
                // A valid lap went by every mark, so only the last few are missing.
                self.mark(self.marks.len(), lap.ticks);
                std::mem::swap(&mut self.marks, &mut self.best_marks);
                self.best = self.current;
                self.best_ticks = Some(lap.ticks);
            }
        }
        let (Stage::Timed(running), Some(place)) = (clock.stage(), clock.place()) else {
            self.begin();
            return;
        };
        if news != News::Nothing {
            self.begin();
        }
        if running.is_whole {
            let ticks = clock.tick() - running.start;
            self.split(running.sector, ticks);
            // An invalid lap can't become the best one, and after a jump it may have many marks to make up for.
            if running.is_valid {
                self.mark((place / self.spacing) as usize + 1, ticks);
            }
        }
    }

    fn begin(&mut self) {
        self.current = Splits::NONE;
        self.split_at = 0;
        self.next = 1;
    }

    /// The car has completed the first `count` sectors.
    fn split(&mut self, count: usize, ticks: u64) {
        while self.current.count < count.min(SPLITS) {
            self.current.ticks[self.current.count] = ticks - self.split_at;
            self.current.count += 1;
            self.split_at = ticks;
        }
    }

    /// The car has got to the first `count` marks.
    fn mark(&mut self, count: usize, ticks: u64) {
        while self.next < count.min(self.marks.len()) {
            self.marks[self.next] = ticks;
            self.next += 1;
        }
    }

    pub fn details(&self, clock: &Clock) -> Details {
        let difference = match (clock.stage(), clock.place()) {
            (Stage::Timed(running), Some(place)) if running.is_whole && self.best_ticks.is_some() => {
                Some((clock.tick() - running.start) as i64 - self.best_at(place, clock.course().length()) as i64)
            }
            _ => None,
        };
        let Record { current, last, best, last_difference, .. } = *self;
        Details { current, last, best, difference, last_difference }
    }

    /// When the best lap got to a place, evenly between the marks.
    fn best_at(&self, place: u64, length: u64) -> u64 {
        let mark = place / self.spacing;
        let from = mark * self.spacing;
        let to = (from + self.spacing).min(length);
        let (before, after) = (self.best_marks[mark as usize], self.best_marks[mark as usize + 1]);
        let share = (place - from) as f64 / (to - from) as f64;
        before + ((after - before) as f64 * share) as u64
    }
}
