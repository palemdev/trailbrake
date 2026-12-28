//! How the tyres' condition gets into the step, and what the step does to it.

use super::*;

/// Keeps the share of grip that it is given, and slides with the same power whatever happens.
struct Told {
    condition: f64,
    sliding: f64,
}

impl TyreModel for Told {
    fn step(&self, state: &mut TyreState, _input: &TyreInput) -> TyreOutput {
        *state = TyreState { slip_ratio: self.condition, slip_tangent: 0.0 };
        TyreOutput { sliding: self.sliding, ..NO_FORCE }
    }
}

impl Grip for Told {
    fn on(&self, _surface: &Surface, condition: f64) -> Told {
        Told { condition, sliding: self.sliding }
    }
}

/// One step on tyres in this condition, that slide with this power in front and behind.
fn told(car: &Car, state: &mut State, front: f64, rear: f64) {
    let (front, rear) = (Told { condition: 0.0, sliding: front }, Told { condition: 0.0, sliding: rear });
    let parts = Parts {
        chassis: &car.chassis,
        body: &car.body,
        front_tyre: &front,
        rear_tyre: &rear,
        drive: &Wheels,
        aids: aiding(car),
        heat: heat_of(car),
    };
    step_parts(&parts, &FLAT, state, &REST, DT).unwrap();
}

#[test]
fn each_tyre_has_the_grip_of_its_own_tread() {
    let car = live_car();
    for wheel in 0..4 {
        for tread in [Rubber::COLD, Tread { surface: 110.0, core: 110.0, wear: 0.0 }, Tread { wear: 1.0, ..rubber().reference }] {
            let mut state = initial(&car);
            state.treads[wheel] = tread;
            let expected = state.treads.map(|tread| car.rubber.grip_of(&tread));
            assert!(expected[wheel] < 0.95);
            told(&car, &mut state, 0.0, 0.0);
            for other in 0..4 {
                assert!(state.tyres[other].slip_ratio == expected[other]);
                assert!(other == wheel || expected[other] == 1.0);
            }
        }
    }
}

#[test]
fn a_slide_warms_and_wears_the_tyre_that_slides() {
    let car = live_car();
    for (front, rear) in [(1e5, 0.0), (0.0, 1e5)] {
        let mut state = initial(&car);
        told(&car, &mut state, front, rear);
        for wheel in 0..4 {
            let slides = (front > 0.0) == (wheel < 2);
            // Half of 100 J on 900 J/K, less what goes to the core and the road.
            let warmth = state.treads[wheel].surface - 45.0;
            assert!(if slides { near(warmth, 100.0 * 0.5 / 900.0, 0.002) } else { warmth.abs() < 0.002 });
            assert!(near(state.treads[wheel].wear, if slides { 100.0 / 110e6 } else { 0.0 }, 1e-15));
        }
    }
}

/// With other tyres in front than behind, so that they can't be mixed up.
fn uneven_car() -> Car {
    let mut car = live_car();
    (car.chassis.front.tyre_width, car.chassis.rear.tyre_width) = (0.1, 0.3);
    (car.front_tyre.rolling_resistance, car.rear_tyre.rolling_resistance) = (0.01, 0.02);
    car
}

#[test]
fn heat_comes_from_how_the_wheel_moves() {
    let car = uneven_car();
    let heat = heat_of(&car);
    let ahead = TyreInput { load: 3000.0, forward: 20.0, left: 0.0, spin: 50.0, radius: 0.4, camber: 0.0, dt: 0.001 };
    let output = TyreOutput { sliding: 700.0, ..NO_FORCE };
    // The input, and then the rolling heat in front in W and the speed over the ground in m/s.
    for (input, rolling, speed) in [
        (ahead, 600.0, 20.0),
        // Backwards it warms alike.
        (TyreInput { forward: -20.0, spin: -50.0, ..ahead }, 600.0, 20.0),
        // Sideways the wind and the road cool too.
        (TyreInput { forward: 3.0, left: -4.0, spin: 0.0, ..ahead }, 0.0, 5.0),
        // A locked wheel doesn't bend, and one that spins at rest does.
        (TyreInput { spin: 0.0, ..ahead }, 0.0, 20.0),
        (TyreInput { forward: 0.0, ..ahead }, 600.0, 0.0),
    ] {
        for (axle, width) in [(0, 0.1), (1, 0.3)] {
            let work = heat.work(&input, &output, Weather::Dry, 0.0, axle);
            assert!(near(work.rolling, rolling * (axle + 1) as f64, 1e-9) && near(work.speed, speed, 1e-9));
            assert!(work.width == width && work.load == 3000.0 && work.sliding == 700.0 && work.dt == 0.001);
        }
    }
}

#[test]
fn each_axle_cools_by_its_own_width() {
    let car = uneven_car();
    let mut state = rolling_at(20.0);
    state.treads = [Tread { surface: 100.0, core: 100.0, wear: 0.0 }; 4];
    told(&car, &mut state, 0.0, 0.0);
    let lost = state.treads.map(|tread| 100.0 - tread.surface);
    assert!(lost[0] > 0.0 && lost[2] > 1.3 * lost[0] && near(lost[0], lost[1], 1e-9) && near(lost[2], lost[3], 1e-9));
}

