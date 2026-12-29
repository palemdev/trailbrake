use super::puffs::Kind;
use super::{Driven, Effects};
use math::{vec3, IDENTITY};
use tb_types::{AidsReport, AxleInfo, Body, CarInfo, ControlInput, Ribs, Snapshot, SurfaceKind, Wheel, DT};

fn car() -> CarInfo {
    let axle = AxleInfo { position: 1.2, track: 1.5, wheel_radius: 0.3, wheel_width: 0.2, load_at_rest: 2500.0, peak_slip_ratio: 0.1, peak_slip_tangent: 0.1, warm_from: 30.0, warm_to: 80.0 };
    CarInfo {
        front: axle,
        rear: AxleInfo { position: -1.2, ..axle },
        is_front_driven: false,
        mass_height: 0.45,
        length: 3.96,
        width: 1.74,
        steering_lock: 0.5,
        turning_grip: 9.4,
        turning_grip_by_square: 0.0002,
        locking_pedal: 0.735,
        locking_pedal_by_square: 0.0,
        grip_left: tb_types::GripLeft::ALL,
        idle_speed: 90.0,
        speed_limit: 780.0,
        peak_torque: 200.0,
        cylinders: 4,
        shift_speeds: vec![750.0; 5],
        gear_ratios: vec![13.5, 9.2, 6.9, 5.4, 4.3, 3.3],
    }
}

fn rolling(speed: f64) -> Snapshot {
    let wheel = Wheel {
        centre: vec3(1.2, 0.7, -0.2),
        steer: 0.0,
        lean: 0.0,
        spin: speed / 0.3,
        angle: 0.0,
        load: 2500.0,
        slip_ratio: 0.0,
        slip_tangent: 0.0,
        grip_used: 0.1,
        tread_temperature: 50.0,
        wear: 0.0,
        condition: 1.0,
        surface: SurfaceKind::Asphalt,
        ribs: Ribs::NONE,
        bumps: 0.0,
    };
    Snapshot {
        tick: 0,
        epoch: 1,
        fault: None,
        body: Body { position: vec3(0.0, 0.0, 0.5), velocity: vec3(speed, 0.0, 0.0), orientation: IDENTITY, angular_velocity: vec3(0.0, 0.0, 0.0) },
        acceleration: vec3(0.0, 0.0, 9.81),
        wheels: [wheel; 4],
        engine_speed: 300.0,
        engine_torque: 50.0,
        is_stalled: false,
        gear: 3,
        next_gear: 3,
        control: ControlInput::NONE,
        aids: AidsReport::NONE,
        rack_force: 0.0,
        place: None,
        last_blow: None,
        wall_speed: 0.0,
    }
}

/// With all wheels locked.
fn locked(speed: f64) -> Snapshot {
    let mut car = rolling(speed);
    for wheel in &mut car.wheels {
        (wheel.spin, wheel.slip_ratio, wheel.grip_used) = (0.0, -1.0, 8.0);
    }
    car
}

fn on(mut car: Snapshot, surface: SurfaceKind) -> Snapshot {
    for wheel in &mut car.wheels {
        wheel.surface = surface;
    }
    car
}

/// Drives straight on like this for so many ticks, with a picture every `step` ticks.
fn drive(effects: &mut Effects, like: &Snapshot, from: u64, ticks: u64, step: u64) {
    for i in 0..=ticks / step {
        let mut now = *like;
        now.tick = from + i * step;
        now.body.position = like.body.position + like.body.velocity * (now.tick as f64 * DT);
        effects.go_on([Driven { number: usize::MAX, car: &car(), latest: &now, is_solid: true, water: 0.0 }]);
    }
}

fn after(like: &Snapshot, ticks: u64, step: u64) -> Effects {
    let mut effects = Effects::new();
    drive(&mut effects, like, 0, ticks, step);
    effects
}

fn kinds(effects: &Effects) -> Vec<Kind> {
    effects.puffs().map(|puff| puff.kind).collect()
}

#[test]
fn only_a_tyre_that_slides_smokes_and_marks_the_road() {
    let free = after(&rolling(40.0), 1000, 16);
    assert!(kinds(&free).is_empty() && free.marks().is_empty());
    // At the limit of a corner, where a good driver is all the time.
    let mut corner = rolling(40.0);
    for wheel in &mut corner.wheels {
        (wheel.slip_tangent, wheel.grip_used) = (0.1, 1.0);
    }
    let corner = after(&corner, 1000, 16);
    assert!(kinds(&corner).is_empty() && corner.marks().is_empty());
    let braking = after(&locked(40.0), 1000, 16);
    assert!(kinds(&braking).len() > 40 && kinds(&braking).iter().all(|kind| *kind == Kind::Smoke));
    // Four marks of 40 m, in pieces of 0.5 to 1.2 m.
    let length: f64 = braking.marks().iter().map(|mark| (mark.ends[1] - mark.ends[0]).length()).sum();
    assert!((150.0..=160.1).contains(&length), "{length}");
    for mark in braking.marks() {
        assert!(mark.ends[0].z.abs() < 1e-9 && mark.side.y > 0.05 && mark.side.y < 0.11 && mark.dark > 0.3);
    }
    // Neither does it on its roof or in the air.
    let mut flying = locked(40.0);
    for wheel in &mut flying.wheels {
        wheel.load = 0.0;
    }
    let flying = after(&flying, 1000, 16);
    assert!(kinds(&flying).is_empty() && flying.marks().is_empty());
}

