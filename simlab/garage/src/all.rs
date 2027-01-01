//! Gets a car ready for a test: from its file, on tyres in the condition that the test wants.
//!
//! A car is named by its file, or by `FILE@TYRES`, or by `@TYRES` for the game's own car. Without a word for the tyres
//! they are held warm and new, where they have just the grip that the car file says. So a test sees the same car all the
//! time, and only one that asks for `live` tyres sees them change.

use sim::Car;
use tyre::{Rubber, Tread};

pub const CAR_FILE: &str = "content/cars/roadster.car";

/// What may stand behind the `@`, for a program's help.
pub const TYRES: &str = "live, cold-start, warm, cold, hot, worn, front-hot or rear-hot";

/// The shares of its grip that heat leaves a hot tyre, and one that is only too warm. In the roadster these are 110 and 90
/// degrees Celsius.
const HOT: f64 = 0.87;
const WARMER: f64 = 0.94;

fn even(temperature: f64) -> Tread {
    Tread { surface: temperature, core: temperature, wear: 0.0 }
}

/// The file that this name of a car means.
pub fn file_of(name: &str) -> &str {
    let (path, _) = parts(name);
    if path.is_empty() { CAR_FILE } else { path }
}

/// The car of this name, whose file has this text. The error names the file.
pub fn load(name: &str, text: &str) -> Result<Car, String> {
    let car = car_file::parse_car(text).map_err(|error| format!("{}: {error}", file_of(name)))?;
    let (_, tyres) = parts(name);
    fitted(&car, tyres).ok_or_else(|| format!("{tyres}: no such tyres. There are {TYRES}"))
}

/// What a check expects of this car: `road` of the roadster or another car on road tyres, and `racing` of one on slicks,
/// which has downforce and strong brakes too. Each place says why the two differ.
pub fn expected(car: &Car, road: f64, racing: f64) -> f64 {
    if is_racing(car) { racing } else { road }
}

/// A slick holds more than a road tyre. That is the grip in the dry, so a racing car stays one on its rain tyres.
pub fn is_racing(car: &Car) -> bool {
    car.front_tyre.grip_left > 1.3
}

fn parts(name: &str) -> (&str, &str) {
    name.rsplit_once('@').unwrap_or((name, "warm"))
}

/// `None` if there are no such tyres.
pub fn fitted(car: &Car, tyres: &str) -> Option<Car> {
    let warm = car.rubber.reference;
    let heated = |share: f64| even(car.rubber.range_of(share).1);
    let warmer = heated(WARMER);
    let treads = match tyres {
        "live" => return Some(Car { held: None, ..car.clone() }),
        // Live too, but they begin as cold as the air.
        "cold-start" => {
            let Tread { surface: start_surface, core: start_core, .. } = Rubber::COLD;
            return Some(Car { held: None, rubber: Rubber { start_surface, start_core, ..car.rubber.clone() }, ..car.clone() });
        }
        "warm" => [warm; 4],
        "cold" => [Rubber::COLD; 4],
        "hot" => [heated(HOT); 4],
        "worn" => [Tread { wear: 1.0, ..warm }; 4],
        "front-hot" => [warmer, warmer, warm, warm],
        "rear-hot" => [warm, warm, warmer, warmer],
        _ => return None,
    };
    Some(car.with_tyres_held_at(treads))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = include_str!("all/roadster.car");
    const GT3: &str = include_str!("all/gt3.car");

    #[test]
    fn only_a_car_on_slicks_is_a_racing_car() {
        for (text, limit) in [(TEXT, 1.0), (GT3, 2.0)] {
            for tyres in ["warm", "live", "cold-start", "worn", "hot"] {
                let car = load(&format!("some.car@{tyres}"), text).unwrap();
                assert!(expected(&car, 1.0, 2.0) == limit);
            }
        }
    }

    #[test]
    fn tyres_are_held_unless_they_are_live() {
        let car = car_file::parse_car(TEXT).unwrap();
        assert!(car.held.is_none() && fitted(&car, "live").unwrap().held.is_none());
        let cold = fitted(&car, "cold-start").unwrap();
        assert!(cold.held.is_none() && cold.is_valid() && sim::initial(&cold).treads == [Rubber::COLD; 4]);
        for tyres in ["warm", "cold", "hot", "worn", "front-hot", "rear-hot"] {
            let held = fitted(&car, tyres).unwrap();
            assert!(held.held.is_some() && sim::initial(&held).treads == held.new_tyres());
        }
        assert!(fitted(&car, "").is_none() && fitted(&car, "Warm").is_none());
    }

    #[test]
    fn a_name_has_a_file_and_tyres() {
        assert!(file_of("") == CAR_FILE && file_of("@live") == CAR_FILE);
        assert!(file_of("a/b.car") == "a/b.car" && file_of("a@b/c.car@worn") == "a@b/c.car");
        assert!(load("@live", TEXT).unwrap().held.is_none() && load("x.car", TEXT).unwrap().held.is_some());
        assert!(load("x.car@flat", TEXT).unwrap_err().contains("flat") && load("x.car", "").unwrap_err().contains("x.car"));
    }

    /// Against numbers from here, since all other tests ask the same tyres what they should do. Whoever tunes the car file
    /// has to look at them again.
    #[test]
    fn each_condition_costs_what_its_name_says() {
        let car = car_file::parse_car(TEXT).unwrap();
        for (tyres, front, rear) in [
            ("warm", 1.0, 1.0),
            ("cold", 0.90, 0.90),
            ("hot", 0.87, 0.87),
            ("worn", 0.92, 0.92),
            ("front-hot", 0.94, 1.0),
            ("rear-hot", 1.0, 0.94),
        ] {
            let grips = fitted(&car, tyres).unwrap().new_tyres().map(|tread| car.rubber.grip_of(&tread));
            for (grip, expected) in grips.iter().zip([front, front, rear, rear]) {
                assert!((grip - expected).abs() < 0.02);
            }
        }
    }

    #[test]
    fn only_the_named_axle_has_less_grip() {
        let car = car_file::parse_car(TEXT).unwrap();
        let grips = |tyres: &str| fitted(&car, tyres).unwrap().new_tyres().map(|tread| car.rubber.grip_of(&tread));
        assert!(grips("warm") == [1.0; 4]);
        let front = grips("front-hot");
        assert!(front[0] < 0.95 && front[1] < 0.95 && front[2] == 1.0 && front[3] == 1.0);
        let rear = grips("rear-hot");
        assert!(rear[0] == 1.0 && rear[1] == 1.0 && rear[2] < 0.95 && rear[3] < 0.95);
    }
}
