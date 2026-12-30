//! From what the agent wants to show to a page that the game draws. Curves come out of recorded drives here, so that neither the
//! agent nor the game has to copy them.

use coach::page::{
    shown, Bar, Block, Chart, Curve, Drive as Named, Lane, Mark, Number, Page, Span, Tone, LONGEST_LABEL, LONGEST_MARK, LONGEST_TEXT, LONGEST_TITLE,
    LONGEST_VALUE, MOST_BLOCKS, MOST_COLUMNS, MOST_DRIVES, MOST_LANES, MOST_LINES, MOST_MARKS, MOST_NUMBERS, MOST_ROWS, MOST_SPANS, WIDEST_TABLE,
};
use coach::corners_within;
use json::Json;
use tb_types::{Snapshot, KMH_PER_M_S};

use crate::arguments::Arguments;
use crate::drive::{Drive, CHANNELS};
use crate::orders::{number, one_line, schema, whole, words};
use crate::places::TrackFile;

const KM_PER_MILE: f64 = 1.609344;
/// A shorter piece shows nothing, in m.
const SHORTEST: f64 = 10.0;
const MOST_NUMBER: f64 = 1e6;
/// How much later each drive is than the last one.
const GAP: &str = "gap";

/// Besides `CHANNELS`, and with the same fields. Those of a speed are in km/h.
const USUAL: [(&str, &str, usize, fn(&Snapshot) -> f64); 6] = [
    (SPEED, "Speed", 1, |car| car.body.velocity.length() * KMH_PER_M_S),
    ("throttle", "Throttle, %", 0, |car| 100.0 * car.control.throttle),
    ("brake", "Brake, %", 0, |car| 100.0 * car.control.brake),
    ("steering", "Steering, %, left above 0", 0, |car| 100.0 * car.control.steering),
    ("gear", "Gear", 0, |car| car.gear as f64),
    ("offset", "Metres to the left of the middle", 2, |car| car.place.map_or(0.0, |place| place.offset)),
];
const SPEED: &str = "speed";

/// Which drive a chart is to show.
#[derive(Clone, Debug, PartialEq)]
pub enum Which {
    Lap(String),
    Attempt {
        exercise: Option<String>,
        /// 0 is the first drive from the same start.
        number: u32,
        /// The attempt beside it, whose start counts for 0.
        beside: Option<u32>,
    },
}

/// One that was found.
pub struct Found {
    pub drive: Drive,
    /// Such as `Attempt 12`, and how it went, such as `9.840 s`.
    pub name: String,
    pub result: String,
    /// Of a lap.
    pub weather: Option<String>,
}

/// `find` looks for a drive on this track.
pub fn page(arguments: &Json, track: &TrackFile, is_mph: bool, mut find: impl FnMut(&Which) -> Result<Found, String>) -> Result<Page, String> {
    let from = Arguments::new(arguments, "", &["title", "blocks"])?;
    let title = needed(&from, "title", LONGEST_TITLE)?;
    let mut blocks = Vec::new();
    for (at, json) in from.list("blocks", MOST_BLOCKS)?.iter().enumerate() {
        let name = format!("blocks[{at}]");
        let kind = json.get("kind").and_then(|kind| kind.words()).unwrap_or("");
        let of = |fields: &[&str]| from.within(&name, json, fields);
        blocks.push(match kind {
            "text" => {
                let from = of(&["kind", "title", "text"])?;
                Block::Text { title: heading(&from)?, text: lines(&from)? }
            }
            "numbers" => numbers(&of(&["kind", "items"])?)?,
            "chart" => Block::Chart(chart(&of(&["kind", "title", "channels", "drives", "from", "to", "marks"])?, track, is_mph, &mut find)?),
            "bars" => bars(&of(&["kind", "title", "items"])?)?,
            "table" => table(&of(&["kind", "title", "columns", "rows"])?)?,
            _ => return Err(format!("`{name}.kind` has to be text, numbers, chart, bars or table.")),
        });
    }
    Ok(Page { title, blocks })
}

