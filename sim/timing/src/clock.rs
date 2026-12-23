// Written by sim/timing/clock/for_stock.py from that folder's src/lib.rt. Change that one, and run the script.

//! The state machine of the table in `timing`, in whole numbers, so that nothing here rounds.
//!
//! Distances are in units of the caller's choice, and run from the start line up to `Course::length`.
//!
//! Every function is `#[total]`, so it ends and never panics, and no public one has a `requires`. `specs/Lib.antt` says
//! what is proved of each tick and of a whole lap, and `specs/Allows.antt` that a tick takes no memory.
//!
//! After a change here, run `for_stock.py`, which writes the copy for stock Rust.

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

/// Whether a move goes over the start line, and which way.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Line {
    Away,
    Forward,
    Backward,
}

/// One move.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Way {
    /// The counted place after it.
    place: u64,
    line: Line,
    is_jump: bool,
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
        let slack = if slack < length / 8 { slack } else { length / 8 };
        let reach = if reach < length / 4 { reach } else { length / 4 };
        Some(Course { length, starts: kept, slack, reach })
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
            let line = if place > from { Line::Backward } else { Line::Away };
            return Way { place, line, is_jump: false };
        }
        Way { place: self.slack - room, line: Line::Away, is_jump: false }
    }

    /// The sector of a place, searched from the sector `near`.
    fn sector_at(&self, place: u64, near: usize) -> usize {
        let count = self.starts.len();
        let mut sector = if near < count { near } else { count };
        'down: while sector > 0 {
            if self.starts[sector - 1] <= place {
                break 'down;
            }
            sector -= 1;
        }
        'up: while sector < count {
            if self.starts[sector] > place {
                break 'up;
            }
            sector += 1;
        }
        sector
    }
}

/// What the car is doing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    Waiting,
    Out,
    Timed(Running),
}

/// A lap that isn't over.
#[derive(Clone, Copy, PartialEq, Debug)]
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
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Finished {
    pub ticks: u64,
    pub is_valid: bool,
}

/// What the clock needs of a tick.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sight {
    pub tick: u64,
    pub epoch: u64,
    /// Below the length, or `None` if it isn't known. One beyond the length counts as unknown.
    pub place: Option<u64>,
    pub is_off: bool,
    pub is_faulted: bool,
}

/// What a tick brought.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum News {
    Nothing,
    /// A new lap began, and none was completed.
    Started,
    /// A lap was completed, and a new one began.
    Completed { lap: Finished, is_best: bool },
}

/// All that changes from tick to tick.
#[derive(Clone, Copy, PartialEq, Debug)]
struct State {
    /// The epoch and tick that it saw last.
    seen: Option<(u64, u64)>,
    /// Where the car counts as being. It goes ahead with the car and lags behind it by the slack when the car goes
    /// back, so that rocking on the line doesn't count.
    place: Option<u64>,
    stage: Stage,
    last: Option<Finished>,
    best: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct Clock {
    course: Course,
    state: State,
}

impl Clock {
    pub fn new(course: Course) -> Clock {
        Clock { course, state: State { seen: None, place: None, stage: Stage::Waiting, last: None, best: None } }
    }

    pub fn course(&self) -> &Course {
        &self.course
    }

    pub fn stage(&self) -> Stage {
        self.state.stage
    }

    /// The counted place.
    pub fn place(&self) -> Option<u64> {
        self.state.place
    }

    /// The tick that it saw last, or 0.
    pub fn tick(&self) -> u64 {
        match self.state.seen {
            Some((_, tick)) => tick,
            None => 0,
        }
    }

    pub fn last(&self) -> Option<Finished> {
        self.state.last
    }

    pub fn best(&self) -> Option<u64> {
        self.state.best
    }

