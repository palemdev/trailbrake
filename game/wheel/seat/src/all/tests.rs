use super::*;
use input::{AxisAt, PedalAxis, RimAxis};
use tb_types::{WheelAxes, WheelId};
use wheel::Outcome;

const WHEEL: WheelId = WheelId(4);
const HALF_TURN: f64 = 7.853981633974483;
const CAR: Steering = Steering { lock: 0.5585, arm: 0.12 };
/// Enough for the limit at any strength.
const HARD: Feel = Feel { rack_force: 4000.0, speed: 30.0 };
const MS: u64 = 1000;

fn fitting() -> Fitting {
    let at = |axis| AxisAt { wheel: WHEEL, axis };
    let pedal = |axis| PedalAxis { at: at(axis), rest: -32768, end: 32767, from: 0.0, to: 1.0 };
    Fitting {
        rig: Rig {
            rim: RimAxis { at: at(0), left: -32768, right: 32767, half_turn: HALF_TURN },
            throttle: pedal(1),
            brake: pedal(2),
            soft_brake: 0.0,
        },
        tuning: Tuning { half_range: HALF_TURN, strength: 0.4, damping: 1.0, road: 1.0, least: 0.0, base: 8.0, inertia: 0.3, delay: 0.1 },
        motor: Some(Found { is_reversed: false, inertia: 0.05, delay: 0.008, friction: 0.1 }),
    }
}

/// What stands in for the backend, and remembers the last force.
struct Desk {
    all: AllWheelAxes,
    works: bool,
    level: f64,
}

impl Desk {
    fn new() -> Desk {
        let mut all = AllWheelAxes::NONE;
        all.0[2] = WheelAxes { device: WHEEL.0, age: 0, axes: [0, -32768, -32768, 0, 0, 0, 0, 0] };
        Desk { all, works: true, level: 0.0 }
    }
}

impl Line for Desk {
    fn swap(&mut self, level: f64) -> Option<AllWheelAxes> {
        self.level = level;
        if self.works { Some(self.all) } else { None }
    }
}

struct Drive {
    seat: Seat,
    desk: Desk,
    now: u64,
}

impl Drive {
    fn new(fitting: &Fitting) -> Drive {
        Drive { seat: Seat::new(fitting, &CAR, None).unwrap(), desk: Desk::new(), now: 5_000_000 }
    }

    /// So many ms, and the highest force in them.
    fn on(&mut self, ms: u64, is_driving: bool) -> f64 {
        let mut most = 0.0f64;
        for _ in 0..ms {
            self.now += MS;
            let _ = self.seat.turn(&mut self.desk, &HARD, is_driving, self.now);
            most = most.max(self.desk.level.abs());
        }
        most
    }

    /// With the whole force.
    fn driving(fitting: &Fitting) -> Drive {
        let mut drive = Drive::new(fitting);
        drive.on(700, true);
        assert!((drive.desk.level - 0.8).abs() < 1e-3 && drive.seat.status().phase == Phase::On);
        drive
    }

    /// It let go within a tenth of a second and stays so, whatever the game wants.
    fn is_let_go(&mut self, is_driving: bool) -> bool {
        self.on(101, is_driving);
        self.on(400, is_driving) == 0.0
    }
}

#[test]
fn the_force_rises_slowly_to_its_limit() {
    let mut drive = Drive::new(&fitting());
    // 40% of 16 N m on a base of 8.
    assert!((fitting().most() - 0.8).abs() < 1e-9);
    assert!(drive.on(100, true) < 0.17);
    assert!(drive.on(150, true) < 0.41);
    assert!((drive.on(400, true) - 0.8).abs() < 1e-9 && drive.desk.level > 0.0);
    let status = drive.seat.status();
    assert!((status.torque - 6.4).abs() < 1e-9 && status.is_at_limit && status.lost.is_none());
    assert!(status.at_limit > 100 && status.pushed > status.at_limit && status.locks == 0);
}

