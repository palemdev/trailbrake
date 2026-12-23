//! The state machine of the table in `all.rs`, in whole numbers, so that nothing here rounds.
//!
//! Distances are in units of the caller's choice, and run from the start line up to `Course::length`.

/// The line, the sectors and what counts as driving, for one track.
#[derive(Clone, Debug)]
pub struct Course {
    /// Once round, at least 8.
    length: u64,
    /// The sectors after the first begin here. They increase, and are above 0 and below the length.
    starts: Vec<u64>,
    /// How far the car has to roll back before it counts.
    slack: u64,
    /// The furthest that the car can drive in one tick. What is further is a jump.
    reach: u64,
}

impl Course {
    /// `None` if the length is below 8. Starts that aren't above the one before and inside the lap are left out.
    pub fn new(length: u64, starts: &[u64], slack: u64, reach: u64) -> Option<Course> {
        if length < 8 {
            return None;
        }
        let mut kept = Vec::new();
        let mut last = 0;
        for &start in starts {
            if start > last && start < length {
                kept.push(start);
                last = start;
            }
        }
        Some(Course { length, starts: kept, slack: slack.min(length / 8), reach: reach.min(length / 4) })
    }

    pub fn length(&self) -> u64 {
        self.length
    }

    pub fn starts(&self) -> &[u64] {
        &self.starts
    }

    /// Goes from the counted place `from` the short way to where the car is, both below the length.
    fn go(&self, from: u64, to: u64) -> Way {
        let ahead = if to >= from { to - from } else { self.length - (from - to) };
        let back = self.length - ahead;
        if ahead <= back {
            let line = if to < from { Line::Forward } else { Line::Away };
            return Way { place: to, line, is_jump: ahead > self.reach };
        }
        if back > self.reach + self.slack {
            let line = if to > from { Line::Backward } else { Line::Away };
            return Way { place: to, line, is_jump: true };
        }
        if back <= self.slack {
            return Way { place: from, line: Line::Away, is_jump: false };
        }
        // The counted place follows the car at the length of the slack.
        let room = self.length - to;
        if self.slack < room {
            let place = to + self.slack;
            Way { place, line: if place > from { Line::Backward } else { Line::Away }, is_jump: false }
        } else {
            Way { place: self.slack - room, line: Line::Away, is_jump: false }
        }
    }

    /// The sector of a place, searched from the sector `near`.
    fn sector_at(&self, place: u64, near: usize) -> usize {
        let mut sector = near.min(self.starts.len());
        while sector > 0 && self.starts[sector - 1] > place {
            sector -= 1;
        }
        while sector < self.starts.len() && self.starts[sector] <= place {
            sector += 1;
        }
        sector
    }
}

/// Whether a move goes over the start line, and which way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Away,
    Forward,
    Backward,
}

/// One move.
#[derive(Clone, Copy, Debug)]
struct Way {
    /// The counted place after it.
    place: u64,
    line: Line,
    is_jump: bool,
}

/// What the car is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    Out,
    Timed(Running),
}

/// A lap that isn't over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Running {
    /// The tick at whose end the car was first past the line.
    pub start: u64,
    /// From 0. The furthest that it got to if the lap is whole, and else the one that the car is in.
    pub sector: usize,
    pub is_valid: bool,
    /// Every sector up to this one was entered from the one before, and the car hasn't gone back over the line. Only
    /// such a lap gets a time.
    pub is_whole: bool,
}

/// A completed lap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finished {
    pub ticks: u64,
    pub is_valid: bool,
}

/// What the clock needs of a tick.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub tick: u64,
    pub epoch: u64,
    /// Below the length, or `None` if it isn't known.
    pub place: Option<u64>,
    pub is_off: bool,
    pub is_faulted: bool,
}

/// What a tick brought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Nothing,
    /// A new lap began, and none was completed.
    Started,
    /// A lap was completed, and a new one began.
    Finished { lap: Finished, is_best: bool },
}

#[derive(Clone, Debug)]
pub struct Clock {
    course: Course,
    /// The epoch and tick that it saw last.
    seen: Option<(u64, u64)>,
    /// Where the car counts as being. It goes ahead with the car and lags behind it by the slack when the car goes
    /// back, so that rocking on the line doesn't count.
    place: Option<u64>,
    stage: Stage,
    last: Option<Finished>,
    best: Option<u64>,
}

