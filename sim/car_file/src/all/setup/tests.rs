use super::*;
use crate::all::{parse_car, parse_garage};

const ROADSTER: &str = include_str!("tests/roadster.car");

fn roadster() -> Garage {
    match parse_garage(ROADSTER) {
        Ok(garage) => garage,
        Err(error) => panic!("line {}: {}", error.line, error.message),
    }
}

fn setup(values: &[(Value, f64)]) -> Setup {
    let mut setup = Setup::new("Test");
    for (value, number) in values {
        setup.values[*value as usize] = Some(*number);
    }
    setup
}

/// Marsaglia's xorshift, so that a failure repeats.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// From 0 to 1.
    fn share(&mut self) -> f64 {
        (self.next() % 1_000_001) as f64 / 1e6
    }
}

/// Values from around their ranges, and some that make no sense.
fn random_setup(garage: &Garage, random: &mut Random) -> Setup {
    let odd = [0.0, -1.0, 1e300, -1e300, f64::NAN, f64::INFINITY, 1e-300];
    let mut setup = Setup::new("Random");
    for value in Value::ALL {
        let Some(range) = garage.range(value) else { continue };
        let width = range.most - range.least + range.step;
        setup.values[value as usize] = match random.next() % 20 {
            0..=4 => None,
            5 => Some(odd[(random.next() % 7) as usize]),
            _ => Some(range.least - 0.2 * width + 1.4 * width * random.share()),
        };
    }
    setup
}

/// Whether the car may drive with it, told without `Garage::stop`.
fn is_allowed(garage: &Garage, setup: &Setup) -> bool {
    let car = garage.car_with(setup);
    let (own, now) = (garage.balance(&Setup::new("")), garage.balance(setup));
    let least = garage.limits.unwrap().least;
    car.chassis.is_valid()
        && car.powertrain.is_valid()
        && now.on_throttle > least.on_throttle.min(own.on_throttle) - 1e-9
        && now.on_brakes > least.on_brakes.min(own.on_brakes) - 1e-9
}

/// Whether each value is the car's own, or lies in its range at a whole number of steps from it.
fn is_on_steps(garage: &Garage, setup: &Setup) -> bool {
    Value::ALL.iter().all(|value| {
        let (own, now) = (value.of(garage.car()), garage.value(setup, *value));
        let Some(range) = garage.range(*value) else { return now == own };
        let steps = (now - own) / range.step;
        let is_inside = now > range.least - 1e-6 && now < range.most + 1e-6;
        now == own || is_inside && (steps - steps.round()).abs() < 1e-3
    })
}

#[test]
fn the_roadsters_setups_need_no_change() {
    let garage = roadster();
    let presets = garage.presets();
    assert!(presets.len() == 3 && presets[0].name == "Standard" && presets[0].values == [None; VALUES]);
    assert!(presets[1].name == "Steady" && presets[2].name == "Lively");
    for (at, written) in garage.presets.iter().enumerate() {
        assert!(presets[at + 1] == *written, "{}", written.name);
        assert!(is_allowed(&garage, written));
    }
    // They are what their names say.
    let loose: Vec<Balance> = presets.iter().map(|preset| garage.balance(preset)).collect();
    assert!(loose[1].on_throttle > loose[0].on_throttle + 0.03 && loose[0].on_throttle > loose[2].on_throttle + 0.02);
    assert!(Value::ALL.iter().all(|value| garage.range(*value).is_some()));
}

#[test]
fn fits_any_setup() {
    let garage = roadster();
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut kept = 0;
    for _ in 0..20_000 {
        let wild = random_setup(&garage, &mut random);
        let fitted = garage.fit(&wild);
        assert!(is_allowed(&garage, &fitted) && is_on_steps(&garage, &fitted), "{fitted:?}");
        assert!(garage.fit(&fitted) == fitted, "{fitted:?}");
        // What only had to go to a step stays there.
        let mut near = wild.clone();
        for value in Value::ALL {
            let at = value as usize;
            near.values[at] = near.values[at].map(|number| garage.number(value, garage.nearest(value, number)));
        }
        if is_allowed(&garage, &near) {
            kept += 1;
            assert!(Value::ALL.iter().all(|value| garage.value(&near, *value) == garage.value(&fitted, *value)));
        }
    }
    assert!(kept > 3_000 && kept < 19_000, "{kept} kept");
}

