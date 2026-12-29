//! The model of heat and wear, against sums that can be done by hand.

use math::Lut;

use super::*;

fn table(points: &[(f64, f64)]) -> Lut {
    Lut::new(points.to_vec()).unwrap()
}

fn rubber() -> Rubber {
    Rubber {
        reference: Tread { surface: 45.0, core: 55.0, wear: 0.0 },
        start_surface: 45.0,
        start_core: 55.0,
        surface_capacity: 900.0,
        core_capacity: 11_000.0,
        conduction: 70.0,
        heat_share: 0.5,
        air_area: 0.36,
        road_conduction: 640.0,
        grip: table(&[(20.0, 0.9), (35.0, 1.0), (70.0, 1.0), (90.0, 0.94), (180.0, 0.65)]),
        wear_energy: 110e6,
        wear_heat: 70.0,
        wear_span: 20.0,
        worn_grip: table(&[(0.0, 1.0), (0.5, 0.98), (1.0, 0.92)]),
    }
}

const IDLE: Work = Work { sliding: 0.0, rolling: 0.0, load: 2500.0, speed: 0.0, width: 0.2, air: 20.0, road: 30.0, water: 0.0, dt: 0.001 };

fn even(temperature: f64) -> Tread {
    Tread { surface: temperature, core: temperature, wear: 0.0 }
}

fn worked(rubber: &Rubber, start: Tread, work: &Work, steps: usize) -> Tread {
    let mut tread = start;
    for _ in 0..steps {
        rubber.step(&mut tread, work);
    }
    tread
}

#[test]
fn numbers_are_checked() {
    assert!(rubber().is_valid());
    let bad = [
        Rubber { start_surface: f64::NAN, ..rubber() },
        Rubber { start_core: -1.0, ..rubber() },
        Rubber { surface_capacity: 0.0, ..rubber() },
        // The step would swing.
        Rubber { surface_capacity: 100.0, road_conduction: 1e4, ..rubber() },
        Rubber { core_capacity: f64::INFINITY, ..rubber() },
        Rubber { conduction: -1.0, ..rubber() },
        Rubber { heat_share: 1.1, ..rubber() },
        Rubber { air_area: -0.1, ..rubber() },
        Rubber { road_conduction: f64::NAN, ..rubber() },
        Rubber { wear_energy: 0.0, ..rubber() },
        Rubber { wear_heat: -5.0, ..rubber() },
        Rubber { wear_span: 0.0, ..rubber() },
        // The reference has to have full grip.
        Rubber { grip: table(&[(20.0, 0.9), (60.0, 1.0)]), ..rubber() },
        Rubber { grip: table(&[(20.0, 0.1), (35.0, 1.0)]), ..rubber() },
        Rubber { worn_grip: table(&[(0.0, 0.99), (1.0, 0.9)]), ..rubber() },
        Rubber { worn_grip: table(&[(0.0, 1.0), (1.0, 2.0)]), ..rubber() },
        Rubber { grip: Lut::new((0..9).map(|i| (i as f64, 1.0)).collect()).unwrap(), ..rubber() },
    ];
    for i in 0..bad.len() {
        assert!(!bad[i].is_valid(), "{i}");
    }
}

/// The reference is the car's own, and a cold start doesn't move it.
#[test]
fn a_slick_has_its_grip_where_its_car_says() {
    let grip = table(&[(20.0, 0.75), (75.0, 1.0), (95.0, 1.0), (140.0, 0.85)]);
    let reference = Tread { surface: 85.0, core: 80.0, wear: 0.0 };
    let slick = Rubber { reference, start_surface: 85.0, start_core: 80.0, grip, ..rubber() };
    assert!(slick.is_valid() && slick.grip_of(&slick.reference) == 1.0);
    let cold = Rubber { start_surface: 20.0, start_core: 20.0, ..slick.clone() };
    assert!(cold.is_valid() && near(cold.grip_of(&cold.start()), 0.75, 1e-12) && cold.grip_of(&cold.reference) == 1.0);
    let (from, to) = slick.range_of(0.97);
    assert!(near(from, 75.0 - 55.0 * 0.03 / 0.25, 1e-9) && near(to, 104.0, 1e-9), "{from} {to}");
    assert!(!Rubber { reference: Tread { wear: 0.1, ..reference }, ..slick.clone() }.is_valid());
    assert!(!Rubber { reference: Tread { surface: 45.0, core: 55.0, wear: 0.0 }, ..slick }.is_valid());
}

#[test]
fn grip_goes_with_the_tread_and_with_wear() {
    let rubber = rubber();
    assert!(rubber.grip_of(&rubber.reference) == 1.0 && rubber.grip_of(&rubber.start()) == 1.0);
    // 0.7 of the surface and 0.3 of the core.
    let uneven = Tread { surface: 100.0, core: 200.0 / 3.0, wear: 0.0 };
    assert!(near(uneven.temperature(), 90.0, 1e-9) && near(rubber.grip_of(&uneven), 0.94, 1e-9));
    assert!(near(rubber.grip_of(&Rubber::COLD), 0.9, 1e-12));
    let worn = Tread { wear: 0.75, ..uneven };
    assert!(near(rubber.grip_of(&worn), 0.94 * 0.95, 1e-9));
}

