//! All that the thread does with the car. It is told the time and the driver's orders, and gives back what to publish,
//! so that the tests can run it without a thread.

use math::FORWARD;
use replay::CarFile;
use sim::{Car, Observer, State};
use exercise::Next;
use tb_types::{Fault, LapTimes, RawInput, Snapshot, SurfaceKind, TrackPoint};
use timing::{Details, Timer};
use tyre::Tread;
use wheel::Steering;
use wheel_seat::Feel;

use super::clock::Clock;
use super::cockpit::CarNow;
use super::course::{Course, Stand};
use super::engine::{Engine, News, Orders, IDLE};
use super::hands::Hands;
use super::notes::{Moment, Note, Notebook};
use super::others::Seen;
use super::practice::{Practice, PracticeNote};
use super::tape::{Jump, Tape};
use super::Timing;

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
    hands: Hands,
}

impl Prepared {
    /// `None` if the car isn't valid.
    pub(super) fn of(car: Car, file: Option<CarFile>) -> Option<Prepared> {
        if !car.is_valid() {
            return None;
        }
        let hands = Hands::new(&sim::info(&car));
        Some(Prepared { car, file, hands })
    }
}

pub(super) struct Runner<C, T> {
    pub(super) car: Car,
    file: Option<CarFile>,
    course: C,
    pub(super) tape: T,
    observer: Observer,
    pub(super) clock: Clock,
    pub(super) state: State,
    pub(super) hands: Hands,
    new_tyres: NewTyres,
    /// `None` on a road without laps.
    timer: Option<Timer>,
    laps: Option<LapTimes>,
    details: Details,
    pub(super) notebook: Notebook,
    pub(super) practice: Practice,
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
        let Prepared { car, file, hands } = prepared;
        let mut observer = Observer::new(&car);
        let treads = new_set(&car, new_tyres);
        let state = State { treads, ..standing(&car, &course, &course.start()) };
        let latest = observer.begin(&car, &course, &state);
        let timer = course.laps().map(Timer::new);
        let practice = Practice::new(course.laps(), &state);
        let mut runner = Runner {
            car,
            file,
            course,
            tape,
            observer,
            hands,
            new_tyres,
            clock: Clock::new(now),
            state,
            timer,
            laps: None,
            details: Details::NONE,
            notebook: Notebook::new(),
            practice,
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

    /// Without a jump.
    fn go_on(&mut self, now: u64, orders: &Orders) -> Option<News> {
        if orders.is_paused || self.is_faulted {
            self.is_held = true;
            return None;
        }
        if self.is_held {
            self.is_held = false;
            self.clock.restart(now);
            self.hands.ignore_shifts(&orders.raw);
            if self.practice.begins_again_after_a_pause() {
                self.begin_attempt(&orders.raw);
                return Some(self.news(now));
            }
        }
        if orders.wants_fault {
            self.state.fault = Some(Fault::NotFinite);
            self.tape.jump(Jump::Spoilt, &self.file, &self.state);
        }
        let at = self.clock.take(now)?;
        self.tick(&orders.raw);
        Some(self.news(at))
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
            race: None,
            practice: self.practice.now(),
            has_no_pause: false,
        }
    }

    fn tick(&mut self, raw: &RawInput) {
        if self.practice.is_on() {
            return self.tick_of_exercise(raw);
        }
        let control = self.hands.control(raw, &self.latest);
        self.practice.keep(&self.state, &control);
        let stepped = sim::step(&self.car, &self.course, &mut self.state, &control);
        self.tape.tick(&control, &self.state);
        self.steps += 1;
        match stepped {
            Ok(feedback) => {
                let seen = self.observer.after(&self.car, &self.course, &self.state, &control, &feedback);
                self.see(seen, None, raw);
                self.practice.see(&self.latest, raw, &mut self.notebook.fresh);
                if is_on_road(&self.latest) {
                    self.on_road = self.latest.place;
                }
            }
            Err(_) => self.recover(raw),
        }
    }

    /// The same while an exercise runs, which says who drives. The lap's clock and the drive's notes hear nothing of it.
    fn tick_of_exercise(&mut self, raw: &RawInput) {
        let raw = &self.practice.as_at_the_start(raw);
        let next = if self.practice.is_stuck() {
            self.practice.wait()
        } else {
            let control = self.practice.control(raw, &mut self.hands, &self.latest);
            let stepped = sim::step(&self.car, &self.course, &mut self.state, &control);
            self.tape.tick(&control, &self.state);
            self.steps += 1;
            match stepped {
                Ok(feedback) => {
                    self.latest = self.observer.after(&self.car, &self.course, &self.state, &control, &feedback);
                    self.practice.after(&self.latest)
                }
                Err(_) => {
                    self.count_fault();
                    self.practice.fault()
                }
            }
        };
        match next {
            Next::Nothing => {}
            Next::HandOver => self.practice.hand_over(&mut self.hands, raw),
            Next::Over(outcome) => self.notebook.fresh.push(Note::Practice(PracticeNote::Attempt(outcome))),
            Next::Again => self.begin_attempt(raw),
            Next::Quit => {
                self.end_exercise(PracticeNote::Broke);
                self.stand_at_the_start(Jump::Reset, raw);
            }
        }
    }

