//! What the car's thread runs: a drive alone, a race, or a drive on a server. All take the same orders and publish the same news.

use std::sync::Arc;

use tb_types::{LapTimes, RawInput, Snapshot, TrackPoint};
use timing::Details;
use wire::Values;

use super::cockpit::{CarNow, WheelOrder};
use super::lesson::Lesson;
use super::notes::Note;
use super::online::OnlineNow;
use super::others::Seen;
use super::practice::PracticeNow;
use super::racer::RaceNow;
use super::runner::{NewTyres, Prepared};
use super::tape::Jump;
use super::Timing;

/// How often a car that stands still because of a pause or a fault looks for new orders, in microseconds.
pub(super) const IDLE: u64 = 4000;

/// Each with the number of the address that it goes to, or `None` for all.
pub(super) type Packets = Vec<(Option<usize>, Vec<u8>)>;

/// It is told the time and the orders and reads no clock, so that the tests can run it without a thread.
pub(super) trait Engine {
    /// Does what is due, which is one tick at most, and gives what there is to publish.
    fn turn(&mut self, now: u64, orders: Orders) -> Option<News>;

    /// When to call `turn` again.
    fn next_turn(&self, now: u64) -> u64;

    /// After the last turn.
    fn finish(&mut self);

    /// What happened and isn't published yet.
    fn fresh_notes(&mut self) -> &mut Vec<Note>;

    /// The samples of an exercise's first drive that nobody sees, once, in the same turn as the note of it.
    fn fresh_first(&mut self) -> Option<Vec<Note>> {
        None
    }

    /// Puts all other cars into `others`, as they are in the snapshot that the last turn gave.
    fn see_others(&self, others: &mut Vec<Seen>);

    /// The player's car as the last turn left it, for the steering wheel.
    fn car(&self) -> CarNow;

    /// Without the longest step, which only the thread knows.
    fn timing(&self) -> Timing;

    // What follows is only for a drive on a server.

    /// The way to the server is open. `seed` is random.
    fn connect(&mut self, _now: u64, _seed: u64) {}

    /// There is none, and this says why.
    fn fail(&mut self, _message: String) {}

    /// A packet from this one of the server's addresses.
    fn hear(&mut self, _now: u64, _from: usize, _bytes: &[u8]) {}

    /// What is to be sent now.
    fn take_packets(&mut self) -> Packets {
        Vec::new()
    }

    /// `None` if it is as before.
    fn fresh_online(&mut self) -> Option<Arc<OnlineNow>> {
        None
    }
}

/// What the main thread wants now.
pub(super) struct Orders {
    pub(super) raw: RawInput,
    pub(super) is_paused: bool,
    pub(super) should_stop: bool,
    pub(super) new_tyres: NewTyres,
    /// For a race on a server.
    pub(super) is_ready: bool,
    /// How often the main thread has given its orders.
    pub(super) count: u32,
    // The rest is given once.
    pub(super) wants_begin: bool,
    /// Where that is, if not at the start.
    pub(super) begins_at: Option<TrackPoint>,
    pub(super) wants_reset: bool,
    pub(super) wants_recovery: bool,
    pub(super) wants_fault: bool,
    /// The piece of an exercise begins here, or ends here.
    pub(super) wants_practice: bool,
    pub(super) wants_practice_end: bool,
    pub(super) lesson: Option<Box<Lesson>>,
    /// One that waits for the end of the present attempt.
    pub(super) next_lesson: Option<Box<Lesson>>,
    /// The number of one that isn't to begin any more.
    pub(super) unwanted: Option<u32>,
    pub(super) next_car: Option<Prepared>,
    pub(super) next_setup: Option<Values>,
    pub(super) wheel: Option<WheelOrder>,
    /// Again, after the rim ran away.
    pub(super) wants_force: bool,
}

impl Orders {
    pub(super) fn new() -> Orders {
        Orders {
            raw: RawInput::NONE,
            is_paused: false,
            should_stop: false,
            is_ready: false,
            wants_begin: false,
            begins_at: None,
            new_tyres: NewTyres::Warm,
            wants_reset: false,
            wants_recovery: false,
            wants_fault: false,
            wants_practice: false,
            wants_practice_end: false,
            lesson: None,
            next_lesson: None,
            unwanted: None,
            next_car: None,
            next_setup: None,
            count: 0,
            wheel: None,
            wants_force: false,
        }
    }

    /// For the car's thread.
    pub(super) fn take(&mut self) -> Orders {
        let Orders { raw, is_paused, should_stop, new_tyres, is_ready, count, .. } = *self;
        let rest = Orders { raw, is_paused, should_stop, new_tyres, is_ready, count, ..Orders::new() };
        std::mem::replace(self, rest)
    }
}

/// What a turn has to publish.
#[derive(Clone, Copy)]
pub(super) struct News {
    pub(super) snapshot: Snapshot,
    /// When the snapshot was due.
    pub(super) at: u64,
    pub(super) is_faulted: bool,
    pub(super) laps: Option<LapTimes>,
    pub(super) details: Details,
    pub(super) last_jump: Jump,
    pub(super) reloads: u64,
    pub(super) has_rolled_over: bool,
    /// As in `Reading`.
    pub(super) has_car: bool,
    pub(super) race: Option<RaceNow>,
    pub(super) practice: PracticeNow,
    /// It goes on whatever the player does.
    pub(super) has_no_pause: bool,
}
