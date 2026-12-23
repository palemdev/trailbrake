//! All that the thread does with the car. It is told the time and the driver's orders, and gives back what to publish,
//! so that the tests can run it without a thread.

use input::{Filter, Motion, Shifter};
use math::FORWARD;
use replay::CarFile;
use sim::{Car, Observer, State};
use tb_types::{ControlInput, Fault, LapTimes, RawInput, Snapshot, SurfaceKind, TrackPoint, DT};
use timing::{Details, Timer};
use tyre::Tread;

use super::clock::Clock;
use super::course::{Course, Stand};
use super::notes::{Moment, Notebook};
use super::tape::{Jump, Tape};

/// How often a car that stands still because of a pause or a fault looks for new orders, in microseconds.
const IDLE: u64 = 4000;
/// A third fault within so many ticks, which are ten seconds, ends the run.
const FAULT_WINDOW: u64 = 10_000;

/// How a new set of tyres begins. The car gets one at the start, with each reset and with another car.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewTyres {
    /// As the car's file says.
    Warm,
    /// As cold as the air.
    Cold,
}

/// A valid car with what takes a while to make of it, so that the main thread can do that and the car's needn't.
pub(super) struct Prepared {
    car: Car,
    file: Option<CarFile>,
    filter: Filter,
    shifter: Shifter,
}

impl Prepared {
    /// `None` if the car isn't valid.
    pub(super) fn of(car: Car, file: Option<CarFile>) -> Option<Prepared> {
        if !car.is_valid() {
            return None;
        }
        let info = sim::info(&car);
        let (filter, shifter) = (Filter::new(&info), Shifter::new(&info));
        Some(Prepared { car, file, filter, shifter })
    }
}

/// What the main thread wants now.
pub(super) struct Orders {
    pub(super) raw: RawInput,
    pub(super) is_paused: bool,
    pub(super) should_stop: bool,
    pub(super) new_tyres: NewTyres,
    // The rest is given once.
    pub(super) wants_begin: bool,
    pub(super) wants_reset: bool,
    pub(super) wants_recovery: bool,
    pub(super) wants_fault: bool,
    pub(super) next_car: Option<Prepared>,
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
        }
    }

    /// For the car's thread.
    pub(super) fn take(&mut self) -> Orders {
        let Orders { raw, is_paused, should_stop, new_tyres, .. } = *self;
        let rest = Orders { raw, is_paused, should_stop, new_tyres, ..Orders::new() };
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
}

/// Counts the presses that are meant for the car. The devices' count also has those from before this run and from
/// pauses.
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

pub(super) struct Runner<C, T> {
    car: Car,
    file: Option<CarFile>,
    course: C,
    pub(super) tape: T,
    observer: Observer,
    pub(super) clock: Clock,
    pub(super) state: State,
    filter: Filter,
    shifter: Shifter,
    new_tyres: NewTyres,
    up: Presses,
    down: Presses,
    /// `None` on a road without laps.
    timer: Option<Timer>,
    laps: Option<LapTimes>,
    details: Details,
    pub(super) notebook: Notebook,
    /// The last good one.
    pub(super) latest: Snapshot,
    /// The last place in this run where the car stood on the road with all its wheels.
    on_road: Option<TrackPoint>,
    last_jump: Jump,
    /// The last turn found the car paused or faulted.
    is_held: bool,
    is_faulted: bool,
    /// The steps at which the last two faults of this run came, the older one first.
    recent_faults: [Option<u64>; 2],
    pub(super) steps: u64,
    pub(super) faults: u64,
    reloads: u64,
}

