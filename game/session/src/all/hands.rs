//! What the driver does, as the car gets it. This is the one place where a `RawInput` becomes a `ControlInput`, for a drive
//! alone and for a race.

use input::{Filter, Motion, Shifter, Shifts};
use tb_types::{CarInfo, ControlInput, RawInput, Snapshot, Source, DT};

/// Counts the presses that are meant for the car. The devices' count also has those from before this run and from
/// pauses.
#[derive(Clone)]
struct Presses {
    seen: u32,
    count: u32,
}

impl Presses {
    fn after(seen: u32) -> Presses {
        Presses { seen, count: 0 }
    }

    fn take(&mut self, now: u32) -> u32 {
        self.count = self.count.wrapping_add(now.wrapping_sub(self.seen));
        self.seen = now;
        self.count
    }

    fn ignore(&mut self, now: u32) {
        self.seen = now;
    }
}

#[derive(Clone)]
pub(super) struct Hands {
    filter: Filter,
    shifter: Shifter,
    up: Presses,
    down: Presses,
}

/// What the hands remember of the ticks before, without the devices' counts, which only ever go on.
#[derive(Clone, Copy)]
pub(super) struct Held {
    filter: Filter,
    shifts: Shifts,
    up: u32,
    down: u32,
}

impl Hands {
    pub(super) fn new(car: &CarInfo) -> Hands {
        Hands { filter: Filter::new(car), shifter: Shifter::new(car), up: Presses::after(0), down: Presses::after(0) }
    }

    /// Once per tick, before the step. `latest` is the car at the end of the last tick.
    pub(super) fn control(&mut self, raw: &RawInput, latest: &Snapshot) -> ControlInput {
        let counted =
            RawInput { shift_up: self.up.take(raw.shift_up), shift_down: self.down.take(raw.shift_down), ..*raw };
        let motion = Motion::of(latest);
        let (shift_up, shift_down) = self.shifter.step(&counted, latest, &motion, DT);
        ControlInput { shift_up, shift_down, ..self.filter.step(&counted, &motion, DT) }
    }

    /// The shifts up to now came in a pause, and don't count.
    pub(super) fn ignore_shifts(&mut self, raw: &RawInput) {
        self.up.ignore(raw.shift_up);
        self.down.ignore(raw.shift_down);
    }

    /// For a car that stands somewhere else and counts its shifts from 0 again.
    pub(super) fn begin(&mut self, raw: &RawInput) {
        self.filter.release();
        self.shifter.release();
        self.up = Presses::after(raw.shift_up);
        self.down = Presses::after(raw.shift_down);
    }

    pub(super) fn held(&self) -> Held {
        Held { filter: self.filter, shifts: self.shifter.shifts(), up: self.up.count, down: self.down.count }
    }

    /// Goes on as after the tick in which `held` gave this, for the same car. Shifts up to now don't count.
    pub(super) fn go_back_to(&mut self, held: &Held, raw: &RawInput) {
        self.filter = held.filter;
        self.shifter.go_back_to(held.shifts);
        self.up = Presses { seen: raw.shift_up, count: held.up };
        self.down = Presses { seen: raw.shift_down, count: held.down };
    }

    /// What `control` would make of steering and pedals, while something else drives the car. Shifts don't count.
    pub(super) fn follow(&mut self, raw: &RawInput, latest: &Snapshot) -> ControlInput {
        self.ignore_shifts(raw);
        self.filter.step(raw, &Motion::of(latest), DT)
    }

    /// After a tick in which the car got `control` from hands that nobody knows, as in a recording. They are where a wheel and
    /// pedals would have been. `before` is the car at the end of the tick before.
    pub(super) fn copy(&mut self, control: &ControlInput, before: &Snapshot) {
        let ControlInput { steering, throttle, brake, shift_up, shift_down, aids } = *control;
        let raw = RawInput { steering, throttle, brake, shift_up, shift_down, aids, source: Source::Wheel, ..RawInput::NONE };
        self.filter.step(&raw, &Motion::of(before), DT);
        // Which shifts came by hand isn't known, so none holds the automatic back.
        self.shifter.go_back_to(Shifts::long_after((shift_up, shift_down)));
        self.up = Presses { seen: shift_up, count: shift_up };
        self.down = Presses { seen: shift_down, count: shift_down };
    }

    /// For a car that stands somewhere else but goes on counting its shifts, as in a race.
    pub(super) fn let_go(&mut self) {
        self.filter.release();
    }
}