#[test]
fn the_range_of_a_share_ends_where_the_grip_does() {
    let (from, to) = rubber().range_of(0.97);
    assert!(near(from, 30.5, 1e-9) && near(to, 80.0, 1e-9));
    // The ends of the table go on for ever, up to what a tyre can have.
    assert!(rubber().range_of(0.6) == (0.0, 400.0));
    // Only the nearest falls count.
    let wavy = table(&[(0.0, 1.0), (10.0, 0.8), (20.0, 1.0), (30.0, 0.8), (40.0, 1.0), (60.0, 1.0), (80.0, 0.8), (90.0, 1.0)]);
    let (from, to) = Rubber { grip: wavy, ..rubber() }.range_of(0.9);
    assert!(near(from, 35.0, 1e-9) && near(to, 70.0, 1e-9));
}

/// With nothing around it that is cooler, all that goes in stays in.
#[test]
fn no_heat_is_lost_between_surface_and_core() {
    let closed = Rubber { air_area: 0.0, road_conduction: 0.0, ..rubber() };
    let work = Work { sliding: 8000.0, rolling: 500.0, speed: 30.0, ..IDLE };
    let start = Tread { surface: 40.0, core: 60.0, wear: 0.0 };
    let end = worked(&closed, start, &work, 10_000);
    let gained = 900.0 * (end.surface - 40.0) + 11_000.0 * (end.core - 60.0);
    assert!(near(gained, 10.0 * (0.5 * 8000.0 + 500.0), 1e-4), "{gained}");
    // Without any work, they meet at the mean by capacity.
    let settled = worked(&closed, start, &IDLE, 200_000);
    let mean = (900.0 * 40.0 + 11_000.0 * 60.0) / 11_900.0;
    assert!(near(settled.surface, mean, 0.01) && near(settled.core, mean, 0.01) && settled.wear == 0.0);
}

#[test]
fn air_and_road_cool() {
    let speed = 40.0;
    let start = even(80.0);
    // Per kelvin over the surroundings, as the sources give it.
    let wind = 0.36 * (16.0 + 2.7 * speed);
    let road = 640.0 * 0.2 * (0.1 * speed / std::f64::consts::PI).sqrt();
    let after = worked(&rubber(), start, &Work { speed, ..IDLE }, 1);
    assert!(near((80.0 - after.surface) * 900.0 / 0.001, wind * 60.0 + road * 50.0, 1e-4));
    assert!(near((80.0 - after.core) * 11_000.0 / 0.001, 0.4 * wind * 60.0, 1e-3));
    // In the air there is no road, and at rest little wind.
    let flying = worked(&rubber(), start, &Work { speed, load: 0.0, ..IDLE }, 1);
    assert!(near((80.0 - flying.surface) * 900.0 / 0.001, wind * 60.0, 1e-4));
    let parked = worked(&rubber(), start, &IDLE, 1);
    assert!(near((80.0 - parked.surface) * 900.0 / 0.001, 0.36 * 16.0 * 60.0, 1e-4));
    // Four times the load doubles what the road takes.
    let laden = worked(&rubber(), start, &Work { speed, load: 10_000.0, ..IDLE }, 1);
    assert!(near((80.0 - laden.surface) * 900.0 / 0.001, wind * 60.0 + 2.0 * road * 50.0, 1e-4));
}

#[test]
fn a_cold_tyre_goes_to_the_warmth_of_the_air_when_it_stands() {
    let end = worked(&rubber(), Rubber::COLD, &IDLE, 10_000);
    assert!(end == Rubber::COLD);
    // On the road it warms a little, since that lies in the sun.
    let rolling = worked(&rubber(), Rubber::COLD, &Work { speed: 20.0, ..IDLE }, 10_000);
    assert!(rolling.surface > 22.0 && rolling.surface < 30.0 && rolling.core < rolling.surface);
}

#[test]
fn wear_counts_the_sliding_and_goes_faster_in_the_heat() {
    // One kilojoule each time, at 70 degrees and at 90. Nothing changes the temperature.
    let steady = Rubber { heat_share: 0.0, conduction: 0.0, air_area: 0.0, road_conduction: 0.0, ..rubber() };
    let work = Work { sliding: 1e6, ..IDLE };
    assert!(near(worked(&steady, even(70.0), &work, 1).wear, 1e3 / 110e6, 1e-18));
    assert!(near(worked(&steady, even(90.0), &work, 1).wear, 2e3 / 110e6, 1e-18));
    assert!(near(worked(&steady, even(20.0), &work, 1).wear, 1e3 / 110e6, 1e-18));
    // It never comes back, and ends at 1.
    let end = worked(&steady, Tread { wear: 0.9999, ..even(50.0) }, &work, 100);
    assert!(end.wear == 1.0 && worked(&steady, end, &IDLE, 100).wear == 1.0);
}