/// What the player reads. A number stands as the agent has written it.
fn read(at: &str, json: &Json, most: usize) -> Result<String, String> {
    let words = match (json.words(), json.number()) {
        (Some(words), _) => one_line(String::from(words)),
        (None, Some(_)) => json.text(),
        _ => return Err(format!("`{at}` has to be a text.")),
    };
    let words = shown(&words).map_err(|sign| format!("`{at}` has the sign {sign}, which the game's letters lack. Write it without."))?;
    let count = words.chars().count();
    if count > most { Err(format!("`{at}` has {count} characters, and {most} have room.")) } else { Ok(words) }
}

fn optional(from: &Arguments<'_>, name: &str, most: usize) -> Result<Option<String>, String> {
    from.get(name).map(|json| read(&from.path(name), json, most)).transpose()
}

fn needed(from: &Arguments<'_>, name: &str, most: usize) -> Result<String, String> {
    from.needed(name, optional(from, name, most)?.filter(|words| !words.is_empty()))
}

/// A text whose lines stay as the agent has broken it, such as the steps of a list.
fn lines(from: &Arguments<'_>) -> Result<String, String> {
    let text = from.needed("text", from.words("text")?)?;
    let at = from.path("text");
    let mut lines = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        lines.push(read(&at, &Json::of(line), LONGEST_TEXT)?);
    }
    let (count, text) = (lines.len(), lines.join("\n"));
    match text.chars().count() {
        0 => Err(format!("`{at}` is empty.")),
        long if long > LONGEST_TEXT => Err(format!("`{at}` has {long} characters, and {LONGEST_TEXT} have room.")),
        _ if count > MOST_LINES => Err(format!("`{at}` has {count} lines, and {MOST_LINES} have room.")),
        _ => Ok(text),
    }
}

fn heading(from: &Arguments<'_>) -> Result<String, String> {
    Ok(optional(from, "title", LONGEST_TITLE)?.unwrap_or_default())
}

fn tone(from: &Arguments<'_>) -> Result<Option<Tone>, String> {
    let Some(name) = from.words("tone")? else { return Ok(None) };
    Tone::named(&name).map(Some).ok_or(format!("`{}` has to be one of {}.", from.path("tone"), Tone::NAMES.join(", ")))
}

fn numbers(from: &Arguments<'_>) -> Result<Block, String> {
    let mut numbers = Vec::new();
    for (at, json) in from.list("items", MOST_NUMBERS)?.iter().enumerate() {
        let one = from.within(&format!("items[{at}]"), json, &["value", "label", "detail", "tone"])?;
        numbers.push(Number {
            value: needed(&one, "value", LONGEST_VALUE)?,
            label: needed(&one, "label", LONGEST_LABEL)?,
            detail: optional(&one, "detail", LONGEST_LABEL)?.unwrap_or_default(),
            tone: tone(&one)?.unwrap_or(Tone::You),
        });
    }
    Ok(Block::Numbers(numbers))
}

fn bars(from: &Arguments<'_>) -> Result<Block, String> {
    let mut rows = Vec::new();
    for (at, json) in from.list("items", MOST_ROWS)?.iter().enumerate() {
        let one = from.within(&format!("items[{at}]"), json, &["label", "value", "text", "tone"])?;
        let value = one.needed("value", one.number("value", -MOST_NUMBER, MOST_NUMBER)?)?;
        let text = match optional(&one, "text", LONGEST_VALUE)?.filter(|text| !text.is_empty()) {
            Some(text) => text,
            None => needed(&one, "value", LONGEST_VALUE)?,
        };
        rows.push(Bar { label: needed(&one, "label", LONGEST_LABEL)?, value, text, tone: tone(&one)?.unwrap_or(Tone::You) });
    }
    Ok(Block::Bars { title: heading(from)?, rows })
}

fn table(from: &Arguments<'_>) -> Result<Block, String> {
    let cells = |name: &str, list: &[Json]| list.iter().enumerate().map(|(at, json)| read(&from.path(&format!("{name}[{at}]")), json, WIDEST_TABLE)).collect::<Result<Vec<String>, String>>();
    let columns = cells("columns", from.list("columns", MOST_COLUMNS)?)?;
    let mut rows = Vec::new();
    for (at, json) in from.list("rows", MOST_ROWS)?.iter().enumerate() {
        let name = format!("rows[{at}]");
        let row = json.list().filter(|row| row.len() == columns.len());
        rows.push(cells(&name, row.ok_or(format!("`{}` has to be a list with {} cells, one for each column.", from.path(&name), columns.len()))?)?);
    }
    Ok(Block::Table { title: heading(from)?, columns, rows })
}