#[test]
fn beside_the_road_there_is_dust_and_no_mark() {
    for (surface, kind) in [(SurfaceKind::Grass, Kind::Dust), (SurfaceKind::Gravel, Kind::Gravel)] {
        let effects = after(&on(rolling(30.0), surface), 1000, 16);
        assert!(!kinds(&effects).is_empty() && kinds(&effects).iter().all(|one| *one == kind));
        assert!(effects.marks().is_empty());
        assert!(kinds(&after(&on(rolling(2.0), surface), 1000, 16)).is_empty());
    }
}

/// Whoever has a slow computer sees as much as the others.
#[test]
fn it_goes_by_time_and_not_by_pictures() {
    let (fast, slow) = (after(&locked(30.0), 1200, 4), after(&locked(30.0), 1200, 40));
    let (a, b): (Vec<_>, Vec<_>) = (fast.puffs().collect(), slow.puffs().collect());
    assert!(a.len().abs_diff(b.len()) <= 4 && a.len() > 40, "{} {}", a.len(), b.len());
    // The same ones at the same places.
    for one in &a {
        let same = b.iter().any(|other| other.chance == one.chance && (other.middle - one.middle).length() < 0.05);
        assert!(same || one.thick < 0.35);
    }
}

#[test]
fn smoke_goes_and_marks_stay_but_neither_grows_without_end() {
    let mut effects = Effects::new();
    drive(&mut effects, &locked(30.0), 0, 60_000, 20);
    assert!(effects.puffs().count() <= 480 && effects.marks().len() == 4000);
    let still = rolling(0.0);
    drive(&mut effects, &still, 60_020, 5000, 20);
    assert!(effects.puffs().count() == 0 && effects.marks().len() == 4000);
}

/// A reset puts the car somewhere else. No mark may go there, and the smoke is of another time.
#[test]
fn nothing_goes_across_a_leap() {
    let mut effects = after(&locked(30.0), 500, 16);
    let count = effects.marks().len();
    let mut elsewhere = Snapshot { epoch: 2, ..locked(30.0) };
    elsewhere.body.position = vec3(300.0, 50.0, 0.5);
    drive(&mut effects, &elsewhere, 0, 0, 16);
    assert!(effects.puffs().count() == 0 && effects.marks().len() == count);
    drive(&mut effects, &elsewhere, 16, 500, 16);
    assert!(effects.marks().iter().all(|mark| (mark.ends[1] - mark.ends[0]).length() < 2.0));
    // The same within an epoch.
    elsewhere.body.position = vec3(-300.0, 50.0, 0.5);
    drive(&mut effects, &elsewhere, 516, 500, 16);
    assert!(effects.marks().iter().all(|mark| (mark.ends[1] - mark.ends[0]).length() < 2.0));
}

/// A server may say any tick, and the picture has to come all the same.
#[test]
fn a_leap_in_time_is_none_of_the_drive() {
    for tick in [10_000, 1 << 60, u64::MAX / 4, u64::MAX - 3] {
        let mut effects = after(&locked(30.0), 500, 16);
        assert!(effects.puffs().count() > 20);
        let mut later = Snapshot { tick, ..locked(30.0) };
        later.body.position.x = 15.0;
        let car = car();
        effects.go_on([Driven { number: usize::MAX, car: &car, latest: &later, is_solid: true, water: 0.0 }]);
        assert!(effects.puffs().count() == 0);
        later.tick += 1;
        effects.go_on([Driven { number: usize::MAX, car: &car, latest: &later, is_solid: true, water: 0.0 }]);
        assert!(effects.puffs().count() <= 1);
    }
}

/// Whoever looks at the same place of a lap again sees it as it was the first time.
#[test]
fn a_recording_that_goes_back_begins_with_a_clean_road() {
    let mut effects = Effects::of_recording();
    drive(&mut effects, &locked(30.0), 0, 1000, 16);
    let count = effects.marks().len();
    assert!(count > 100);
    for _ in 0..3 {
        drive(&mut effects, &locked(30.0), 0, 1000, 16);
        assert!(effects.marks().len() == count);
    }
}

