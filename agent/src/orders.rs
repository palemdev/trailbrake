//! From what the agent wants to a plan that the game reads.

use car_file::{Setup, Value};
use coach::{Exercise, Goal, Plan, Range, Start, Then, Tyres, MOST_EXERCISES};
use json::Json;
use tb_types::KMH_PER_M_S;

use crate::arguments::Arguments;

/// In m, km/h and s. What the car can do is for the game to find out.
const FAR: f64 = 100_000.0;
const WIDE: f64 = 100.0;
const FAST: f64 = 720.0;
const LONG: f64 = 7200.0;
const MOST_GEARS: f64 = 12.0;
const MOST_TIMES: f64 = 200.0;
const BIG: f64 = 1e9;

/// Of each exercise, and of the first one besides.
const FIELDS: [&str; 10] = ["title", "note", "start", "end_place", "tyres", "abs", "traction_control", "automatic_shifting", "setup", "goal"];
const OF_ALL: [&str; 2] = ["message", "more"];

/// `time_at` says when a kept lap was at a place, so that an agent needn't work it out.
pub fn plan(
    arguments: &Json,
    track: &str,
    car: &str,
    mut time_at: impl FnMut(&str, f64, bool) -> Result<f64, String>,
) -> Result<Plan, String> {
    let known: Vec<&str> = FIELDS.into_iter().chain(OF_ALL).collect();
    let from = Arguments::new(arguments, "", &known)?;
    let mut exercises = vec![exercise(&from, &mut time_at)?];
    if let Some(more) = from.get("more") {
        let more = more.list().ok_or(String::from("`more` has to be a list of exercises."))?;
        // Before any is worked out, since each may read a lap.
        if more.len() >= MOST_EXERCISES {
            return Err(format!("A set has up to {MOST_EXERCISES} exercises."));
        }
        for (at, one) in more.iter().enumerate() {
            exercises.push(exercise(&Arguments::new(one, &format!("more[{at}]"), &FIELDS)?, &mut time_at)?);
        }
    }
    checked(Plan { track: String::from(track), car: String::from(car), message: from.words("message")?.map(one_line), page: None, exercises })
}

