//! What the car's thread runs: a drive alone or a race. Both take the same orders and publish the same news.

use tb_types::{LapTimes, RawInput, Snapshot};
use timing::Details;

use super::cockpit::{CarNow, WheelOrder};
use super::notes::Note;
use super::others::Seen;
use super::racer::RaceNow;
use super::runner::{NewTyres, Prepared};
use super::tape::Jump;
use super::Timing;

/// How often a car that stands still because of a pause or a fault looks for new orders, in microseconds.
pub(super) const IDLE: u64 = 4000;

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

    /// Puts all other cars into `others`, as they are in the snapshot that the last turn gave.
    fn see_others(&self, others: &mut Vec<Seen>);

    /// The player's car as the last turn left it, for the steering wheel.
    fn car(&self) -> CarNow;

    /// Without the longest step, which only the thread knows.
    fn timing(&self) -> Timing;
}

/// What the main thread wants now.
pub(super) struct Orders {
    pub(super) raw: RawInput,
    pub(super) is_paused: bool,
    pub(super) should_stop: bool,
    pub(super) new_tyres: NewTyres,
    /// How often the main thread has given its orders.
    pub(super) count: u32,
    // The rest is given once.
    pub(super) wants_begin: bool,
    pub(super) wants_reset: bool,
    pub(super) wants_recovery: bool,
    pub(super) wants_fault: bool,
    pub(super) next_car: Option<Prepared>,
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
            wants_begin: false,
            new_tyres: NewTyres::Warm,
            wants_reset: false,
            wants_recovery: false,
            wants_fault: false,
            next_car: None,
            count: 0,
            wheel: None,
            wants_force: false,
        }
    }

    /// For the car's thread.
    pub(super) fn take(&mut self) -> Orders {
        let Orders { raw, is_paused, should_stop, new_tyres, count, .. } = *self;
        let rest = Orders { raw, is_paused, should_stop, new_tyres, count, ..Orders::new() };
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
    pub(super) race: Option<RaceNow>,
}