/// Which drives a chart shows, with the colours that the agent has chosen.
fn drives(from: &Arguments<'_>) -> Result<Vec<(Which, Option<Tone>)>, String> {
    let mut drives = Vec::new();
    for (at, json) in from.list("drives", MOST_DRIVES)?.iter().enumerate() {
        let one = from.within(&format!("drives[{at}]"), json, &["lap", "attempt", "exercise", "tone"])?;
        let which = match (one.words("lap")?, one.whole("attempt", 0.0, MOST_NUMBER)?, one.words("exercise")?) {
            (Some(name), None, None) => Which::Lap(name),
            (None, Some(number), exercise) => Which::Attempt { exercise, number, beside: None },
            _ => return Err(format!("`{}` needs either `lap`, or `attempt` and perhaps `exercise`.", from.path(&format!("drives[{at}]")))),
        };
        drives.push((which, tone(&one)?));
    }
    // An agent that names the exercise once means it for all.
    let named = drives.iter().find_map(|(which, _)| match which {
        Which::Attempt { exercise, .. } => exercise.clone(),
        Which::Lap(_) => None,
    });
    for (which, _) in &mut drives {
        if let Which::Attempt { exercise, .. } = which {
            *exercise = exercise.take().or_else(|| named.clone());
        }
    }
    // Two attempts may have had different starts, and 0 is the first drive from that of the attempt beside it.
    let attempts: Vec<(Option<String>, u32)> = drives.iter().filter_map(|(which, _)| match which {
        Which::Attempt { exercise, number, .. } if *number > 0 => Some((exercise.clone(), *number)),
        _ => None,
    }).collect();
    for (which, _) in &mut drives {
        if let Which::Attempt { exercise, number: 0, beside } = which {
            *beside = attempts.iter().find(|(other, _)| other == exercise).map(|(_, number)| *number);
        }
    }
    Ok(drives)
}

/// The first one is the player's and the last one is what it is compared with, unless the agent says something else.
fn tones(chosen: &[Option<Tone>], from: &Arguments<'_>) -> Result<Vec<Tone>, String> {
    let mut taken: Vec<Tone> = chosen.iter().flatten().copied().collect();
    if taken.iter().enumerate().any(|(at, tone)| taken[..at].contains(tone)) {
        return Err(format!("Two of `{}` have the same `tone`, so nobody could tell them apart.", from.path("drives")));
    }
    let mut tones = Vec::new();
    for (at, tone) in chosen.iter().enumerate() {
        let usual = if at == 0 {
            [Tone::You, Tone::Other, Tone::Quiet, Tone::Good, Tone::Bad]
        } else if at + 1 == chosen.len() {
            [Tone::Other, Tone::Quiet, Tone::Good, Tone::Bad, Tone::You]
        } else {
            [Tone::Quiet, Tone::Good, Tone::Bad, Tone::You, Tone::Other]
        };
        let tone = tone.or(usual.into_iter().find(|tone| !taken.contains(tone))).unwrap_or(Tone::Quiet);
        taken.push(tone);
        tones.push(tone);
    }
    Ok(tones)
}