/// Only what has just come is stronger, also after a turn that came late, and it fades while the force stays.
#[test]
fn a_bump_is_as_strong_as_the_player_wants() {
    let felt = |road: f64, late: u64| {
        let mut wanted = fitting();
        wanted.tuning.road = road;
        let mut drive = Drive::new(&wanted);
        let mut turn = |rack_force: f64, ms: u64| {
            drive.now += ms * MS;
            let _ = drive.seat.turn(&mut drive.desk, &Feel { rack_force, speed: 30.0 }, true, drive.now);
            drive.desk.level
        };
        for _ in 0..1000 {
            turn(300.0, 1);
        }
        let before = turn(300.0, 1);
        turn(360.0, late);
        let bump = turn(360.0, 1) - before;
        for _ in 0..1000 {
            turn(360.0, 1);
        }
        (before, bump, turn(360.0, 1))
    };
    for late in [1, 5] {
        let (before, bump, after) = felt(1.0, late);
        let (same, more, end) = felt(3.0, late);
        assert!(before > 0.0 && bump > 0.0 && after > before);
        assert!((same - before).abs() < 2e-3 && (end - after).abs() < 2e-3, "{before} {same}, {after} {end}");
        assert!(more > 2.0 * bump && more < 3.1 * bump, "{bump} {more}");
    }
}

#[test]
fn a_motor_that_turns_the_other_way_gets_the_other_sign() {
    let mut turned = fitting();
    turned.motor = turned.motor.map(|found| Found { is_reversed: true, ..found });
    let mut drive = Drive::new(&turned);
    drive.on(700, true);
    assert!((drive.desk.level + 0.8).abs() < 1e-3 && drive.seat.status().torque > 6.3);
}

#[test]
fn before_the_motor_was_tested_there_is_no_force() {
    let mut fresh = fitting();
    fresh.motor = None;
    let mut drive = Drive::new(&fresh);
    assert!(drive.on(2000, true) == 0.0 && fresh.most() == 0.0);
    // Steering works all the same.
    drive.desk.all.0[2].axes[0] = -16384;
    let hands = drive.seat.turn(&mut drive.desk, &HARD, true, drive.now + MS).unwrap();
    assert!((drive.seat.steering(&hands) - 0.5).abs() < 1e-3);
}

#[test]
fn what_ends_the_drive_ends_the_force() {
    // A pause, a menu, a lost focus and another device are all the same here.
    let mut drive = Drive::driving(&fitting());
    assert!(drive.is_let_go(false));
    assert!(drive.on(50, true) < 0.1 && drive.on(600, true) > 0.79);
}

#[test]
fn a_device_that_is_lost_gets_no_force() {
    let breaks: [fn(&mut Desk); 4] = [
        |desk| desk.works = false,
        |desk| desk.all = AllWheelAxes::NONE,
        |desk| desk.all.0[2].age = 60_000_000,
        |desk| desk.all.0[2].device = 5,
    ];
    for break_it in breaks {
        let mut drive = Drive::driving(&fitting());
        break_it(&mut drive.desk);
        assert!(drive.is_let_go(true) && drive.seat.status().lost.is_some());
        // Back again, it begins from nothing.
        drive.desk.works = true;
        drive.desk.all = Desk::new().all;
        assert!(drive.on(50, true) < 0.1 && drive.on(600, true) > 0.79);
        assert!(drive.seat.status().lost.is_none());
    }
}

#[test]
fn after_a_stall_it_begins_from_nothing() {
    for stall in [51, 200, 5000, 100_000_000] {
        let mut drive = Drive::driving(&fitting());
        drive.now += stall * MS;
        assert!(drive.on(20, true) < 0.05);
        assert!(drive.on(600, true) > 0.79);
    }
    // What the backend bridges is no stall.
    let mut drive = Drive::driving(&fitting());
    drive.now += 30 * MS;
    assert!((drive.on(1, true) - 0.8).abs() < 1e-3);
}

#[test]
fn a_car_that_is_put_elsewhere_lets_go_at_once() {
    let mut drive = Drive::driving(&fitting());
    drive.seat.jump();
    assert!(drive.on(20, true) < 0.05 && drive.on(600, true) > 0.79);
}