impl Clock {
    pub fn new(course: Course) -> Clock {
        Clock { course, seen: None, place: None, stage: Stage::Waiting, last: None, best: None }
    }

    pub fn course(&self) -> &Course {
        &self.course
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// The counted place.
    pub fn place(&self) -> Option<u64> {
        self.place
    }

    /// The tick that it saw last, or 0.
    pub fn tick(&self) -> u64 {
        match self.seen {
            Some((_, tick)) => tick,
            None => 0,
        }
    }

    pub fn last(&self) -> Option<Finished> {
        self.last
    }

    pub fn best(&self) -> Option<u64> {
        self.best
    }

    pub fn after(&mut self, sight: &Sight) -> News {
        if sight.is_faulted {
            self.spoil();
            return News::Nothing;
        }
        // A place beyond the end can't happen, and counts as unknown.
        let place = match sight.place {
            Some(place) if place < self.course.length => Some(place),
            _ => None,
        };
        let is_next = match self.seen {
            Some((epoch, tick)) => epoch == sight.epoch && tick <= sight.tick,
            None => false,
        };
        self.seen = Some((sight.epoch, sight.tick));
        if !is_next {
            self.stage = Stage::Waiting;
            self.place = place;
            return News::Nothing;
        }
        if sight.is_off {
            self.spoil();
        }
        let Some(to) = place else { return News::Nothing };
        let Some(from) = self.place else {
            self.place = Some(to);
            return News::Nothing;
        };
        let way = self.course.go(from, to);
        if self.stage == Stage::Waiting {
            let gap = from.abs_diff(to);
            if gap.min(self.course.length - gap) <= self.course.slack {
                return News::Nothing;
            }
            self.stage = Stage::Out;
        }
        self.place = Some(way.place);
        if way.is_jump {
            self.jump(way);
            return News::Nothing;
        }
        match way.line {
            Line::Forward => self.cross(way.place, sight),
            Line::Backward => {
                if let Stage::Timed(running) = self.stage {
                    let sector = self.course.sector_at(way.place, running.sector);
                    self.stage = Stage::Timed(Running { sector, is_valid: false, is_whole: false, ..running });
                }
                News::Nothing
            }
            Line::Away => {
                if let Stage::Timed(running) = self.stage {
                    let sector = self.course.sector_at(way.place, running.sector);
                    let sector = if running.is_whole { sector.max(running.sector) } else { sector };
                    self.stage = Stage::Timed(Running { sector, ..running });
                }
                News::Nothing
            }
        }
    }

    /// The lap can't count any more.
    fn spoil(&mut self) {
        if let Stage::Timed(running) = self.stage {
            self.stage = Stage::Timed(Running { is_valid: false, ..running });
        }
    }

    /// The car is somewhere else than it can have driven to.
    fn jump(&mut self, way: Way) {
        if let Stage::Timed(running) = self.stage {
            let sector = self.course.sector_at(way.place, running.sector);
            let is_whole = running.is_whole && way.line == Line::Away && sector <= running.sector;
            let sector = if is_whole { running.sector } else { sector };
            self.stage = Stage::Timed(Running { sector, is_valid: false, is_whole, ..running });
        }
    }

    /// The car drove forward over the line, to `place`.
    fn cross(&mut self, place: u64, sight: &Sight) -> News {
        let mut news = News::Started;
        if let Stage::Timed(running) = self.stage {
            if running.is_whole {
                let lap = Finished { ticks: sight.tick - running.start, is_valid: running.is_valid };
                let is_best = lap.is_valid
                    && match self.best {
                        Some(best) => lap.ticks < best,
                        None => true,
                    };
                if is_best {
                    self.best = Some(lap.ticks);
                }
                self.last = Some(lap);
                news = News::Finished { lap, is_best };
            }
        }
        let sector = self.course.sector_at(place, 0);
        self.stage = Stage::Timed(Running { start: sight.tick, sector, is_valid: !sight.is_off, is_whole: true });
        news
    }
}