    /// Puts the car to the beginning of the lead-in.
    fn begin_attempt(&mut self, raw: &RawInput) {
        let Some((state, first)) = self.practice.begin_attempt(&mut self.notebook.fresh) else { return };
        self.state = state;
        self.last_jump = Jump::Attempt;
        self.hands.ignore_shifts(raw);
        self.tape.jump(Jump::Attempt, &self.file, &state);
        self.latest = self.observer.begin_with(&self.car, &self.course, &state, &first);
    }

    /// Whoever calls it puts the car somewhere else next.
    fn end_exercise(&mut self, why: PracticeNote) {
        if self.practice.is_on() {
            self.practice.end();
            self.notebook.fresh.push(Note::Practice(why));
        }
    }

    /// Here the piece begins or ends.
    fn practise(&mut self, raw: &RawInput) {
        if self.practice.press(&self.latest, raw, &self.hands, &mut self.notebook.fresh) {
            self.laps = None;
            self.details = Details::NONE;
        }
    }

    fn count_fault(&mut self) {
        self.faults += 1;
        if let Some(step) = self.recent_faults[0] {
            self.is_faulted = self.steps - step <= FAULT_WINDOW;
        }
        self.recent_faults = [self.recent_faults[1], Some(self.steps)];
    }

    /// After a fault.
    fn recover(&mut self, raw: &RawInput) {
        self.count_fault();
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
        self.hands = next.hands;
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
        self.practice.put(&mut self.notebook.fresh);
        self.hands.begin(raw);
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
        let now = Moment { time: self.steps - self.practice.ticks(), snapshot: &seen, laps: self.laps, details: self.details, raw };
        match jump {
            Some(why) => self.notebook.jump(why, &now),
            None => self.notebook.tick(&now),
        }
    }
}

impl<C: Course, T: Tape> Engine for Runner<C, T> {
    fn turn(&mut self, now: u64, mut orders: Orders) -> Option<News> {
        self.new_tyres = orders.new_tyres;
        let next_car = orders.next_car.take();
        let has_new_car = next_car.is_some();
        if has_new_car || orders.wants_begin {
            self.end_exercise(PracticeNote::Ended);
        }
        if let Some(next) = next_car {
            self.change_car(next, &orders.raw);
        }
        // A new drive takes the place of a reset, and that of a recovery.
        if orders.wants_begin {
            self.timer = self.course.laps().map(Timer::new);
            self.laps = None;
            self.stand_at_the_start(Jump::Start, &orders.raw);
        } else if self.practice.is_on() && orders.wants_practice_end {
            self.end_exercise(PracticeNote::Ended);
            self.stand_at_the_start(Jump::Reset, &orders.raw);
        } else if self.practice.is_on() && (orders.wants_reset || (orders.wants_recovery && !self.is_faulted)) {
            self.is_faulted = false;
            if orders.wants_reset {
                self.recent_faults = [None; 2];
            }
            self.begin_attempt(&orders.raw);
        } else if orders.wants_reset {
            self.stand_at_the_start(Jump::Reset, &orders.raw);
        } else if orders.wants_recovery && !self.is_faulted {
            let stand = self.back_on_the_road();
            self.put(Jump::Recovery, &stand, self.same_tyres(), &orders.raw);
        } else if !has_new_car {
            if !orders.wants_practice {
                return self.go_on(now, &orders);
            }
            self.practise(&orders.raw);
            // What came of it is told also if a pause begins with it.
            let news = self.go_on(now, &orders);
            return news.or_else(|| Some(self.news(now)));
        }
        Some(self.news(now))
    }

    fn next_turn(&self, now: u64) -> u64 {
        if self.is_held { now + IDLE } else { self.clock.due() }
    }

    fn finish(&mut self) {
        self.notebook.finish();
    }

    fn fresh_notes(&mut self) -> &mut Vec<Note> {
        &mut self.notebook.fresh
    }

    fn see_others(&self, others: &mut Vec<Seen>) {
        others.clear();
    }

    fn car(&self) -> CarNow {
        let Snapshot { epoch, rack_force, .. } = self.latest;
        let feel = if self.is_faulted || !self.practice.has_force() { None } else { Some(Feel { rack_force, speed: speed_of(&self.latest) }) };
        CarNow { steering: steering_of(&self.car), epoch, feel }
    }

    fn timing(&self) -> Timing {
        Timing { steps: self.steps, dropped: self.clock.dropped, faults: self.faults, longest_step_us: 0 }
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

pub(super) fn steering_of(car: &Car) -> Steering {
    Steering { lock: car.chassis.steering_lock, arm: car.chassis.steering_arm * car.chassis.steering_feel }
}

/// In m/s, whichever way it goes.
pub(super) fn speed_of(car: &Snapshot) -> f64 {
    car.body.velocity.length()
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
