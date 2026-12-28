//! From what the agent wants to a plan that the game reads.

use car_file::{Setup, Value};
use coach::{Exercise, Plan, Range, Start, Tyres};
use json::Json;
use tb_types::KMH_PER_M_S;

use crate::arguments::Arguments;

/// In m, km/h and s. What the car can do is for the game to find out.
const FAR: f64 = 100_000.0;
const WIDE: f64 = 100.0;
const FAST: f64 = 720.0;
const LONG: f64 = 7200.0;
const MOST_GEARS: f64 = 12.0;
const BIG: f64 = 1e9;

const FIELDS: [&str; 10] =
    ["title", "note", "message", "start", "end_place", "tyres", "abs", "traction_control", "automatic_shifting", "setup"];

/// `time_at` says when a kept lap was at a place, so that an agent needn't work it out.
pub fn plan(
    arguments: &Json,
    track: &str,
    car: &str,
    mut time_at: impl FnMut(&str, f64, bool) -> Result<f64, String>,
) -> Result<Plan, String> {
    let from = Arguments::new(arguments, "", &FIELDS)?;
    let start_json = from.needed("start", from.get("start"))?;
    let start = Arguments::new(start_json, "start", &["place", "offset", "speed", "gear", "lap", "from_place", "to_place", "from_time", "to_time"])?;
    let start = if start.has("lap") {
        if let Some(name) = ["place", "offset", "speed", "gear"].into_iter().find(|name| start.has(name)) {
            return Err(format!("A start from a lap is as it was driven, so leave `start.{name}` out."));
        }
        if from.has("end_place") {
            return Err(String::from("A start from a lap ends at `start.to_place` or `start.to_time`, so leave `end_place` out."));
        }
        let lap = start.needed("lap", start.words("lap")?)?;
        let mut time = |by_time: &str, by_place: &str, is_end: bool| match (start.number(by_time, 0.0, LONG)?, start.number(by_place, 0.0, FAR)?) {
            (Some(time), None) => Ok(time),
            (None, Some(place)) => time_at(&lap, place, is_end),
            _ => Err(format!("A start from a lap needs either `start.{by_place}` or `start.{by_time}`.")),
        };
        let (begin, end) = (time("from_time", "from_place", false)?, time("to_time", "to_place", true)?);
        Start::Piece { lap, from: rounded(begin), to: rounded(end) }
    } else {
        for name in ["from_place", "to_place", "from_time", "to_time"] {
            if start.has(name) {
                return Err(format!("`start.{name}` is for a piece of a lap, and needs `start.lap`."));
            }
        }
        Start::Driven {
            place: start.needed("place", start.number("place", 0.0, FAR)?)?,
            offset: start.number("offset", -WIDE, WIDE)?.map(Range::only),
            speed: start.number("speed", 0.0, FAST)?.map(|speed| Range::only(rounded(speed / KMH_PER_M_S))),
            gear: start.whole("gear", 1.0, MOST_GEARS)?.map(|gear| gear as i32),
            end: from.needed("end_place", from.number("end_place", 0.0, FAR)?)?,
        }
    };
    let tyres = match from.words("tyres")?.as_deref() {
        None => None,
        Some("warm") => Some(Tyres::Warm),
        Some("cold") => Some(Tyres::Cold),
        Some(_) => return Err(String::from("`tyres` has to be warm or cold.")),
    };
    let exercise = Exercise {
        title: one_line(from.needed("title", from.words("title")?)?),
        note: from.words("note")?.map(one_line),
        start,
        tyres,
        has_abs: from.is_on("abs")?,
        has_traction_control: from.is_on("traction_control")?,
        is_automatic: from.is_on("automatic_shifting")?,
        setup: from.get("setup").map(setup).transpose()?,
        goal: None,
    };
    checked(Plan { track: String::from(track), car: String::from(car), message: from.words("message")?.map(one_line), exercises: vec![exercise] })
}

/// To the ms, and to the mm/s.
fn rounded(number: f64) -> f64 {
    (number * 1000.0).round() / 1000.0
}

