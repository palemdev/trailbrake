//! Reads a car's model as the game does, says what is in it, and fails if it is refused or doesn't fit the car.
//!
//!     tools/rbuild run //game/model/lab -- content/cars/roadster.model content/cars/roadster.car [TIMES]
//!
//! It reads the bytes so many times, once unless told otherwise. `time` in front of it then gives the time of each.

use model::{Model, WheelParts};
use std::process::ExitCode;
use tb_types::Shape;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let done = match (words.get(1), words.get(2)) {
        (Some(model), Some(car)) => look(model, car, words.get(3).and_then(|times| times.parse().ok()).unwrap_or(1)),
        _ => Err(String::from("usage: lab MODEL CAR [TIMES]")),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn look(path: &str, car_path: &str, times: u32) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let text = std::fs::read_to_string(car_path).map_err(|error| format!("{car_path}: {error}"))?;
    let car = car_file::parse_car(&text).map_err(|error| format!("{car_path}: line {}: {}", error.line, error.message))?;
    let model = model::read_model(&bytes).map_err(|error| format!("{path}: {error}"))?;
    for _ in 1..times {
        model::read_model(&bytes)?;
    }
    say(&model);
    model.check_fit(&sim::info(&car)).map_err(|error| format!("{path} doesn't fit {car_path}: {error}"))?;
    println!("{path}: {} bytes, fits {car_path}", bytes.len());
    Ok(())
}

fn say(model: &Model) {
    println!("{:?}", model.places);
    let parts = &model.parts;
    for (name, shape) in [
        ("body", &parts.body),
        ("cabin", &parts.cabin),
        ("driver", &parts.driver),
        ("glass", &parts.glass),
        ("brake lamps", &parts.brake_lamps),
        ("steering wheel", &parts.steering_wheel),
    ] {
        say_shape(name, shape);
    }
    for (end, WheelParts { tyre, rim, caliper }) in [("front", &parts.front), ("rear", &parts.rear)] {
        for (name, shape) in [("tyre", tyre), ("rim", rim), ("caliper", caliper)] {
            say_shape(&format!("{end} {name}"), shape);
        }
    }
}

fn say_shape(name: &str, shape: &Shape) {
    println!("{name}: {} vertices, {} triangles", shape.vertices.len(), shape.indices.len() / 3);
}
