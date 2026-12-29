use super::*;
use math::{vec3, Quat, IDENTITY, UP, ZERO};
use tb_types::{AidsReport, Body, ControlInput, Ribs, Snapshot, SurfaceKind, TrackPoint, Wheel};

const LENGTH: f64 = 1000.0;

/// A car that goes along a track of 1000 m as the test says.
#[derive(Clone, Copy)]
struct Script {
    seen: Snapshot,
}

impl Script {
    fn at(distance: f64) -> Script {
        let wheel = Wheel {
            centre: ZERO,
            steer: 0.0,
            lean: 0.0,
            angle: 0.0,
            spin: 0.0,
            load: 2500.0,
            slip_ratio: 0.0,
            slip_tangent: 0.0,
            grip_used: 0.0,
            tread_temperature: 50.0,
            wear: 0.0,
            condition: 1.0,
            surface: SurfaceKind::Asphalt,
            ribs: Ribs::NONE,
            bumps: 0.0,
        };
        Script {
            seen: Snapshot {
                tick: 0,
                epoch: 0,
                fault: None,
                body: Body { position: ZERO, velocity: ZERO, orientation: IDENTITY, angular_velocity: ZERO },
                acceleration: ZERO,
                wheels: [wheel; 4],
                engine_speed: 300.0,
                engine_torque: 0.0,
                is_stalled: false,
                gear: 3,
                next_gear: 3,
                control: ControlInput::NONE,
                aids: AidsReport::NONE,
                rack_force: 0.0,
                place: Some(TrackPoint { distance, offset: 0.0 }),
                last_blow: None,
                wall_speed: 0.0,
            },
        }
    }

    /// One tick at this speed in m/s along the track, below 0 against it. The car points where it goes.
    fn go(&mut self, speed: f64) -> &Snapshot {
        let place = self.seen.place.as_mut().unwrap();
        place.distance = (place.distance + speed * 1e-3).rem_euclid(LENGTH);
        self.seen.tick += 1;
        self.seen.body.velocity = vec3(speed, 0.0, 0.0);
        self.seen.body.orientation = if speed < 0.0 { Quat::about(UP, std::f64::consts::PI) } else { IDENTITY };
        &self.seen
    }

    fn stand_on(&mut self, surface: SurfaceKind) {
        for wheel in &mut self.seen.wheels {
            wheel.surface = surface;
        }
    }
}

/// A drive at 50 m/s that begins the piece at 950 m and ends it 100 m later, over the line.
fn making() -> (Maker, Script) {
    let mut maker = Maker::new(LENGTH).unwrap();
    let mut car = Script::at(820.0);
    for _ in 0..LEAD {
        assert!(maker.after(car.go(50.0)).is_none());
    }
    assert!(maker.press(&car.seen) == Press::Started);
    (maker, car)
}

fn made() -> (Drill, Script) {
    let (mut maker, mut car) = making();
    let start = car;
    for _ in 0..2000 {
        assert!(maker.after(car.go(50.0)).is_none());
    }
    let Press::Made(made) = maker.press(&car.seen) else { panic!() };
    assert!((made.end() - 100.0).abs() < 1e-6 && maker.progress().is_none());
    (Drill::new(made, 3), start)
}

/// At the start of the piece, in the tick after the handover.
fn driving() -> (Drill, Script) {
    let (mut drill, start) = made();
    assert!(drill.again().is_none());
    for i in 0..3 {
        assert!(drill.stage() == Stage::LeadIn { left: 3 - i });
        assert!(drill.after(&start.seen) == if i == 2 { Next::HandOver } else { Next::Nothing });
    }
    assert!(drill.stage() == Stage::Driving { ticks: 0 });
    (drill, start)
}

fn over(next: Next) -> Option<Outcome> {
    if let Next::Over(outcome) = next { Some(outcome) } else { None }
}

/// Goes on until the attempt is over, and gives how it went.
fn drive(drill: &mut Drill, mut step: impl FnMut(u64) -> Snapshot) -> Outcome {
    for tick in 1..100_000 {
        if let Some(outcome) = over(drill.after(&step(tick))) {
            return outcome;
        }
    }
    panic!()
}

#[test]
fn the_same_drive_takes_the_same_time_as_the_first_one() {
    let (mut drill, mut car) = driving();
    let outcome = drive(&mut drill, |_| *car.go(50.0));
    let first = outcome.against.unwrap();
    assert!(outcome.end == End::Done && outcome.number == 1 && outcome.mark == first && first.ticks == 2000);
    // The driver keeps the car, and then it begins again.
    for _ in 1..DONE {
        assert!(drill.after(car.go(50.0)) == Next::Nothing);
    }
    assert!(drill.after(car.go(50.0)) == Next::Again);
}