#[test]
fn time_is_the_clocks_and_not_the_ticks() {
    // A game that catches up asks many times at one moment.
    let mut hurried = Drive::new(&fitting());
    for _ in 0..1000 {
        let _ = hurried.seat.turn(&mut hurried.desk, &HARD, true, hurried.now);
    }
    assert!(hurried.desk.level < 0.01);
    // One that idles asks every 4 ms, and lets go as quickly.
    let mut idle = Drive::driving(&fitting());
    for _ in 0..26 {
        idle.now += 4 * MS;
        let _ = idle.seat.turn(&mut idle.desk, &HARD, false, idle.now);
    }
    assert!(idle.desk.level == 0.0);
    // Parts of a ms add up: these are 540 ms, and it takes 500.
    let mut fine = Drive::new(&fitting());
    for _ in 0..900 {
        fine.now += 600;
        let _ = fine.seat.turn(&mut fine.desk, &HARD, true, fine.now);
    }
    assert!(fine.desk.level > 0.79);
    // A clock that goes back is no reason for anything.
    fine.now -= 3000 * MS;
    let _ = fine.seat.turn(&mut fine.desk, &HARD, true, fine.now);
    assert!(fine.desk.level.abs() <= 0.8);
}

/// The motor sees only the last of the steps that are made up for.
#[test]
fn a_late_turn_makes_no_jump() {
    for late in [2, 10, 40, 50] {
        let mut drive = Drive::driving(&fitting());
        let mut before = drive.desk.level;
        for i in 0..100 {
            drive.now += if i == 0 { late * MS } else { MS };
            let _ = drive.seat.turn(&mut drive.desk, &Feel { rack_force: -HARD.rack_force, ..HARD }, true, drive.now);
            // Two ms' worth of an eighth of the limit each.
            assert!((drive.desk.level - before).abs() < 0.8 * 0.26, "{late} {i}");
            before = drive.desk.level;
        }
        assert!((before + 0.8).abs() < 1e-3);
        // But a force that has to go is as quick as the clock.
        let mut ending = Drive::driving(&fitting());
        ending.now += late * MS;
        let _ = ending.seat.turn(&mut ending.desk, &HARD, false, ending.now);
        assert!(ending.desk.level <= 0.8 * (1.0 - 0.01 * late as f64) + 1e-3);
    }
}

#[test]
fn a_rim_that_runs_away_is_let_go_until_the_player_says_so() {
    let mut drive = Drive::driving(&fitting());
    // To the right at 1500 degrees/s, against a force to the left.
    let mut place = -32768.0f64;
    for _ in 0..200 {
        place += 1500.0 / 900.0 * 65535.0 / 1000.0;
        drive.desk.all.0[2].axes[0] = place as i16;
        drive.on(1, true);
    }
    assert!(drive.seat.status().phase == Phase::Locked && drive.seat.status().locks == 1);
    assert!(drive.is_let_go(true) && drive.seat.status().locks == 1);
    drive.seat.jump();
    assert!(drive.is_let_go(true));
    drive.seat.unlock();
    assert!(drive.on(50, true) < 0.1 && drive.on(600, true) > 0.7);
}

#[test]
fn quick_hands_are_no_runaway() {
    // Damping is against them all the time, and says nothing about the motor's direction.
    let mut drive = Drive::new(&fitting());
    let calm = Feel { rack_force: 0.0, speed: 30.0 };
    let mut place = 0.0f64;
    for i in 0..900 {
        drive.now += MS;
        // 1150 degrees/s, once it is all there.
        place += if i > 600 { 1150.0 / 900.0 * 65.535 } else { 0.0 };
        drive.desk.all.0[2].axes[0] = place as i16;
        let _ = drive.seat.turn(&mut drive.desk, &calm, true, drive.now);
    }
    assert!(drive.seat.status().phase == Phase::On && drive.seat.status().locks == 0 && drive.desk.level > 0.0);
}

#[test]
fn a_turning_rim_is_damped_by_its_real_rate() {
    // 400 degrees/s to the left without a force of the car's, asked every ms and every 5 ms.
    for step in [1u64, 5] {
        let mut drive = Drive::new(&fitting());
        let calm = Feel { rack_force: 0.0, speed: 30.0 };
        let mut place = 0.0f64;
        for i in 0..600 / step {
            drive.now += step * MS;
            place -= if i * step > 500 { 400.0 / 900.0 * 65.535 * step as f64 } else { 0.0 };
            drive.desk.all.0[2].axes[0] = place as i16;
            let _ = drive.seat.turn(&mut drive.desk, &calm, true, drive.now);
        }
        // 0.65 N m s/rad at this speed and inertia, on a base of 8 N m.
        let wanted = -0.65 * 400f64.to_radians() / 8.0;
        assert!((drive.desk.level - wanted).abs() < 0.02);
    }
}