impl<C: Course, T: Tape> Runner<C, T> {
    pub(super) fn new(prepared: Prepared, new_tyres: NewTyres, course: C, tape: T, now: u64) -> Runner<C, T> {
        let Prepared { car, file, filter, shifter } = prepared;
        let mut observer = Observer::new(&car);
        let treads = new_set(&car, new_tyres);
        let state = State { treads, ..standing(&car, &course, &course.start()) };
        let latest = observer.begin(&car, &course, &state);
        let timer = course.laps().map(Timer::new);
        let mut runner = Runner {
            car,
            file,
            course,
            tape,
            observer,
            filter,
            shifter,
            new_tyres,
            clock: Clock::new(now),
            state,
            up: Presses::after(0),
            down: Presses::after(0),
            timer,
            laps: None,
            details: Details::NONE,
            notebook: Notebook::new(),
            latest,
            on_road: None,
            last_jump: Jump::Start,
            is_held: false,
            is_faulted: false,
            recent_faults: [None; 2],
            steps: 0,
            faults: 0,
            reloads: 0,
        };
        runner.tape.jump(Jump::Start, &runner.file, &runner.state);
        runner.see(latest, Some(Jump::Start), &RawInput::NONE);
        runner
    }

    /// Does what is due, which is one tick at most, and gives what there is to publish.
    pub(super) fn turn(&mut self, now: u64, mut orders: Orders) -> Option<News> {
        self.new_tyres = orders.new_tyres;
        let next_car = orders.next_car.take();
        let has_new_car = next_car.is_some();
        if let Some(next) = next_car {
            self.change_car(next, &orders.raw);
        }
        // A new drive takes the place of a reset, and that of a recovery.
        if orders.wants_begin {
            self.timer = self.course.laps().map(Timer::new);
            self.laps = None;
            self.stand_at_the_start(Jump::Start, &orders.raw);
        } else if orders.wants_reset {
            self.stand_at_the_start(Jump::Reset, &orders.raw);
        } else if orders.wants_recovery && !self.is_faulted {
            let stand = self.back_on_the_road();
            self.put(Jump::Recovery, &stand, self.same_tyres(), &orders.raw);
        } else if !has_new_car {
            return self.go_on(now, &orders);
        }
        Some(self.news(now))
    }

    /// Without a jump.
    fn go_on(&mut self, now: u64, orders: &Orders) -> Option<News> {
        if orders.is_paused || self.is_faulted {
            self.is_held = true;
            return None;
        }
        if self.is_held {
            self.is_held = false;
            self.clock.restart(now);
            self.up.ignore(orders.raw.shift_up);
            self.down.ignore(orders.raw.shift_down);
        }
        if orders.wants_fault {
            self.state.fault = Some(Fault::NotFinite);
            self.tape.jump(Jump::Spoilt, &self.file, &self.state);
        }
        let at = self.clock.take(now)?;
        self.tick(&orders.raw);
        Some(self.news(at))
    }

    /// When to call `turn` again.
    pub(super) fn next_turn(&self, now: u64) -> u64 {
        if self.is_held { now + IDLE } else { self.clock.due() }
    }

    pub(super) fn news(&self, at: u64) -> News {
        News {
            snapshot: self.latest,
            at,
            is_faulted: self.is_faulted,
            laps: self.laps,
            details: self.details,
            last_jump: self.last_jump,
            reloads: self.reloads,
            has_rolled_over: sim::has_rolled_over(&self.state),
        }
    }

    fn tick(&mut self, raw: &RawInput) {
        let counted =
            RawInput { shift_up: self.up.take(raw.shift_up), shift_down: self.down.take(raw.shift_down), ..*raw };
        let motion = Motion::of(&self.latest);
        let (shift_up, shift_down) = self.shifter.step(&counted, &self.latest, &motion, DT);
        let control = ControlInput { shift_up, shift_down, ..self.filter.step(&counted, &motion, DT) };
        let stepped = sim::step(&self.car, &self.course, &mut self.state, &control);
        self.tape.tick(&control, &self.state);
        self.steps += 1;
        match stepped {
            Ok(feedback) => {
                let seen = self.observer.after(&self.car, &self.course, &self.state, &control, &feedback);
                self.see(seen, None, raw);
                if is_on_road(&self.latest) {
                    self.on_road = self.latest.place;
                }
            }
            Err(_) => self.recover(raw),
        }
    }

    /// After a fault.
    fn recover(&mut self, raw: &RawInput) {
        self.faults += 1;
        if let Some(step) = self.recent_faults[0] {
            self.is_faulted = self.steps - step <= FAULT_WINDOW;
        }
        self.recent_faults = [self.recent_faults[1], Some(self.steps)];
        let stand = self.back_on_the_road();
        self.put(Jump::Fault, &stand, self.same_tyres(), raw);
    }