/// Whatever it goes through, a tyre stays one that `is_valid` accepts, and never swings around its surroundings.
#[test]
fn nothing_makes_the_step_swing() {
    let worst = Work { sliding: 0.0, rolling: 0.0, load: 1e6, speed: 300.0, width: 1.0, air: 20.0, road: 20.0, water: 1e6, dt: 0.002 };
    let mut tread = even(400.0);
    for _ in 0..5000 {
        let before = tread;
        rubber().step(&mut tread, &worst);
        assert!(tread.is_valid() && tread.surface <= before.surface && tread.core <= before.core);
        assert!(tread.surface >= 20.0 && tread.core >= 20.0);
    }
    let burning = worked(&rubber(), even(400.0), &Work { sliding: 1e9, rolling: 1e9, ..IDLE }, 100);
    assert!(burning == Tread { surface: 400.0, core: 400.0, wear: 1.0 });
}

#[test]
fn a_number_that_is_not_finite_stays() {
    let sliding = worked(&rubber(), rubber().start(), &Work { sliding: f64::NAN, ..IDLE }, 1);
    assert!(sliding.surface.is_nan() && sliding.wear.is_nan() && !sliding.is_valid());
    let rolling = worked(&rubber(), rubber().start(), &Work { rolling: f64::NAN, ..IDLE }, 1);
    assert!(rolling.core.is_nan() && !rolling.is_valid());
    for power in [f64::INFINITY, f64::NEG_INFINITY] {
        let endless = worked(&rubber(), rubber().start(), &Work { sliding: power, rolling: power, ..IDLE }, 1);
        assert!(!endless.surface.is_finite() && !endless.core.is_finite() && !endless.wear.is_finite());
    }
}

/// The power that the tyre gives out as heat, against force times the speed of the tread over the ground.
#[test]
fn sliding_is_force_times_speed() {
    // A locked wheel at 20 m/s, and one that slips by 5% while the car drives on.
    let locked = settled(&tyre(), &TyreInput { spin: 0.0, ..rolling(20.0, 0.0, 0.0) });
    assert!(near(locked.sliding, -locked.forward * 20.0, 1e-6 * locked.sliding) && locked.sliding > 40_000.0);
    let driven = settled(&tyre(), &rolling(20.0, 0.05, 0.0));
    assert!(near(driven.sliding, driven.forward * 0.05 * 20.0, 1e-6 * driven.sliding) && driven.sliding > 1000.0);
    let turning = settled(&tyre(), &rolling(20.0, 0.0, 0.05));
    assert!(near(turning.sliding, turning.left * 0.05 * 20.0, 1e-6 * turning.sliding) && turning.sliding > 1000.0);
    // Free rolling makes none, and neither does a tyre in the air.
    assert!(settled(&tyre(), &rolling(20.0, 0.0, 0.0)).sliding == 0.0);
    assert!(settled(&tyre(), &TyreInput { load: 0.0, ..rolling(20.0, 0.5, 0.5) }).sliding == 0.0);
    // Loose ground slides itself, so the tread takes only a part, and what digs in counts for nothing.
    let loose = MagicFormula { rolling_resistance: 0.3, ..tyre() };
    let input = TyreInput { spin: 0.0, ..rolling(20.0, 0.0, 0.0) };
    let dug = settled(&loose, &input);
    let (wedge, _) = ground::wedge(0.3, input.load, &Motion::of(&input));
    assert!(wedge < -0.2 * input.load);
    let expected = ground::firmness(0.3) * (wedge - dug.forward) * 20.0;
    assert!(near(dug.sliding, expected, 1e-6 * expected) && expected > 1000.0);
}

/// A wet road takes more heat from the tread the deeper the water is, but never three times as much.
#[test]
fn water_cools_the_tread() {
    let only_road = Rubber { conduction: 0.0, air_area: 0.0, ..rubber() };
    let lost = |water: f64| {
        let work = Work { speed: 30.0, road: 15.0, water, ..IDLE };
        75.0 - worked(&only_road, even(75.0), &work, 1).surface
    };
    let dry = lost(0.0);
    assert!(dry > 0.0 && near(lost(1.0), 2.0 * dry, 1e-9) && lost(0.1) > dry && lost(1e9) < 3.0 * dry + 1e-9);
    // Without anything else, the tread and the core end at the temperature of the air.
    let idle = Work { air: 14.0, road: 14.0, water: 0.5, speed: 30.0, ..IDLE };
    let end = worked(&rubber(), even(60.0), &idle, 3_000_000);
    assert!(near(end.surface, 14.0, 0.5) && near(end.core, 14.0, 0.5));
}