fn chart(from: &Arguments<'_>, track: &TrackFile, is_mph: bool, find: &mut impl FnMut(&Which) -> Result<Found, String>) -> Result<Chart, String> {
    let round = track.track.info().length;
    // Before a drive is read from the disk.
    let title = heading(from)?;
    let mut channels = Vec::new();
    for json in from.list("channels", MOST_LANES)? {
        let known = || USUAL.iter().chain(CHANNELS.iter());
        let channel = known().find(|(name, ..)| Some(*name) == json.words());
        if channel.is_none() && json.words() != Some(GAP) {
            let names: Vec<&str> = [GAP].into_iter().chain(known().map(|(name, ..)| *name)).collect();
            return Err(format!("There is no channel {}. There are {}.", json.text(), names.join(", ")));
        }
        channels.push(channel);
    }
    let wanted = drives(from)?;
    let tones = tones(&wanted.iter().map(|(_, tone)| *tone).collect::<Vec<Option<Tone>>>(), from)?;
    let mut found = wanted.iter().map(|(which, _)| find(which)).collect::<Result<Vec<Found>, String>>()?;
    let extent = found[0].drive.extent_from(from.number("from", 0.0, round)?);
    let begin = extent.0;
    let length = match from.number("to", 0.0, round)? {
        Some(to) => Some((to - begin).rem_euclid(round)).filter(|length| *length > 0.0).unwrap_or(round),
        None => extent.1,
    };
    let to = (begin + length).rem_euclid(round);
    if length < SHORTEST {
        return Err(format!("A chart needs a piece of {SHORTEST} m or more, and this one goes from {begin:.0} m to {to:.0} m."));
    }
    let mut lanes = Vec::new();
    for channel in channels {
        lanes.push(match channel {
            None => gap(&found, begin, length)?,
            Some((name, title, digits, of)) => {
                let is_speed = *name == SPEED;
                let factor = if is_speed && is_mph { 1.0 / KM_PER_MILE } else { 1.0 };
                let mut curves = Vec::new();
                for (at, one) in found.iter_mut().enumerate() {
                    let part = one.drive.values(begin, length, |car| rounded(of(car) * factor, *digits));
                    let (from, to, values) = part.ok_or_else(|| format!("{} has nothing from {begin:.0} m to {to:.0} m. {}", one.name, one.drive.extent()))?;
                    curves.push(Curve { drive: at, from: rounded(from, 1), to: rounded(to, 1), values });
                }
                let title = if is_speed { format!("{title}, {}", unit(is_mph)) } else { String::from(*title) };
                Lane { title, curves }
            }
        });
    }
    let mut marks = Vec::new();
    if from.has("marks") {
        for (at, json) in from.list("marks", MOST_MARKS)?.iter().enumerate() {
            let one = from.within(&format!("marks[{at}]"), json, &["place", "text"])?;
            let place = one.needed("place", one.number("place", 0.0, round)?)?;
            let after = (place - begin).rem_euclid(round);
            if after > length {
                return Err(format!("`{}` is {place} m, and this chart goes from {begin:.0} m to {to:.0} m.", one.path("place")));
            }
            marks.push(Mark { text: needed(&one, "text", LONGEST_MARK)?, place: rounded(after, 1) });
        }
    }
    // The names come from a file, so one that the game couldn't show is left out.
    let corners = corners_within(&track.corners, begin, length, round).into_iter().filter_map(|corner| {
        let name = shown(&corner.name).ok().filter(|name| name.chars().count() <= LONGEST_LABEL)?;
        Some(Span { name, from: rounded(corner.from, 1), to: rounded(corner.to, 1) })
    });
    Ok(Chart {
        title,
        length: rounded(length, 1),
        drives: found.iter().zip(tones).map(|(one, tone)| Named { name: format!("{}, {}", one.name, one.result), tone }).collect(),
        lanes,
        spans: corners.take(MOST_SPANS).collect(),
        marks,
    })
}

/// How much time each drive has lost to the last one since the piece began.
fn gap(found: &[Found], begin: f64, length: f64) -> Result<Lane, String> {
    let Some((last, others)) = found.split_last().filter(|(_, others)| !others.is_empty()) else {
        return Err(String::from("The gap needs two drives or more: it is the time that each one loses to the last one."));
    };
    let mut weathers = found.iter().filter_map(|one| one.weather.as_ref());
    let weather = weathers.next();
    if weathers.any(|other| Some(other) != weather) {
        return Err(String::from("These laps were in different weather, so what one loses to the other says nothing about the driving. `laps` has the weather of each."));
    }
    let mut curves = Vec::new();
    for (at, one) in others.iter().enumerate() {
        let lost = one.drive.lost(&last.drive, begin, length);
        let (from, to, values) = lost.ok_or_else(|| format!("{} and {} have no piece of it in common. {} {}", one.name, last.name, one.drive.extent(), last.drive.extent()))?;
        curves.push(Curve { drive: at, from: rounded(from, 1), to: rounded(to, 1), values: values.into_iter().map(|value| rounded(value, 3)).collect() });
    }
    let mut signs = last.name.chars();
    let name: String = signs.next().into_iter().flat_map(|first| first.to_lowercase()).chain(signs).collect();
    Ok(Lane { title: format!("Time lost to {name}, s"), curves })
}