    fn stand_at_the_start(&mut self, why: Jump, raw: &RawInput) {
        self.is_faulted = false;
        self.recent_faults = [None; 2];
        self.on_road = None;
        let treads = new_set(&self.car, self.new_tyres);
        self.begin(why, State { treads, ..standing(&self.car, &self.course, &self.course.start()) }, raw);
    }

    /// The new car stands where the old one was, since one set-up's speed and springs mean nothing for another's. Its
    /// laps count from none, since the best one was another car's.
    fn change_car(&mut self, next: Prepared, raw: &RawInput) {
        self.car = next.car;
        self.file = next.file;
        self.observer.change_car(&self.car);
        self.filter = next.filter;
        self.shifter = next.shifter;
        self.reloads += 1;
        self.timer = self.course.laps().map(Timer::new);
        self.put(Jump::Reload, &self.here(), new_set(&self.car, self.new_tyres), raw);
    }

    /// Where the car was last on the road, along the track. Without a track it is where the car was last in order.
    fn back_on_the_road(&self) -> Stand {
        if let Some(place) = &self.on_road {
            if let Some(stand) = self.course.beside(place) {
                return stand;
            }
        }
        if self.course.laps().is_some() { self.course.start() } else { self.here() }
    }

    fn here(&self) -> Stand {
        let body = &self.latest.body;
        Stand { point: body.position, facing: body.orientation.rotate(FORWARD) }
    }

    /// As warm and as worn as they were, or new ones if they went bad.
    fn same_tyres(&self) -> [Tread; 4] {
        let treads = self.state.treads;
        if treads.iter().all(|tread| tread.is_valid()) { treads } else { new_set(&self.car, self.new_tyres) }
    }

    /// Somewhere else in the same run, so the ticks go on.
    fn put(&mut self, why: Jump, stand: &Stand, treads: [Tread; 4], raw: &RawInput) {
        let tick = self.latest.tick;
        self.begin(why, State { tick, treads, ..standing(&self.car, &self.course, stand) }, raw);
    }

    /// Goes on from a car at rest, with nothing left of what the driver did before.
    fn begin(&mut self, why: Jump, state: State, raw: &RawInput) {
        self.state = state;
        self.last_jump = why;
        self.filter.release();
        self.shifter.release();
        self.up = Presses::after(raw.shift_up);
        self.down = Presses::after(raw.shift_down);
        self.tape.jump(why, &self.file, &state);
        let seen = self.observer.begin(&self.car, &self.course, &state);
        self.see(seen, Some(why), raw);
    }

    /// After each tick, and with the reason after each jump. The lap's clock and the notes hear of every snapshot.
    fn see(&mut self, seen: Snapshot, jump: Option<Jump>, raw: &RawInput) {
        self.latest = seen;
        if let Some(timer) = &mut self.timer {
            self.laps = Some(timer.after(&seen));
            self.details = timer.details();
        }
        let now = Moment { time: self.steps, snapshot: &seen, laps: self.laps, details: self.details, raw };
        match jump {
            Some(why) => self.notebook.jump(why, &now),
            None => self.notebook.tick(&now),
        }
    }
}

fn standing<C: Course>(car: &Car, course: &C, stand: &Stand) -> State {
    sim::standing(car, course, stand.point, stand.facing)
}

fn new_set(car: &Car, new_tyres: NewTyres) -> [Tread; 4] {
    match new_tyres {
        NewTyres::Warm => car.new_tyres(),
        NewTyres::Cold => car.cold_tyres(),
    }
}

/// Run-off beside the track isn't the road.
fn is_on_road(snapshot: &Snapshot) -> bool {
    let mut is_on = true;
    for wheel in &snapshot.wheels {
        let is_paved = wheel.surface == SurfaceKind::Asphalt || wheel.surface == SurfaceKind::Kerb;
        is_on = is_on && is_paved && wheel.is_touching();
    }
    is_on
}
