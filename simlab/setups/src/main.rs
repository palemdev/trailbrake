//! Writes car files with setups, for tools/check_setups to drive.
//!
//!     setups CAR_FILE FOLDER COUNT
//!
//! The folder gets the setups that come with the car, for each value one step up and down and as
//! far as it goes, the loosest, the softest and the stiffest, and COUNT random ones, each as NAME.car. Of the random
//! ones, a third is as loose as the limits let it be, and for each of them there is one named `outside` that is a little
//! looser. Each file has a line on standard output: its name, the two shares that the limits hold, and the eight values.

use car_file::{parse_garage, with_setup, Garage, Setup, Value};
use std::process::ExitCode;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let count = if words.len() == 4 { words[3].parse::<u32>().ok() } else { None };
    let Some(count) = count else {
        eprintln!("usage: setups CAR_FILE FOLDER COUNT");
        return ExitCode::from(2);
    };
    match write(&words[1], &words[2], count) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

struct Output<'a> {
    folder: &'a str,
    text: &'a str,
    garage: &'a Garage,
}

impl Output<'_> {
    fn write(&self, name: &str, setup: &Setup) -> Result<(), String> {
        let path = format!("{}/{name}.car", self.folder);
        std::fs::write(&path, with_setup(self.text, setup)).map_err(|error| format!("{path}: {error}"))?;
        let balance = self.garage.balance(setup);
        let mut line = format!("{name} {:.5} {:.5}", balance.on_throttle, balance.on_brakes);
        for value in Value::ALL {
            line.push_str(&format!(" {}", self.garage.value(setup, value)));
        }
        println!("{line}");
        Ok(())
    }
}

fn write(path: &str, folder: &str, count: u32) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let garage = parse_garage(&text).map_err(|error| format!("{path}: {error}"))?;
    let output = Output { folder, text: &text, garage: &garage };
    let standard = Setup::new("Standard");
    for preset in garage.presets() {
        output.write(&preset.name.to_lowercase(), &preset)?;
    }
    for value in Value::ALL {
        for (is_up, side) in [(true, "more"), (false, "less")] {
            if let Ok(setup) = garage.stepped(&standard, value, is_up) {
                output.write(&format!("{side}-{value:?}"), &setup)?;
            }
        }
    }
    for value in Value::ALL {
        let Some(range) = garage.range(value) else { continue };
        for (end, side) in [(range.most, "most"), (range.least, "least")] {
            output.write(&format!("{side}-{value:?}"), &garage.moved(&standard, value, end).0)?;
        }
    }
    output.write("softest", &garage.fit(&at_the_ends(&garage, |range| range.least)))?;
    output.write("stiffest", &garage.fit(&at_the_ends(&garage, |range| range.most)))?;

    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let (mut on_brakes, mut on_throttle) = (standard.clone(), standard.clone());
    for _ in 0..200 {
        let loose = loosened(&garage, &garage.fit(&random.setup(&garage)), &mut random);
        let now = garage.balance(&loose);
        if now.on_brakes < garage.balance(&on_brakes).on_brakes {
            on_brakes = loose.clone();
        }
        if now.on_throttle < garage.balance(&on_throttle).on_throttle {
            on_throttle = loose;
        }
    }
    output.write("loosest-on-brakes", &on_brakes)?;
    output.write("loosest-on-throttle", &on_throttle)?;

    for at in 0..count {
        let setup = garage.fit(&random.setup(&garage));
        if at % 3 == 0 {
            let loose = loosened(&garage, &setup, &mut random);
            output.write(&format!("near-{at}"), &loose)?;
            output.write(&format!("outside-{at}"), &beyond(&garage, &loose, &mut random))?;
        } else {
            output.write(&format!("random-{at}"), &setup)?;
        }
    }
    Ok(())
}

/// The springs and bars all at one end.
fn at_the_ends(garage: &Garage, end: impl Fn(car_file::Range) -> f64) -> Setup {
    let mut setup = Setup::new("End");
    for value in [Value::FrontBar, Value::RearBar, Value::FrontSpring, Value::RearSpring] {
        setup.values[value as usize] = garage.range(value).map(|range| end(range));
    }
    setup
}

/// Steps that make the car looser, at random, until none is allowed any more.
fn loosened(garage: &Garage, setup: &Setup, random: &mut Random) -> Setup {
    let mut now = setup.clone();
    let mut refused = 0;
    while refused < 60 {
        let value = Value::ALL[random.below(Value::ALL.len())];
        match garage.stepped(&now, value, random.below(2) == 0) {
            Ok(next) if is_looser(garage, &next, &now) => {
                now = next;
                refused = 0;
            }
            _ => refused += 1,
        }
    }
    now
}

/// One to three steps further than that.
fn beyond(garage: &Garage, setup: &Setup, random: &mut Random) -> Setup {
    let mut now = setup.clone();
    let mut steps = 1 + random.below(3);
    for _ in 0..200 {
        let value = Value::ALL[random.below(Value::ALL.len())];
        let Some(range) = garage.range(value) else { continue };
        let mut next = now.clone();
        let step = if random.below(2) == 0 { range.step } else { -range.step };
        let number = ((garage.value(&now, value) + step) * 1e6).round() / 1e6;
        next.values[value as usize] = Some(number);
        if number > range.least - 1e-6 && number < range.most + 1e-6 && is_looser(garage, &next, &now) {
            now = next;
            steps -= 1;
            if steps == 0 {
                break;
            }
        }
    }
    now
}

fn is_looser(garage: &Garage, one: &Setup, other: &Setup) -> bool {
    let (one, other) = (garage.balance(one), garage.balance(other));
    one.on_brakes < other.on_brakes - 1e-6 || one.on_brakes < other.on_brakes + 1e-6 && one.on_throttle < other.on_throttle - 1e-6
}

/// Marsaglia's xorshift, so that each run has the same cars.
struct Random(u64);

impl Random {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound as u64) as usize
    }

    /// Any step of each range, whether the car may drive with it or not.
    fn setup(&mut self, garage: &Garage) -> Setup {
        let mut setup = Setup::new("Random");
        for value in Value::ALL {
            if let Some(range) = garage.range(value) {
                let steps = ((range.most - range.least) / range.step).round() as usize;
                setup.values[value as usize] = Some(range.least + self.below(steps + 1) as f64 * range.step);
            }
        }
        setup
    }
}
