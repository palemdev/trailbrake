//! The steering wheel in the session. A made-up base stands in for the device.

use super::*;
use super::super::cockpit::{Cockpit, WheelOrder};
use super::super::racer::Racer;
use ::wheel::{Failure, Found, Outcome, Tuning};
use input::{AxisAt, PedalAxis, Rig, RimAxis};
use race::Fate;
use std::sync::{Arc, Mutex};
use tb_types::{AllWheelAxes, WheelAxes, WheelId};
use wheel_seat::{Fitting, Line};

const WHEEL: WheelId = WheelId(7);
const HALF_TURN: f64 = 7.853981633974483;
const BASE: f64 = 8.0;

/// The rim, its motor and the pedals. Its motor may turn the wrong way.
struct Base {
    angle: f64,
    rate: f64,
    is_reversed: bool,
    is_there: bool,
    /// Somebody holds the rim where it is.
    is_held: bool,
    pedals: [f64; 2],
    /// The last one, and how many came.
    level: f64,
    swaps: u64,
}

impl Base {
    /// One ms.
    fn step(&mut self) {
        let sign = if self.is_reversed { -1.0 } else { 1.0 };
        let motor = sign * self.level * BASE;
        if self.is_held {
            self.rate = 0.0;
            return;
        }
        let friction = 0.1;
        let free = self.rate + motor / 0.05 * 1e-3;
        let brake = friction / 0.05 * 1e-3;
        self.rate = if free.abs() <= brake { 0.0 } else { free - brake * free.signum() };
        self.angle = (self.angle + self.rate * 1e-3).clamp(-HALF_TURN, HALF_TURN);
    }
}

#[derive(Clone)]
struct Desk(Arc<Mutex<Base>>);

impl Line for Desk {
    fn swap(&mut self, level: f64) -> Option<AllWheelAxes> {
        let mut base = self.0.lock().unwrap();
        base.level = level;
        base.swaps += 1;
        let mut all = AllWheelAxes::NONE;
        if base.is_there {
            let axis = |share: f64| (share * 32767.0) as i16;
            let [throttle, brake] = base.pedals.map(|pedal| axis(2.0 * pedal - 1.0));
            // Right is the larger number.
            let rim = axis(-base.angle / HALF_TURN);
            all.0[1] = WheelAxes { device: WHEEL.0, age: 0, axes: [rim, 0, throttle, brake, 0, 0, 0, 0] };
        }
        Some(all)
    }
}

impl Desk {
    fn new() -> Desk {
        Desk(Arc::new(Mutex::new(Base {
            angle: 0.0,
            rate: 0.0,
            is_reversed: false,
            is_there: true,
            is_held: true,
            pedals: [0.0; 2],
            level: 0.0,
            swaps: 0,
        })))
    }

    fn set(&self, change: impl FnOnce(&mut Base)) {
        change(&mut self.0.lock().unwrap());
    }

    fn level(&self) -> f64 {
        self.0.lock().unwrap().level
    }
}

fn rig() -> Rig {
    let at = |axis| AxisAt { wheel: WHEEL, axis };
    let pedal = |axis| PedalAxis { at: at(axis), rest: -32767, end: 32767, from: 0.0, to: 1.0 };
    Rig {
        rim: RimAxis { at: at(0), left: -32767, right: 32767, half_turn: HALF_TURN },
        throttle: pedal(2),
        brake: pedal(3),
    }
}

fn fitting() -> Fitting {
    Fitting {
        rig: rig(),
        tuning: Tuning { half_range: HALF_TURN, strength: 0.4, damping: 1.0, base: BASE, inertia: 0.3, delay: 0.1 },
        motor: Some(Found { is_reversed: false, inertia: 0.05, delay: 0.004, friction: 0.1 }),
    }
}

fn by_wheel() -> RawInput {
    RawInput { source: Source::Wheel, is_automatic: true, ..RawInput::NONE }
}

/// The thread's loop on a made-up clock, with the main thread's orders in every 16th ms.
struct Lane<E> {
    engine: E,
    cockpit: Cockpit<Desk>,
    desk: Desk,
    orders: Orders,
    now: u64,
    wakes: u64,
    main_thread_hangs: bool,
}

type Alone = Lane<Runner<Plane, ()>>;