/// The display has no lines of its own for it, and the file has none either.
pub fn one_line(words: String) -> String {
    words.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// By the same eyes as the game's, so that a plan that is wrong by itself never gets there.
pub fn checked(plan: Plan) -> Result<Plan, String> {
    let read = Plan::read(&plan.text()).map_err(|error| format!("This can't be: {}.", error.message))?;
    // Such as a `#`, which begins a comment in a file.
    if read != plan {
        return Err(String::from("The texts have signs that a file can't hold, such as # or quotes at an end. Write them without."));
    }
    Ok(plan)
}

fn setup(json: &Json) -> Result<Setup, String> {
    let from = Arguments::new(json, "setup", &["name", "values"])?;
    let mut setup = Setup::new(&from.words("name")?.unwrap_or(String::from("From the agent")));
    if let Some(values) = from.get("values") {
        let paths: Vec<String> = Value::ALL.iter().map(|value| value.path()).collect();
        let known: Vec<&str> = paths.iter().map(|path| path.as_str()).collect();
        let values = Arguments::new(values, "setup.values", &known)?;
        for (value, path) in Value::ALL.into_iter().zip(&paths) {
            setup.values[value as usize] = values.number(path, -BIG, BIG)?;
        }
    }
    Ok(setup)
}

fn of_type(name: &str, description: &str) -> Json {
    Json::object(vec![("type", Json::of(name)), ("description", Json::of(description))])
}

pub fn number(description: &str) -> Json {
    of_type("number", description)
}

pub fn whole(description: &str) -> Json {
    of_type("integer", description)
}

pub fn words(description: &str) -> Json {
    of_type("string", description)
}

pub fn switch(description: &str) -> Json {
    of_type("boolean", description)
}

/// An object with these fields and no others, as JSON Schema.
pub fn schema(description: &str, needed: &[&str], fields: Vec<(&str, Json)>) -> Json {
    let mut schema = vec![("type", Json::of("object"))];
    if !description.is_empty() {
        schema.push(("description", Json::of(description)));
    }
    schema.push(("properties", Json::object(fields)));
    schema.push(("required", Json::List(needed.iter().map(|name| Json::of(name)).collect())));
    schema.push(("additionalProperties", Json::Bool(false)));
    Json::object(schema)
}

/// Of the arguments that `plan` takes.
pub fn plan_schema() -> Json {
    let values = Value::ALL.iter().map(|value| value.path()).collect::<Vec<String>>();
    let values = values.iter().map(|path| (path.as_str(), number("In the car file's units. `overview` has its range."))).collect();
    let start = schema(
        "Where the player gets the car: either a place, to which the computer's driver drives, or a piece of a kept lap, exactly as it was driven.",
        &[],
        vec![
            ("place", number("Along the track in m. 100 to 200 m before the braking point is usually good.")),
            ("offset", number("In m to the left of the middle, below 0 to the right. Left out, it is the computer driver's own line.")),
            ("speed", number("In km/h. Left out, it is as fast as the computer's driver is there.")),
            ("gear", whole("From 1 on. Left out, it fits the speed.")),
            ("lap", words("Name of a kept lap of this track and car, in place of the four above.")),
            ("from_place", number("With `lap`: where the piece begins, in m along the track.")),
            ("to_place", number("With `lap`: where it ends.")),
            ("from_time", number("With `lap`, in place of `from_place`: in s since the lap began.")),
            ("to_time", number("With `lap`, in place of `to_place`.")),
        ],
    );
    let setup = schema(
        "Without `values` it is the setup of that name. With them, those count, and the others are as the player has them.",
        &[],
        vec![("name", words("Up to 24 plain characters.")), ("values", schema("", &[], values))],
    );
    schema(
        "",
        &["title", "start"],
        vec![
            ("title", words("What the player reads first. Up to 60 characters.")),
            ("note", words("What to try, in one or two short sentences, shown before the first attempt. Up to 240 characters.")),
            ("message", words("Shown as soon as the game has it, up to 240 characters. Usually not needed.")),
            ("start", start),
            ("end_place", number("Where an attempt ends, in m along the track, 20 m or more after the start. After the exit of the corner is usually good. Not with `start.lap`.")),
            ("tyres", words("warm or cold. Both are new. Left out, it is as the player has it.")),
            ("abs", switch("Left out, it is as the player has it, as with the next two.")),
            ("traction_control", switch("")),
            ("automatic_shifting", switch("")),
            ("setup", setup),
        ],
    )
}