#[test]
fn a_wheel_in_the_air_cools_by_the_wind_alone() {
    let car = live_car();
    let hot = Tread { surface: 100.0, core: 80.0, wear: 0.3 };
    let mut state = rolling_at(20.0);
    state.chassis.position.z += 10.0;
    state.treads = [hot; 4];
    told(&car, &mut state, 0.0, 0.0);
    for tread in &state.treads {
        // 16 + 2.7 * 20 = 70 W/m^2K on 0.36 m^2, and 70 W/K into the core.
        assert!(near(tread.surface, 100.0 - (25.2 * 80.0 + 70.0 * 20.0) * DT / 900.0, 1e-5));
        assert!(near(tread.core, 80.0 + (70.0 * 20.0 - 0.4 * 25.2 * 60.0) * DT / 11_000.0, 1e-6) && tread.wear == 0.3);
    }
}

/// Tyres that keep all their heat, on a car that stops with locked wheels: what it had in speed is in the treads, but for
/// what the brakes took until the wheels stood.
#[test]
fn a_locked_stop_turns_the_speed_into_heat() {
    let rubber = Rubber { heat_share: 1.0, air_area: 0.0, road_conduction: 0.0, ..rubber() };
    let car = Car { rubber, ..live_car() };
    let parts = Parts {
        chassis: &car.chassis,
        body: &car.body,
        front_tyre: &car.front_tyre,
        rear_tyre: &car.rear_tyre,
        drive: &Wheels,
        aids: aiding(&car),
        heat: heat_of(&car),
    };
    let mut state = rolling_at(30.0);
    let braked = ControlInput { brake: 1.0, ..REST };
    for _ in 0..200 {
        step_parts(&parts, &FLAT, &mut state, &braked, DT).unwrap();
    }
    assert!(state.powertrain.wheel_spin.map(|spin| spin.abs() < 0.1) == [true; 4]);
    let heat = |state: &State| {
        let mut sum = 0.0;
        for tread in &state.treads {
            sum += 900.0 * tread.surface + 11_000.0 * tread.core;
        }
        sum
    };
    let (before, speed) = (heat(&state), state.chassis.velocity.x);
    let start = state.treads;
    for _ in 0..6000 {
        step_parts(&parts, &FLAT, &mut state, &braked, DT).unwrap();
    }
    assert!(state.chassis.velocity.length() < 0.01);
    let (gained, lost) = (heat(&state) - before, 0.5 * 1000.0 * speed * speed);
    assert!(near(gained, lost, 0.02 * lost), "{gained} J of {lost} J");
    // The front tyres carry more in a stop. Left and right go through the same.
    let warmth = |wheel: usize| state.treads[wheel].surface - start[wheel].surface;
    assert!(warmth(0) > 1.2 * warmth(2) && near(warmth(0), warmth(1), 1e-6) && near(warmth(2), warmth(3), 1e-6));
}

#[test]
fn held_tyres_stay_as_they_are() {
    let worn = Tread { surface: 80.0, core: 30.0, wear: 0.7 };
    let treads = [worn, Rubber::COLD, rubber().reference, worn];
    let held = car().with_tyres_held_at(treads);
    assert!(held.is_valid() && held.new_tyres() == treads && car().new_tyres() == [rubber().reference; 4]);
    let (mut state, mut live) = (initial(&held), initial(&live_car()));
    assert!(state.treads == treads && live.treads == [rubber().start(); 4]);
    let input = ControlInput { throttle: 1.0, steering: 0.2, ..REST };
    drive(&held, &FLAT, &mut state, &input, 2000);
    drive(&live_car(), &FLAT, &mut live, &input, 2000);
    assert!(state.treads == treads);
    // The rear wheels spin.
    assert!(live.treads[2].surface > 46.0 && live.treads[2].wear > live.treads[0].wear && live.treads[0].wear > 0.0);
}

/// As long as nothing leaves the range of full grip, a car on live tyres drives just as one on held tyres.
#[test]
fn warm_new_tyres_change_nothing() {
    let endless = Rubber { wear_energy: 1e12, worn_grip: table(&[(0.0, 1.0), (1.0, 1.0)]), ..rubber() };
    let live = Car { rubber: endless, ..live_car() };
    let (mut one, mut other) = (rolling_at(20.0), rolling_at(20.0));
    let input = ControlInput { steering: 0.05, throttle: 0.4, ..REST };
    drive(&live, &FLAT, &mut one, &input, 2000);
    drive(&car(), &FLAT, &mut other, &input, 2000);
    assert!(one.treads != other.treads && State { treads: other.treads, ..one } == other);
}

#[test]
fn a_snapshot_tells_how_each_tyre_is() {
    let car = live_car();
    let mut state = rolling_at(20.0);
    let slip = TyreState { slip_ratio: 0.0, slip_tangent: 0.05 };
    state.tyres = [slip; 4];
    let used = Tread { surface: 100.0, core: 60.0, wear: 0.5 };
    state.treads[2] = used;
    let seen = Observer::new(&car).begin(&car, &FLAT, &state);
    let (warm, hot) = (&seen.wheels[3], &seen.wheels[2]);
    assert!(warm.tread_temperature == 48.0 && warm.wear == 0.0 && warm.condition == 1.0);
    assert!(near(hot.tread_temperature, 88.0, 1e-9) && hot.wear == 0.5);
    assert!(hot.condition == car.rubber.grip_of(&used) && hot.condition < 0.95);
    // The same slip takes more of what is left.
    assert!(hot.grip_used > 1.04 * warm.grip_used && warm.grip_used > 0.1);
    let info = info(&car);
    assert!(near(info.rear.warm_from, 30.5, 1e-9) && near(info.rear.warm_to, 70.0 + 40.0 * 0.03 / 0.13, 1e-9));
}