impl<E: Engine> Lane<E> {
    fn new(engine: E) -> Lane<E> {
        let desk = Desk::new();
        let cockpit = Cockpit::new(desk.clone(), &engine.car(), 0);
        let mut orders = Orders::new();
        orders.raw = by_wheel();
        orders.wheel = Some(WheelOrder::Fit(Some(fitting()), None, false));
        Lane { engine, cockpit, desk, orders, now: 0, wakes: 0, main_thread_hangs: false }
    }

    /// The largest force in so many ms.
    fn run(&mut self, ms: u64) -> f64 {
        let mut most = 0.0f64;
        for i in 0..ms {
            self.now += TICK;
            if i % 16 == 0 && !self.main_thread_hangs {
                self.orders.count += 1;
            }
            self.desk.set(Base::step);
            if self.now >= self.wakes {
                let mut orders = self.orders.take();
                self.cockpit.turn(&mut orders, &self.engine.car(), self.now);
                self.engine.turn(self.now, orders);
                self.wakes = self.engine.next_turn(self.now).min(self.cockpit.next_turn(self.now));
            }
            most = most.max(self.desk.level().abs());
        }
        most
    }

    /// Whatever has just changed, there is no force after a tenth of a second and the ms that the thread sleeps.
    fn is_let_go(&mut self) -> bool {
        self.run(105);
        self.run(700) == 0.0
    }
}

fn alone() -> Alone {
    Lane::new(Runner::new(prepared(), NewTyres::Warm, Plane::FLAT, (), 0))
}

/// In a left bend with some force on the rim.
fn in_a_bend() -> Alone {
    let mut lane = alone();
    lane.run(20);
    lane.desk.set(|base| base.pedals = [0.8, 0.0]);
    lane.run(3000);
    lane.desk.set(|base| (base.angle, base.pedals) = (1.0, [0.3, 0.0]));
    lane.run(1000);
    assert!(lane.desk.level() < -0.05, "{}", lane.desk.level());
    lane
}

#[test]
fn the_rim_and_the_pedals_drive_the_car_in_the_same_tick() {
    let mut lane = alone();
    lane.run(5);
    lane.desk.set(|base| (base.angle, base.pedals) = (0.5 * HALF_TURN, [0.25, 0.75]));
    lane.run(1);
    let control = lane.engine.latest.control;
    assert!(near(control.steering, 0.5, 1e-3) && near(control.throttle, 0.25, 1e-3) && near(control.brake, 0.75, 1e-3));
    let wheel = lane.cockpit.wheel().unwrap();
    assert!(near(wheel.steering, 0.5, 1e-3) && near(wheel.hands.brake, 0.75, 1e-3));
    // Another device drives, and the wheel only looks on.
    lane.orders.raw = RawInput { throttle: 1.0, source: Source::Gamepad, ..by_wheel() };
    lane.run(200);
    let control = lane.engine.latest.control;
    assert!(control.steering == 0.0 && control.throttle == 1.0 && control.brake == 0.0);
    assert!(near(lane.cockpit.wheel().unwrap().hands.brake, 0.75, 1e-3));
}

/// The rack's force of a left bend wants to turn the wheels back, to the right.
#[test]
fn the_force_is_the_cars() {
    let lane = in_a_bend();
    assert!(lane.engine.latest.rack_force < 0.0);
    let status = lane.cockpit.wheel().unwrap().status;
    assert!(status.torque < -0.4 && near(lane.desk.level(), status.torque / BASE, 0.01) && status.lost.is_none());
}

#[test]
fn whatever_takes_the_car_from_the_wheel_takes_the_force() {
    let breaks: [fn(&mut Alone); 6] = [
        |lane| lane.orders.is_paused = true,
        |lane| lane.orders.raw.source = Source::Gamepad,
        |lane| lane.orders.raw.source = Source::Keyboard,
        |lane| lane.desk.set(|base| base.is_there = false),
        |lane| lane.orders.wheel = Some(WheelOrder::Fit(None, None, false)),
        |lane| lane.orders.wheel = Some(WheelOrder::Fit(Some(Fitting { motor: None, ..fitting() }), None, false)),
    ];
    for (i, break_it) in breaks.iter().enumerate() {
        let mut lane = in_a_bend();
        break_it(&mut lane);
        assert!(lane.is_let_go(), "{i}");
    }
}