#[test]
fn the_best_attempt_is_what_counts_and_not_the_first_drive() {
    let (mut drill, start) = driving();
    let mut against = Vec::new();
    for speed in [40.0, 45.0, 42.0, 60.0] {
        let mut car = start;
        let outcome = drive(&mut drill, |_| *car.go(speed));
        against.push(outcome.against.unwrap().ticks);
        assert!(outcome.is_best == (speed != 42.0));
        assert!(drill.again().is_none());
        for _ in 0..3 {
            drill.after(&start.seen);
        }
    }
    // The first drive took 2000, and is forgotten once an attempt is done, though that was slower.
    // One tick more or less is a matter of rounding.
    let near = |ticks: u64, expected: u64| ticks.abs_diff(expected) <= 1;
    for (ticks, expected) in against.into_iter().zip([2000, 2500, 2223, 2223]) {
        assert!(near(ticks, expected));
    }
    assert!(near(drill.best().unwrap().ticks, 1667) && drill.count() == 5);
}

/// Each reason alone, with the tick in which it comes.
#[test]
fn an_attempt_fails_for_each_reason() {
    let failed = |ticks: u64, reason: Reason, step: fn(&mut Script, u64)| {
        let (mut drill, mut car) = driving();
        let mut last = 0;
        let outcome = drive(&mut drill, |tick| {
            step(&mut car, tick);
            last = tick;
            car.seen
        });
        assert!(outcome.end == End::Failed(reason) && last == ticks);
        assert!(drill.stage() == Stage::Over { left: FAILED } && drill.best().unwrap().ticks == 2000);
    };
    failed(500, Reason::OffTrack, |car, tick| {
        car.go(50.0);
        if tick == 500 {
            car.stand_on(SurfaceKind::Grass);
        }
    });
    // To another stretch of the track.
    failed(500, Reason::OffTrack, |car, tick| {
        car.go(if tick == 500 { 6000.0 } else { 50.0 });
    });
    failed(501, Reason::Backwards, |car, tick| {
        car.go(50.0);
        if tick > 500 {
            car.seen.body.orientation = Quat::about(UP, 2.0);
        }
    });
    // Turned round, and 10 m back at 20 m/s.
    failed(1000, Reason::CameBack, |car, tick| {
        car.go(if tick <= 500 { 50.0 } else { -20.001 });
    });
    failed(1500, Reason::TooSlow, |car, tick| {
        car.go(if tick <= 500 { 50.0 } else { 1.9 });
    });
    failed(16_000, Reason::TooLong, |car, _| {
        car.go(2.1);
    });
}

#[test]
fn a_failure_in_the_tick_of_the_end_point_counts() {
    let (mut drill, mut car) = driving();
    let outcome = drive(&mut drill, |tick| {
        car.go(50.0);
        if tick == 2000 {
            car.stand_on(SurfaceKind::Gravel);
        }
        car.seen
    });
    assert!(outcome.end == End::Failed(Reason::OffTrack));
}

#[test]
fn going_back_a_little_brings_the_end_no_closer() {
    let (mut drill, mut car) = driving();
    // 5 m back and forth again.
    let outcome = drive(&mut drill, |tick| *car.go(if (501..=600).contains(&tick) { -50.0 } else { 50.0 }));
    assert!(outcome.end == End::Done && outcome.mark.ticks == 2200);
}

#[test]
fn faults_and_restarts() {
    let (mut drill, start) = driving();
    let outcome = over(drill.fault()).unwrap();
    assert!(outcome.end == End::Failed(Reason::Fault) && drill.is_stuck() && !drill.has_force());
    for _ in 1..FAILED {
        assert!(drill.wait() == Next::Nothing);
    }
    assert!(drill.wait() == Next::Again && drill.again().is_none() && !drill.is_stuck());
    // In the lead-in it would come again each time.
    assert!(drill.fault() == Next::Quit);
    for _ in 0..3 {
        drill.after(&start.seen);
    }
    let given_up = drill.again().unwrap();
    assert!(given_up.end == End::Restarted && given_up.number == 2);
    let (mut drill, _) = made();
    assert!(drill.fault() == Next::Again);
}

#[test]
fn a_pause_goes_on_only_where_the_driver_has_the_car() {
    let (mut drill, start) = made();
    assert!(drill.begins_again_after_a_pause());
    drill.again();
    assert!(!drill.begins_again_after_a_pause());
    drill.after(&start.seen);
    assert!(drill.begins_again_after_a_pause());
    let (drill, _) = driving();
    assert!(!drill.begins_again_after_a_pause());
}