    pub fn after(&mut self, sight: &Sight) -> News {
        let (state, news) = next(&self.course, self.state, sight);
        self.state = state;
        news
    }
}

/// The state after a tick.
fn next(course: &Course, old: State, sight: &Sight) -> (State, News) {
    if sight.is_faulted {
        return (State { stage: spoiled(old.stage, true), ..old }, News::Nothing);
    }
    let seen = Some((sight.epoch, sight.tick));
    let place = known(course, sight.place);
    if !is_next(old.seen, sight) {
        return (State { seen, place, stage: Stage::Waiting, ..old }, News::Nothing);
    }
    let Some(to) = place else {
        return (State { seen, stage: spoiled(old.stage, sight.is_off), ..old }, News::Nothing);
    };
    let Some(from) = old.place else {
        return (State { seen, place, ..old }, News::Nothing);
    };
    let way = course.go(from, to);
    if is_standing(course, old.stage, from, to) {
        return (State { seen, ..old }, News::Nothing);
    }
    if is_crossing(way) {
        return cross(course, old, to, sight);
    }
    let stage = go_on(course, old.stage, way, sight.is_off);
    (State { seen, place: Some(way.place), stage, ..old }, News::Nothing)
}

/// A place beyond the end can't happen, and counts as unknown.
fn known(course: &Course, place: Option<u64>) -> Option<u64> {
    match place {
        Some(place) => if place < course.length { Some(place) } else { None },
        None => None,
    }
}

/// Whether a tick goes on from the one that was seen last.
fn is_next(seen: Option<(u64, u64)>, sight: &Sight) -> bool {
    match seen {
        Some((epoch, tick)) => epoch == sight.epoch && tick <= sight.tick,
        None => false,
    }
}

/// Whether the car hasn't left the place where it began.
fn is_standing(course: &Course, stage: Stage, from: u64, to: u64) -> bool {
    let gap = if from < to { to - from } else { from - to };
    match stage {
        Stage::Waiting => gap <= course.slack || course.length - gap <= course.slack,
        _ => false,
    }
}

fn is_crossing(way: Way) -> bool {
    match way.line {
        Line::Forward => !way.is_jump,
        _ => false,
    }
}

/// The lap can't count any more, if `is_bad`.
fn spoiled(stage: Stage, is_bad: bool) -> Stage {
    match stage {
        Stage::Timed(running) => Stage::Timed(Running { is_valid: running.is_valid && !is_bad, ..running }),
        other => other,
    }
}

/// After a move that didn't drive forward over the line.
fn go_on(course: &Course, stage: Stage, way: Way, is_off: bool) -> Stage {
    let running = match stage {
        Stage::Timed(running) => running,
        _ => return Stage::Out,
    };
    let sector = course.sector_at(way.place, running.sector);
    let is_away = match way.line {
        Line::Away => true,
        _ => false,
    };
    let is_whole = running.is_whole && is_away && (!way.is_jump || sector <= running.sector);
    let sector = if is_whole && sector < running.sector { running.sector } else { sector };
    let is_valid = running.is_valid && is_away && !way.is_jump && !is_off;
    Stage::Timed(Running { start: running.start, sector, is_valid, is_whole })
}

/// The car drove forward over the line, to `place`.
fn cross(course: &Course, old: State, place: u64, sight: &Sight) -> (State, News) {
    let sector = course.sector_at(place, 0);
    let stage = Stage::Timed(Running { start: sight.tick, sector, is_valid: !sight.is_off, is_whole: true });
    let new = State { seen: Some((sight.epoch, sight.tick)), place: Some(place), stage, ..old };
    let running = match old.stage {
        Stage::Timed(running) => running,
        _ => return (new, News::Started),
    };
    if !running.is_whole {
        return (new, News::Started);
    }
    let lap = Finished { ticks: sight.tick - running.start, is_valid: running.is_valid && !sight.is_off };
    let is_best = lap.is_valid
        && match old.best {
            Some(best) => lap.ticks < best,
            None => true,
        };
    let best = if is_best { Some(lap.ticks) } else { old.best };
    (State { last: Some(lap), best, ..new }, News::Completed { lap, is_best })
}