/// A faulted car, for which only a reset helps.
#[test]
fn a_fault_and_every_jump_begin_without_a_force() {
    let mut lane = in_a_bend();
    for _ in 0..3 {
        lane.engine.state.chassis.velocity.x = f64::NAN;
        lane.run(2);
        assert!(lane.desk.level() == 0.0);
    }
    assert!(lane.engine.news(0).is_faulted && lane.run(1000) == 0.0);
    let jumps: [fn(&mut Orders); 4] = [
        |orders| orders.wants_reset = true,
        |orders| orders.wants_begin = true,
        |orders| orders.wants_recovery = true,
        |orders| orders.next_car = Prepared::of(other_car(), None),
    ];
    for jump in jumps {
        let mut lane = in_a_bend();
        let before = lane.desk.level().abs();
        jump(&mut lane.orders);
        lane.run(2);
        assert!(lane.desk.level() == 0.0 && before > 0.05);
        // It comes back slowly.
        assert!(lane.run(50) <= 0.1);
    }
}

/// Nobody could pause the game then.
#[test]
fn a_main_thread_that_hangs_ends_the_force() {
    let mut lane = in_a_bend();
    lane.main_thread_hangs = true;
    lane.run(450);
    assert!(lane.desk.level() != 0.0);
    lane.run(160);
    assert!(lane.run(1000) == 0.0);
    lane.main_thread_hangs = false;
    lane.run(1000);
    assert!(lane.desk.level() != 0.0);
}

#[test]
fn without_the_devices_the_car_keeps_its_bend_and_gets_no_pedal() {
    let mut lane = in_a_bend();
    let before = lane.engine.latest.control;
    lane.desk.set(|base| base.is_there = false);
    lane.run(10);
    let control = lane.engine.latest.control;
    assert!(control.steering == before.steering && before.throttle > 0.2 && control.throttle == 0.0 && control.brake == 0.0);
    assert!(lane.cockpit.wheel().unwrap().status.lost.is_some());
}

/// A foot on the throttle needn't come off it for a new setting, another car or another session.
#[test]
fn it_goes_on_knowing_the_pedals() {
    let mut lane = in_a_bend();
    let throttle = |lane: &Alone| lane.engine.latest.control.throttle;
    lane.orders.wheel = Some(WheelOrder::Fit(Some(Fitting { motor: None, ..fitting() }), None, false));
    lane.run(2);
    assert!(near(throttle(&lane), 0.3, 1e-3));
    let mut slower = car();
    slower.chassis.steering_lock = 0.4;
    lane.orders.next_car = Prepared::of(slower, None);
    lane.run(3);
    assert!(near(throttle(&lane), 0.3, 1e-3));

    let reader = lane.cockpit.wheel().unwrap().reader;
    for (before, expected) in [(Some(reader), 0.3), (None, 0.0)] {
        let mut next = alone();
        next.desk.set(|base| base.pedals = [0.3, 0.0]);
        next.orders.wheel = Some(WheelOrder::Fit(Some(fitting()), before, false));
        next.run(5);
        assert!(near(throttle(&next), expected, 1e-3));
    }
}

fn testing(is_reversed: bool) -> Alone {
    let mut lane = alone();
    lane.orders.is_paused = true;
    lane.desk.set(|base| (base.is_held, base.is_reversed) = (false, is_reversed));
    lane.run(50);
    lane.orders.wheel = Some(WheelOrder::Test { rig: rig(), base: BASE });
    lane
}

#[test]
fn the_motor_is_tested_while_the_car_waits() {
    for is_reversed in [false, true] {
        let mut lane = testing(is_reversed);
        let most = lane.run(15_000);
        let test = lane.cockpit.test().unwrap();
        let Outcome::Found(found) = test.outcome else { panic!("{test:?}") };
        assert!(found.is_reversed == is_reversed && near(found.inertia, 0.05, 0.017) && test.progress == 1.0);
        assert!(most > 0.01 && most * BASE <= 1.5 + 1e-9);
        assert!(lane.run(1000) == 0.0 && lane.engine.steps == 0 && lane.cockpit.wheel().is_none());
        // With what it found, the car can be driven.
        lane.orders.wheel = Some(WheelOrder::Fit(Some(Fitting { motor: Some(found), ..fitting() }), None, false));
        lane.run(10);
        assert!(lane.cockpit.test().is_none() && lane.cockpit.wheel().is_some());
    }
}