#[test]
fn no_number_breaks_it() {
    let odd = [f64::NAN, f64::INFINITY, -1e300, 0.0, 1e300];
    for a in odd {
        for b in odd {
            let mut wrong = fitting();
            wrong.tuning = Tuning { half_range: a, strength: b, damping: a, road: 1.0, least: 0.0, base: b, inertia: a, delay: b };
            wrong.motor = Some(Found { is_reversed: true, inertia: a, delay: b, friction: a });
            let mut drive = Drive::new(&wrong);
            for _ in 0..700 {
                drive.now += MS;
                let _ = drive.seat.turn(&mut drive.desk, &Feel { rack_force: a, speed: b }, true, drive.now);
                assert!(drive.desk.level.abs() <= wrong.most() + 1e-9 && wrong.most() <= 1.0);
            }
        }
    }
    let mut bad = fitting();
    bad.rig.rim.right = bad.rig.rim.left;
    assert!(Seat::new(&bad, &CAR, None).is_none());
}

/// A rim on a base of 8 N m, which turns by what the last call asked for.
fn turn_rim(desk: &mut Desk, state: &mut (f64, f64), way: f64) {
    let push = way * 8.0 * desk.level;
    let (angle, rate) = *state;
    let friction = 0.1;
    let next = if rate == 0.0 && push.abs() <= friction {
        0.0
    } else {
        let against = if rate != 0.0 { math::sign(rate) } else { math::sign(push) };
        let next = rate + (push - against * friction) / 0.05 * 1e-3;
        if next * rate < 0.0 { 0.0 } else { next }
    };
    *state = (angle + next * 1e-3, next);
    desk.all.0[2].axes[0] = (-state.0 / HALF_TURN * 32767.0).round() as i16;
}

#[test]
fn the_bench_finds_out_which_way_the_motor_turns() {
    assert!((Bench::most(8.0) - 1.5 / 8.0).abs() < 1e-9);
    for way in [1.0, -1.0] {
        let mut bench = Bench::new(&fitting().rig, 8.0).unwrap();
        let (mut desk, mut state, mut now) = (Desk::new(), (0.0, 0.0), 7_000_000);
        let mut time = 0;
        while bench.outcome() == Outcome::Running && time < 20_000 {
            now += MS;
            time += 1;
            bench.turn(&mut desk, true, now);
            assert!(desk.level.abs() <= Bench::most(8.0) + 1e-9 && bench.progress() <= 1.0);
            turn_rim(&mut desk, &mut state, way);
        }
        let Outcome::Found(found) = bench.outcome() else { panic!("{:?}", bench.outcome()) };
        assert!(found.is_reversed == (way < 0.0) && found.inertia > 0.03 && found.inertia < 0.07, "{found:?}");
        for _ in 0..101 {
            now += MS;
            bench.turn(&mut desk, true, now);
        }
        assert!(desk.level == 0.0);
    }
}

#[test]
fn the_bench_lets_go_when_it_may_not_or_sees_nothing() {
    for case in 0..4 {
        let mut bench = Bench::new(&fitting().rig, 8.0).unwrap();
        let (mut desk, mut now, mut most) = (Desk::new(), 7_000_000, 0.0f64);
        // The rim is held, so the slow push grows.
        for _ in 0..1000 {
            now += MS;
            bench.turn(&mut desk, true, now);
            most = most.max(desk.level);
        }
        assert!(most > 0.05 && bench.outcome() == Outcome::Running);
        match case {
            0 => {}
            1 => desk.works = false,
            2 => desk.all = AllWheelAxes::NONE,
            _ => now += 400 * MS,
        }
        for _ in 0..102 {
            now += MS;
            bench.turn(&mut desk, case != 0, now);
        }
        assert!(bench.outcome() == Outcome::Failed(wheel::Failure::Lost) && desk.level == 0.0, "{case}");
        // For good.
        (desk.works, desk.all) = (true, Desk::new().all);
        for _ in 0..500 {
            now += MS;
            bench.turn(&mut desk, true, now);
            assert!(desk.level == 0.0);
        }
    }
}

#[test]
fn a_bench_needs_a_strength_that_exists() {
    for base in [0.0, 0.4, -8.0, 1000.0, f64::NAN, f64::INFINITY] {
        assert!(Bench::new(&fitting().rig, base).is_none());
    }
}