/// The opponents may drive another car than the player.
#[test]
fn each_car_marks_the_road_at_its_own_wheels() {
    let (own, mut other) = (car(), car());
    (other.front.wheel_radius, other.rear.wheel_radius) = (0.25, 0.25);
    let mut effects = Effects::new();
    for i in 0..30 {
        let mut now = Snapshot { tick: i * 16, ..locked(30.0) };
        now.body.position.x = 30.0 * (now.tick as f64 * DT);
        let mut beside = now;
        beside.body.position = now.body.position + vec3(0.0, 5.0, -0.05);
        let cars = [(1, &own, &now), (2, &other, &beside)];
        effects.go_on(cars.map(|(number, car, latest)| Driven { number, car, latest, is_solid: true, water: 0.0 }));
    }
    assert!(effects.marks().iter().any(|mark| mark.ends[0].y > 3.0));
    assert!(effects.marks().iter().all(|mark| mark.ends[0].z.abs() < 1e-9));
}

/// The pictures without a drive show it as a drive would.
#[test]
fn a_made_up_past_ends_where_the_cars_stand() {
    let (own, mut other) = (rolling(0.0), rolling(0.0));
    other.body.position = vec3(0.0, 5.0, 0.5);
    let effects = Effects::as_if_braking(&car(), &own, [(3, &other)]);
    assert!(effects.puffs().count() > 150);
    let last = effects.marks().iter().map(|mark| mark.ends[1].x).fold(f64::MIN, f64::max);
    assert!((0.6..=1.2001).contains(&last), "{last}");
}

#[test]
fn numbers_that_make_no_sense_leave_nothing() {
    let mut broken = locked(30.0);
    broken.body.velocity.x = f64::NAN;
    broken.wheels[1].load = f64::INFINITY;
    broken.wheels[2].grip_used = f64::NAN;
    let effects = after(&broken, 500, 16);
    assert!(effects.puffs().all(|puff| puff.middle.is_finite() && puff.radius.is_finite() && puff.thick.is_finite()));
    assert!(effects.marks().iter().all(|mark| mark.ends[1].is_finite() && mark.dark.is_finite()));
}

fn in_water(like: &Snapshot, water: f64, ticks: u64, step: u64) -> Effects {
    let mut effects = Effects::new();
    for i in 0..=ticks / step {
        let mut now = Snapshot { tick: i * step, ..*like };
        now.body.position = like.body.position + like.body.velocity * (now.tick as f64 * DT);
        effects.go_on([Driven { number: usize::MAX, car: &car(), latest: &now, is_solid: true, water }]);
    }
    effects
}

/// How much spray there is, from the wheels at the back only.
fn spray(like: &Snapshot, water: f64) -> f64 {
    let effects = in_water(like, water, 2000, 16);
    assert!(kinds(&effects).iter().all(|kind| *kind == Kind::Spray) && effects.marks().is_empty());
    effects.puffs().map(|puff| puff.thick).sum()
}

#[test]
fn spray_rises_with_speed_and_water_and_nothing_else_does_on_a_wet_road() {
    assert!(spray(&rolling(0.0), 0.5) == 0.0 && spray(&rolling(4.0), 2.5) == 0.0);
    let steps = [spray(&rolling(15.0), 0.5), spray(&rolling(30.0), 0.5), spray(&rolling(50.0), 0.5)];
    assert!(steps[0] > 0.0 && steps[1] > 2.0 * steps[0] && steps[2] > 1.3 * steps[1], "{steps:?}");
    let depths = [0.1, 0.5, 2.5].map(|water| spray(&rolling(40.0), water));
    assert!(depths[1] > 2.0 * depths[0] && depths[2] > 1.1 * depths[1], "{depths:?}");
    // Neither smoke nor marks from locked wheels, and no dust from wet grass.
    spray(&locked(40.0), 0.1);
    assert!(spray(&on(rolling(40.0), SurfaceKind::Grass), 0.5) < 0.7 * spray(&rolling(40.0), 0.5));
    // In the air there is none.
    let mut flying = rolling(40.0);
    for wheel in &mut flying.wheels {
        wheel.load = 0.0;
    }
    assert!(spray(&flying, 0.5) == 0.0);
}

/// Whoever drives behind twelve cars for an hour has as much of it as after ten seconds.
#[test]
fn spray_is_the_same_at_any_rate_of_pictures_and_never_grows_without_end() {
    let (fast, slow) = (in_water(&rolling(50.0), 0.5, 4000, 4), in_water(&rolling(50.0), 0.5, 4000, 40));
    assert!(fast.puffs().count().abs_diff(slow.puffs().count()) <= 2 && fast.puffs().count() > 30);
    let field = |cars: usize, pictures: u64| {
        let (mut effects, car) = (Effects::new(), car());
        for i in 0..pictures {
            let mut now = Snapshot { tick: i * 16, ..rolling(50.0) };
            now.body.position.x = 50.0 * (now.tick as f64 * DT);
            effects.go_on((0..cars).map(|number| Driven { number, car: &car, latest: &now, is_solid: true, water: 2.5 }));
            assert!(effects.puffs().count() <= 960);
        }
        effects.puffs().count()
    };
    // Nobody's is taken away for that in a field of twenty.
    let (one, twenty) = (field(1, 500), field(20, 500));
    assert!(twenty < 960 && twenty.abs_diff(20 * one) <= 40, "{one} {twenty}");
    assert!(field(40, 3000) == 960);
}