fn exercise(from: &Arguments<'_>, time_at: &mut impl FnMut(&str, f64, bool) -> Result<f64, String>) -> Result<Exercise, String> {
    let start_json = from.needed("start", from.get("start"))?;
    let start = from.within("start", start_json, &["place", "offset", "offset_to", "speed", "speed_to", "gear", "lap", "from_place", "to_place", "from_time", "to_time"])?;
    let start = if start.has("lap") {
        if let Some(name) = ["place", "offset", "offset_to", "speed", "speed_to", "gear"].into_iter().find(|name| start.has(name)) {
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
            offset: range(&start, ["offset", "offset_to"], -WIDE, WIDE, 1.0)?,
            speed: range(&start, ["speed", "speed_to"], 0.0, FAST, 1.0 / KMH_PER_M_S)?,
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
    Ok(Exercise {
        title: one_line(from.needed("title", from.words("title")?)?),
        note: from.words("note")?.map(one_line),
        start,
        tyres,
        has_abs: from.is_on("abs")?,
        has_traction_control: from.is_on("traction_control")?,
        is_automatic: from.is_on("automatic_shifting")?,
        setup: from.get("setup").map(|json| setup(from, json)).transpose()?,
        goal: from.get("goal").map(|json| goal(from, json)).transpose()?,
    })
}

/// One number, or all between the two in either order. The game has so many `units` for one of the agent's.
fn range(from: &Arguments<'_>, [name, to]: [&str; 2], least: f64, most: f64, units: f64) -> Result<Option<Range>, String> {
    let of = |name: &str| Ok::<Option<f64>, String>(from.number(name, least, most)?.map(|number| rounded(number * units)));
    match (of(name)?, of(to)?) {
        (None, None) => Ok(None),
        (Some(one), None) => Ok(Some(Range::only(one))),
        (Some(one), Some(other)) => Ok(Some(Range { least: one.min(other), most: one.max(other) })),
        (None, Some(_)) => Err(format!("`{to}` is the other end of a range, and needs `{name}`.")),
    }
}

fn goal(around: &Arguments<'_>, json: &Json) -> Result<Goal, String> {
    let from = around.within("goal", json, &["times", "time", "braking", "lowest_speed", "last_speed", "then", "faster_by"])?;
    let speed = |name: &str| Ok::<Option<f64>, String>(from.number(name, 0.0, FAST)?.map(|speed| rounded(speed / KMH_PER_M_S)));
    let by = from.number("faster_by", 0.5, FAST)?.map(|by| rounded(by / KMH_PER_M_S));
    let then = match (from.words("then")?.as_deref(), by) {
        (None | Some("stay"), None) => Then::Stay,
        (None | Some("faster"), Some(by)) => Then::Faster(by),
        (Some("next"), None) => Then::Next,
        (Some("faster"), None) => return Err(String::from("`goal.then` is faster, so it needs `goal.faster_by` in km/h.")),
        (Some("stay" | "next"), Some(_)) => return Err(String::from("`goal.faster_by` is only for `goal.then` = faster.")),
        (Some(_), _) => return Err(String::from("`goal.then` has to be stay, faster or next.")),
    };
    Ok(Goal {
        times: from.whole("times", 1.0, MOST_TIMES)?.unwrap_or(1),
        time: from.number("time", 0.0, LONG)?,
        lowest_speed: speed("lowest_speed")?,
        last_speed: speed("last_speed")?,
        braking: from.number("braking", 0.0, FAR)?,
        then,
    })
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

fn setup(around: &Arguments<'_>, json: &Json) -> Result<Setup, String> {
    let from = around.within("setup", json, &["name", "values"])?;
    let mut setup = Setup::new(&from.words("name")?.unwrap_or(String::from("From the agent")));
    if let Some(values) = from.get("values") {
        let paths: Vec<String> = Value::ALL.iter().map(|value| value.path()).collect();
        let known: Vec<&str> = paths.iter().map(|path| path.as_str()).collect();
        let values = from.within("values", values, &known)?;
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
            ("offset_to", number("Makes it a range: each attempt begins somewhere else between `offset` and this.")),
            ("speed", number("In km/h. Left out, it is as fast as the computer's driver is there.")),
            ("speed_to", number("Makes it a range, such as 180 to 195: each attempt begins at another speed between `speed` and this.")),
            ("gear", whole("From 1 on. Left out, it fits the speed.")),
            ("lap", words("Name of a kept lap of this track and car, in place of all above.")),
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
    let goal = schema(
        "What the attempts are to reach. An attempt that doesn't get to the end never counts. Without any field, one clean attempt is enough. The player sees the goal, and how far it is.",
        &[],
        vec![
            ("times", whole("So many attempts in a row have to do it. Left out, it is 1.")),
            ("time", number("In s, at most. Give it along with any speed or place below, a little above the first drive's time: without it a slow attempt can reach the goal.")),
            ("braking", number("The first braking begins so many m after the start, or later.")),
            ("lowest_speed", number("In km/h, at least, at the slowest point.")),
            ("last_speed", number("In km/h, at least, at the end.")),
            ("then", words("What comes once it is reached: stay (the same goes on), faster (the same, but its start is faster by `faster_by`), or next (the next one of the set). Left out, it is stay.")),
            ("faster_by", number("In km/h.")),
        ],
    );
    let more = Json::object(vec![
        ("type", Json::of("array")),
        ("items", Json::object(vec![("type", Json::of("object"))])),
        ("description", Json::of("Further exercises, up to 19, which make it a set. Each is an object with the same fields as here, but without `message` and `more`. The player gets to the next one by the goal's `then` = next, or by a button.")),
    ]);
    schema(
        "",
        &["title", "start"],
        vec![
            ("title", words("What the player reads first. Up to 60 characters. Many players don't know the corners' names, so also say where it is, such as: the last corner.")),
            ("note", words("What to try, in one or two short sentences, shown before the first attempt. Up to 240 characters.")),
            ("message", words("Shown as soon as the game has it, up to 240 characters. Usually not needed.")),
            ("start", start),
            ("end_place", number("Where an attempt ends, in m along the track, 20 m or more after the start. After the exit of the corner is usually good. Not with `start.lap`.")),
            ("tyres", words("warm or cold. Both are new. Left out, it is as the player has it.")),
            ("abs", switch("Left out, it is as the player has it, as with the next two.")),
            ("traction_control", switch("")),
            ("automatic_shifting", switch("")),
            ("setup", setup),
            ("goal", goal),
            ("more", more),
        ],
    )
}