#[test]
fn fits_under_any_rules() {
    let mut random = Random(0x2545_F491_4F6C_DD1D);
    for _ in 0..5_000 {
        let mut garage = roadster();
        for value in Value::ALL {
            // Ranges beside the car's own value, of a single step, and wider than makes sense.
            let own = value.of(&garage.car);
            let least = own * 2.0 * random.share();
            let most = least + own * random.share();
            let step = (most - least) / (1 + random.next() % 100) as f64;
            garage.ranges[value as usize] = if step >= 1e-4 { Some(Range { least, most, step }) } else { None };
        }
        let least = Balance { on_throttle: random.share(), on_brakes: random.share() };
        garage.limits = Some(Limits { least, bias_weight: random.share(), coast_weight: random.share() });
        let wild = random_setup(&garage, &mut random);
        let fitted = garage.fit(&wild);
        assert!(is_allowed(&garage, &fitted) && garage.fit(&fitted) == fitted, "{fitted:?}");
        for value in Value::ALL {
            let (moved, _) = garage.moved(&fitted, value, value.of(&garage.car) * 3.0 * random.share());
            assert!(is_allowed(&garage, &moved) && garage.fit(&moved) == moved, "{moved:?}");
        }
    }
}

#[test]
fn a_slider_stops_before_the_tail_comes_round() {
    let garage = roadster();
    let standard = Setup::new("Standard");
    let (stiff, stop) = garage.moved(&standard, Value::FrontBar, 20000.0);
    assert!(stiff.values[0] == Some(20000.0) && stop.is_none());
    let (_, stop) = garage.moved(&standard, Value::FrontBar, 30000.0);
    assert!(stop == Some(Stop::Range));

    let (loose, _) = garage.moved(&standard, Value::FrontBar, 8000.0);
    let (looser, stop) = garage.moved(&loose, Value::RearBar, 6000.0);
    assert!(matches!(stop, Some(Stop::Brakes | Stop::Throttle)));
    assert!(garage.value(&looser, Value::RearBar) < 6000.0);
    assert!(garage.stepped(&looser, Value::RearBar, true) == Err(stop.unwrap()));
    // The brakes' help lets it go on.
    let (helped, _) = garage.moved(&standard, Value::BrakeBias, 0.73);
    assert!(garage.balance(&helped).on_brakes > garage.balance(&standard).on_brakes);
    assert!(garage.balance(&helped).on_throttle == garage.balance(&standard).on_throttle);
}

#[test]
fn steps_reach_every_place() {
    let garage = roadster();
    for value in Value::ALL {
        let range = garage.range(value).unwrap();
        let mut now = garage.fit(&setup(&[(value, range.most)]));
        let mut places = 1;
        while let Ok(next) = garage.stepped(&now, value, false) {
            assert!(garage.value(&next, value) < garage.value(&now, value));
            now = next;
            places += 1;
        }
        assert!(places <= 1 + ((range.most - range.least) / range.step).round() as i32 && places > 4, "{places}");
    }
    // A value that the file has outside its range goes to it, and back.
    let text = ROADSTER.replace("front_axle.anti_roll = 8000, 20000, 1000", "front_axle.anti_roll = 13500, 20000, 1000");
    let garage = parse_garage(&text).unwrap();
    let up = garage.stepped(&Setup::new("Up"), Value::FrontBar, true).unwrap();
    assert!(up.values[0] == Some(14000.0), "{up:?}");
    assert!(garage.fit(&setup(&[(Value::FrontBar, 12600.0)])).values[0].is_none());
    assert!(garage.moved(&up, Value::FrontBar, 12000.0).0.values[0].is_none());
}

#[test]
fn a_setup_changes_only_its_lines() {
    let garage = roadster();
    let mut random = Random(0xD1B5_4A32_D192_ED03);
    for _ in 0..300 {
        let fitted = garage.fit(&random_setup(&garage, &mut random));
        let text = with_setup(ROADSTER, &fitted);
        let changed = ROADSTER.lines().zip(text.lines()).filter(|(old, new)| old != new).count();
        assert!(text.lines().count() == ROADSTER.lines().count());
        assert!(changed == fitted.values.iter().flatten().count(), "{fitted:?}");
        // The car that is driven is the one that was checked, to the last bit.
        let car = parse_car(&text).unwrap();
        let expected = garage.car_with(&fitted);
        assert!(Value::ALL.iter().all(|value| value.of(&car).to_bits() == value.of(&expected).to_bits()), "{fitted:?}");
    }
    assert!(with_setup(ROADSTER, &Setup::new("Standard")) == ROADSTER);
}