/// As the player has chosen it.
pub fn unit(is_mph: bool) -> &'static str {
    if is_mph { "mph" } else { "km/h" }
}

/// A shorter number leaves more room in the file.
fn rounded(number: f64, digits: usize) -> f64 {
    let factor = 10f64.powi(digits as i32);
    (number * factor).round() / factor
}

fn list(items: Json, description: &str) -> Json {
    Json::object(vec![("type", Json::of("array")), ("items", items), ("description", Json::of(description))])
}

/// Of the arguments that `page` takes.
pub fn page_schema() -> Json {
    let text = || Json::object(vec![("type", Json::of("string"))]);
    let tones = "What its colour says: you (the player), other (who they are compared with), good, bad or quiet.";
    let item = schema("", &["value", "label"], vec![
        ("value", Json::object(vec![("type", Json::List(vec![Json::of("string"), Json::of("number")])), ("description", Json::of("Of numbers: a short text with its unit, such as 28 m. Of bars: a number, for the bar's length. Below 0 it goes to the left."))])),
        ("label", words("Up to 40 characters.")),
        ("detail", words("Only of numbers: a small line below the label.")),
        ("text", words("Only of bars: what stands at its end, such as +0.12 s. Left out, it is the value.")),
        ("tone", words(tones)),
    ]);
    let drive = schema("", &[], vec![
        ("lap", words("Name of a kept lap.")),
        ("attempt", whole("In place of a lap: number of an attempt. 0 is the first drive from the same start, which the player sees as the computer.")),
        ("exercise", words("Of the attempt. Left out, it is that of the chart's other attempts, or else the one that the player drives now or drove last.")),
        ("tone", words("Left out, the first drive is you and the last one is other.")),
    ]);
    let mark = schema("", &["place", "text"], vec![("place", number("In m along the track.")), ("text", words("Up to 24 characters, such as: Brake here."))]);
    let channels: Vec<&str> = [GAP].into_iter().chain(USUAL.iter().chain(CHANNELS.iter()).map(|(name, ..)| *name)).collect();
    let kinds = "text (a paragraph), numbers (up to 4 large ones beside each other), chart (curves of real drives by place), bars, or table.";
    let block = schema("", &["kind"], vec![
        ("kind", words(kinds)),
        ("title", words("Its heading, up to 60 characters. Not for numbers.")),
        ("text", words("Of a text: up to 600 characters in up to 12 lines. A chart counts its metres from its left edge, and the player sees no other places, so say where something is by the corner or by a mark of the chart.")),
        ("items", list(item, "Of numbers, up to 4, or of bars, up to 12.")),
        ("channels", list(text(), &format!("Of a chart: 1 to 3, each with curves of its own below each other. The gap is the time that each drive loses to the last one. There are {}.", channels.join(", ")))),
        ("drives", list(drive, "Of a chart: 1 to 4. The game writes their names and times beside the curves. For a comparison, the player's comes first and the better one last.")),
        ("from", number("Of a chart: where it begins, in m along the track. Left out, it is where the first drive begins.")),
        ("to", number("Of a chart: where it ends.")),
        ("marks", list(mark, "Of a chart: up to 4 lines across it, with words.")),
        ("columns", list(text(), "Of a table: up to 6 headings.")),
        ("rows", list(list(Json::object(vec![]), "A cell for each column, as a text or a number."), "Of a table: up to 12.")),
    ]);
    schema("", &["title", "blocks"], vec![
        ("title", words("The one thought of this page, up to 60 characters, such as: Brake later into the last corner.")),
        ("blocks", list(block, "Below each other, 1 to 12. Two or three are usually enough.")),
    ])
}