#[test]
fn the_test_ends_at_once_if_somebody_wants_to_drive_or_nobody_is_there() {
    let ends: [(u64, fn(&mut Alone)); 4] = [
        (0, |lane| lane.orders.is_paused = false),
        (500, |lane| lane.main_thread_hangs = true),
        (0, |lane| lane.desk.set(|base| base.is_there = false)),
        (0, |lane| lane.orders.wheel = Some(WheelOrder::Fit(None, None, false))),
    ];
    for (i, (patience, end)) in ends.into_iter().enumerate() {
        let mut lane = testing(false);
        let mut waited = 0;
        while lane.desk.level().abs() < 0.02 {
            lane.run(1);
            waited += 1;
            assert!(waited < 10_000);
        }
        end(&mut lane);
        lane.run(patience);
        assert!(lane.is_let_go(), "{i}");
        let outcome = lane.cockpit.test().map(|test| test.outcome);
        assert!(if i == 3 { outcome.is_none() } else { outcome == Some(Outcome::Failed(Failure::Lost)) }, "{i} {outcome:?}");
    }
}

#[test]
fn a_base_of_no_strength_is_not_tested() {
    for base in [0.0, -5.0, 1000.0, f64::NAN] {
        let mut lane = testing(false);
        lane.orders.wheel = Some(WheelOrder::Test { rig: rig(), base });
        assert!(lane.run(3000) == 0.0 && lane.cockpit.test().is_none());
    }
}

/// In a race, the player has the car on the grid, while racing and for some seconds after the finish.
#[test]
fn in_a_race_there_is_a_force_only_for_who_drives() {
    let racer = Racer::new(racing::contest(&[0.8], 1), (), 0).unwrap();
    let mut lane = Lane::new(racer);
    lane.run(100);
    assert!(lane.engine.car().feel.is_some());
    lane.desk.set(|base| base.pedals = [0.8, 0.0]);
    while lane.engine.news(0).race.unwrap().phase != race::Phase::Racing {
        lane.run(100);
    }
    lane.run(2500);
    lane.desk.set(|base| base.angle = 0.5);
    let mut waited = 0;
    while lane.desk.level().abs() < 0.03 {
        lane.run(1);
        waited += 1;
        assert!(waited < 2000);
    }
    lane.orders.wants_recovery = true;
    lane.run(2);
    // It is put back at once and the force begins from nothing, or it has to wait for a place without any.
    let is_waiting = matches!(lane.engine.news(0).race.unwrap().fate(), Fate::Waiting { .. });
    assert!(if is_waiting { lane.engine.car().feel.is_none() } else { lane.desk.level().abs() < 0.003 });
    lane.run(3000);
    // Whoever leaves the race has no car.
    lane.engine.contest.step(&[race::Order { wish: race::Wish::Leave, ..race::Order::NONE }]);
    assert!(lane.engine.car().feel.is_none() && lane.is_let_go());
    // The computer drives on behind the results, also a car that is still in the race.
    lane.engine.player = 1;
    assert!(lane.engine.news(0).race.unwrap().fate() == Fate::Racing && lane.engine.car().feel.is_none());
}

/// The rim is thrown to the left at 1150 degrees/s in a left bend, against a force to the right.
fn run_away(lane: &mut Alone) {
    for _ in 0..180 {
        lane.desk.set(|base| base.angle = (base.angle + 0.02).min(HALF_TURN));
        lane.run(1);
    }
    lane.desk.set(|base| base.angle = 1.0);
    lane.run(110);
    assert!(lane.cockpit.is_locked && lane.desk.level() == 0.0);
}

fn fit(lane: &mut Alone, fitting: Option<Fitting>) {
    lane.orders.wheel = Some(WheelOrder::Fit(fitting, None, false));
    lane.run(1);
}