#[test]
fn a_file_gives_back_its_setup() {
    let garage = roadster();
    let mut random = Random(0x1234_5678_9ABC_DEF1);
    for _ in 0..1_000 {
        let mut fitted = garage.fit(&random_setup(&garage, &mut random));
        fitted.name = String::from("Wet & slow (2)");
        let read = parse_setup(&write_setup(&fitted, &[]));
        assert!(read.errors.is_empty() && read.unknown.is_empty() && read.setup == fitted, "{fitted:?}");
    }
}

#[test]
fn a_damaged_file_gives_what_it_can() {
    let read = parse_setup("[setup]\nname = A # b\n[values]\nfront_axle.anti_roll = 9000\nrear_axle.anti_roll = x\nfront_axle.spring = 1e999\n");
    assert!(read.setup.name == "A" && read.setup.values[0] == Some(9000.0) && read.setup.values[1].is_none());
    assert!(read.errors.len() == 2 && read.errors[0].line == 5 && read.unknown.is_empty());
    // What a newer version has written goes back into the file.
    let read = parse_setup("[values]\nwing = 3\nfront_axle.anti_roll = 9000\n[later]\nx = 1\n");
    assert!(read.errors.is_empty() && read.unknown.len() == 2);
    let again = write_setup(&setup(&[(Value::FrontBar, 8000.0)]), &read.unknown);
    assert!(again.contains("wing = 3") && again.contains("[later]\nx = 1") && again.contains("anti_roll = 8000"), "{again}");

    let text = write_setup(&setup(&[(Value::FrontBar, 9000.0), (Value::BrakeBias, 0.71)]), &[]);
    let mut random = Random(0x0F0F_1234_9999_1111);
    let odd = ['=', '[', ']', '#', '\n', '\r', '\0', '-', 'e', '9', '.', 'é', '😀'];
    for _ in 0..5_000 {
        let mut damaged = String::new();
        for sign in text.chars() {
            match random.next() % 40 {
                0 => {}
                1 => damaged.push(odd[(random.next() % 13) as usize]),
                _ => damaged.push(sign),
            }
        }
        let read = parse_setup(&damaged);
        assert!(!read.setup.name.is_empty() && read.setup.name.len() <= LONGEST_NAME);
        assert!(read.setup.values.iter().flatten().all(|number| number.is_finite()));
    }
}

#[test]
fn names_are_ones_that_a_page_can_show() {
    assert!(Setup::new("  Rain  ").name == "Rain" && Setup::new("").name == "Unnamed" && Setup::new(" ").name == "Unnamed");
    assert!(Setup::new("Süd #1\n").name == "S?d ?1");
    let long = Setup::new("a name that is much longer than the page has room for").name;
    assert!(long.len() <= LONGEST_NAME && parse_setup(&write_setup(&Setup::new(&long), &[])).setup.name == long, "{long}");
}

#[test]
fn refuses_rules_that_make_no_sense() {
    let ranges = "front_axle.anti_roll = 8000, 20000, 1000";
    let limits = ROADSTER.lines().find(|line| line.starts_with("limits = ")).unwrap();
    for (line, wrong) in [
        (ranges, "front_axle.anti_roll = 8000, 20000"),
        (ranges, "front_axle.anti_roll = 20000, 8000, 1000"),
        (ranges, "front_axle.anti_roll = 8000, 20000, 0"),
        (ranges, "front_axle.anti_roll = 8000, 20000, 1"),
        (ranges, "front_axle.anti_roll = 8000, nan, 1000"),
        (ranges, "front_axle.camber = 1, 2, 1"),
        (limits, ""),
        (limits, "limits = 0.4, 0.4, 0.4"),
        (limits, "limits = 0.4, 0.4, 0.4, -1"),
        ("[steady]", "[calm]"),
    ] {
        assert!(ROADSTER.contains(line));
        assert!(parse_garage(&ROADSTER.replace(line, wrong)).is_err(), "{wrong}");
    }
}

#[test]
fn a_car_without_rules_has_no_setups() {
    let garage = parse_garage(ROADSTER.split("[setup]").next().unwrap()).unwrap();
    assert!(Value::ALL.iter().all(|value| garage.range(*value).is_none()));
    assert!(garage.presets().len() == 1);
    let wanted = setup(&[(Value::FrontBar, 9000.0)]);
    assert!(garage.fit(&wanted).values == [None; VALUES]);
    assert!(garage.moved(&wanted, Value::FrontBar, 9000.0).1 == Some(Stop::Range));
    assert!(garage.stepped(&wanted, Value::FrontBar, true) == Err(Stop::Range));
}