#[test]
fn a_wheel_has_a_force_only_while_the_driver_has_the_car() {
    let (mut drill, mut car) = driving();
    let mut ticks = Vec::new();
    for tick in 0..2000 + DONE {
        if drill.has_force() {
            ticks.push(tick);
        }
        drill.after(car.go(50.0));
    }
    assert!(ticks == (300..2000 + DONE - 100).collect::<Vec<u32>>());
    // It has to wait for as long if the attempt fails at once.
    let (mut drill, mut car) = driving();
    car.seen.body.velocity = car.seen.body.velocity * -1.0;
    assert!(matches!(drill.after(&car.seen), Next::Over(_)));
    let waited = (1..FAILED).filter(|_| {
        let has_none = !drill.has_force();
        drill.after(&car.seen);
        has_none
    });
    assert!(waited.count() == 299 + 99);
}

#[test]
fn key_speeds() {
    let braked = |from: u64, to: u64| {
        let (mut drill, mut car) = driving();
        if from == 0 {
            car.seen.control.brake = 1.0;
            drill.again();
            for _ in 0..3 {
                drill.after(&car.seen);
            }
        }
        drive(&mut drill, |tick| {
            car.seen.control.brake = if tick >= from && tick < to { 0.2 } else { 0.05 };
            *car.go(if tick == 700 { 30.0 } else if tick > 1000 { 40.0 } else { 50.0 })
        })
        .mark
        .keys
    };
    let keys = braked(500, 600);
    assert!(keys.lowest_speed == 30.0 && keys.last_speed == 40.0);
    assert!(matches!(keys.braking, Braking::At(at) if (at - 25.0).abs() < 1e-6));
    // A tap is no braking.
    assert!(braked(500, 599).braking == Braking::Never);
    assert!(braked(0, 200).braking == Braking::FromTheStart);
}

#[test]
fn a_start_needs_a_whole_and_clean_lead_in() {
    let mut maker = Maker::new(LENGTH).unwrap();
    let mut car = Script::at(100.0);
    for _ in 1..LEAD {
        maker.after(car.go(30.0));
    }
    assert!(maker.press(&car.seen) == Press::Refused(Refusal::JustPut));
    maker.after(car.go(30.0));
    let mut lost = car.seen;
    lost.place = None;
    assert!(maker.press(&lost) == Press::Refused(Refusal::NoTrack));
    car.stand_on(SurfaceKind::Grass);
    maker.after(car.go(30.0));
    car.stand_on(SurfaceKind::Kerb);
    for tick in 1..=LEAD {
        assert!(maker.press(&car.seen) == Press::Refused(Refusal::WasOff), "{tick}");
        maker.after(car.go(30.0));
    }
    assert!(maker.press(&car.seen) == Press::Started);
}

#[test]
fn the_end_is_neither_a_slip_nor_too_close() {
    let (mut maker, mut car) = making();
    for _ in 1..1000 {
        maker.after(car.go(1.0));
        assert!(maker.press(&car.seen) == Press::Ignored);
    }
    maker.after(car.go(1.0));
    assert!(maker.press(&car.seen) == Press::Refused(Refusal::TooClose));
    for _ in 0..1000 {
        maker.after(car.go(20.0));
    }
    assert!(matches!(maker.press(&car.seen), Press::Made(_)));
}

#[test]
fn a_start_is_forgotten() {
    let (mut maker, _) = making();
    assert!(maker.put() == Some(Forgotten::Put) && maker.put().is_none());
    let forgotten = |speed: f64| {
        let (mut maker, mut car) = making();
        (1..200_000).find_map(|tick| maker.after(car.go(speed)).map(|why| (tick, why))).unwrap()
    };
    assert!(forgotten(5.0) == (90_000, Forgotten::TooLong));
    let (tick, why) = forgotten(50.0);
    assert!(why == Forgotten::TooFar && (15_000..=15_001).contains(&tick));
}

#[test]
fn a_first_drive_with_a_mistake_makes_an_exercise_without_a_time_to_beat() {
    let (mut maker, mut car) = making();
    for tick in 0..2000 {
        car.stand_on(if tick == 700 { SurfaceKind::Grass } else { SurfaceKind::Asphalt });
        maker.after(car.go(50.0));
    }
    let Press::Made(made) = maker.press(&car.seen) else { panic!() };
    let drill = Drill::new(made, 3);
    assert!(drill.best().is_none() && drill.last().end == End::Failed(Reason::OffTrack));
    // It is over like any other, but not for as long as a failed attempt.
    assert!(drill.stage() == Stage::Over { left: DONE });
}