#[test]
fn a_rim_that_ran_away_stays_without_a_force_until_the_player_wants_it() {
    let weaker = Fitting { tuning: Tuning { strength: 0.35, ..fitting().tuning }, ..fitting() };
    let changes: [fn(&mut Alone, Fitting); 5] = [
        |_, _| {},
        // Another strength.
        |lane, weaker| fit(lane, Some(weaker)),
        // Unplugged, and plugged in again.
        |lane, _| {
            fit(lane, None);
            lane.run(300);
            fit(lane, Some(fitting()));
        },
        // Another car.
        |lane, _| lane.engine.car.chassis.steering_arm *= 1.1,
        // A test of the motor that finds nothing.
        |lane, _| {
            lane.orders.wheel = Some(WheelOrder::Test { rig: rig(), base: BASE });
            lane.run(50);
            fit(lane, Some(fitting()));
        },
    ];
    for i in 0..changes.len() {
        let mut lane = in_a_bend();
        run_away(&mut lane);
        changes[i](&mut lane, weaker);
        lane.run(1);
        // A pedal has to be seen at rest once after some of them.
        lane.desk.set(|base| base.pedals = [0.0, 0.0]);
        lane.run(20);
        lane.desk.set(|base| base.pedals = [0.3, 0.0]);
        assert!(lane.run(1500) == 0.0, "{i}");
        lane.orders.wants_force = true;
        let (soon, later) = (lane.run(50), lane.run(1000));
        // It comes back over half a second.
        assert!(soon < 0.25 * later && later > 0.03, "{i}: {soon} {later}");
    }
}

#[test]
fn a_lock_goes_over_to_the_next_session_and_ends_without_a_wheel_too() {
    for wants_force in [false, true] {
        let mut lane = in_a_bend();
        lane.orders.wheel = Some(WheelOrder::Fit(Some(fitting()), None, true));
        assert!(lane.run(1) < 0.2 && lane.run(800) == 0.0);
        fit(&mut lane, None);
        lane.orders.wants_force = wants_force;
        lane.run(1);
        fit(&mut lane, Some(fitting()));
        assert!((lane.run(1500) > 0.03) == wants_force);
    }
}

/// The same tyres push twice as hard on a rack with half the arm, and the rim feels the same. It would feel twice as much
/// with the arm of the car before.
#[test]
fn another_car_has_another_steering() {
    let (mut same, mut other) = (in_a_bend(), in_a_bend());
    other.engine.car.chassis.steering_arm *= 0.5;
    assert!(other.run(1) < 0.01);
    same.run(1201);
    other.run(1200);
    let (before, now) = (same.desk.level(), other.desk.level());
    assert!(near(now / before, 1.0, 0.05), "{now} {before}");
}

#[test]
fn a_passed_test_of_the_motor_ends_a_lock() {
    let mut lane = testing(false);
    lane.orders.wheel = Some(WheelOrder::Fit(None, None, true));
    lane.run(1);
    lane.orders.wheel = Some(WheelOrder::Test { rig: rig(), base: BASE });
    lane.run(12_000);
    assert!(matches!(lane.cockpit.test().unwrap().outcome, Outcome::Found(_)));
    fit(&mut lane, Some(fitting()));
    assert!(!lane.cockpit.is_locked);
}

/// All of it on the real thread, and at the end the rim is free.
#[test]
#[unconfined]
fn the_real_thread_holds_the_wheel_and_lets_go_of_it() {
    let desk = Desk::new();
    let session = Session::start(car(), None, NewTyres::Warm, Plane::FLAT, (), desk.clone(), true).unwrap();
    assert!(session.read().wheel.is_none());
    session.fit_wheel(Some(fitting()), None, false);
    thread::sleep(Duration::from_millis(20));
    let seen = session.read().wheel.unwrap();
    assert!(seen.hands.throttle == 0.0 && desk.0.lock().unwrap().swaps > 1);
    desk.set(|base| (base.angle, base.pedals) = (1.5, [1.0, 0.0]));
    for _ in 0..150 {
        session.drive(&by_wheel(), false);
        thread::sleep(Duration::from_millis(10));
    }
    let reading = session.read();
    assert!(near(reading.latest.control.steering, 1.5 / HALF_TURN, 1e-3) && reading.latest.control.throttle == 1.0);
    assert!(desk.level() != 0.0 && reading.wheel.unwrap().status.torque != 0.0 && reading.test.is_none());
    session.stop(&mut Vec::new());
    assert!(desk.level() == 0.0);
}
