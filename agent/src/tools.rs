//! What the agent can do, and what it reads. All answers are texts for a reader who also explains them to a person.

use std::fmt::Write;
use std::thread;
use std::time::{Duration, Instant};

use car_file::{parse_garage, parse_setup, Value};
use coach::{Exercise, First, Now, Part, Plan, Report, Start, State, Verdict, FOLDER, NOW, NOW_NAME, PATH, PLAN, REPORT};
use json::Json;
use lap_head::{folder_of, number_of_car, number_of_track, Head, Rules, LAP};
use mcp::{Tool, Tools};
use store::Kind;
use tb_text::read_leniently;
use tb_types::{Weather, KMH_PER_M_S};
use trace::file::{self, HEAD_ROOM};

use crate::arguments::Arguments;
use crate::disk::Disk;
use crate::drive::{Drive, CHANNELS};
use crate::orders::{self, number, one_line, plan_schema, schema, switch, whole, words};
use crate::pages::{self, page_schema, unit, Found, Which};
use crate::places::{Content, TrackFile};

/// The game writes what it does every 10 s.
const STALE: u64 = 30;
/// Of the player's, `game/settings` and `game/setups` write them.
const SETTINGS: Kind = Kind { ending: ".txt", most_bytes: 65_536 };
const SETUP: Kind = Kind { ending: ".txt", most_bytes: 4096 };
const MOST_LAPS: usize = 200;
const MOST_SETUPS: usize = 50;
/// The game needs a second or two to drive to a start.
const FOR_A_START: Duration = Duration::from_secs(12);
/// A page that opens beside a review does so within a frame or two, and the store writes that.
const FOR_A_REVIEW: Duration = Duration::from_millis(1500);
const MOST_WAITING: f64 = 50.0;
const LOOKS_EVERY: Duration = Duration::from_millis(200);
const EVERY: f64 = 10.0;
const LONGEST_NAME: usize = 40;

const OFF: &str = "The player hasn't allowed it. Ask them to switch on \"AI agent\" in the game, under Settings, Driving. Tell them that you, \
and so the company that runs you, then see their laps.";
const CLOSED: &str = "Trailbrake isn't running. Ask the player to start it and to choose the track and the car.";

pub struct Desk {
    disk: Disk,
    content: Content,
    /// In seconds since 1970.
    clock: fn() -> u64,
    /// Of this program, so that two at once don't take the same name for an exercise.
    process: u32,
    last_name: String,
    /// So many since the clock moved on.
    in_this_second: u32,
    /// How many reviews of which exercise the agent knows of.
    reviews: Vec<(String, u32)>,
}

/// A kept lap.
struct Kept {
    name: String,
    head: Head,
}

impl Tools for Desk {
    fn list(&self) -> Vec<Tool> {
        let track = || ("track", words("Its name as in `overview`. Left out, it is the one that the player is on."));
        let car = || ("car", words("The same for the car."));
        let channels = CHANNELS.iter().map(|(name, ..)| *name).collect::<Vec<&str>>().join(", ");
        let look = |drive: (&'static str, Json)| {
            vec![
                drive,
                ("from", number("Where to begin, in m along the track. Left out, it is the beginning.")),
                ("to", number("Where to end.")),
                ("every", number("How far apart the places are in m, from 0.2 on. Usually 10.")),
                ("channels", Json::object(vec![
                    ("type", Json::of("array")),
                    ("items", Json::object(vec![("type", Json::of("string"))])),
                    ("description", Json::of(&format!("Further columns for the table: {channels}."))),
                ])),
                ("table", switch("Whether there is a table at all, besides the corners. Usually true if `from` or `to` is given, and else false.")),
            ]
        };
        let mut of_lap = look(("lap", words("Its name as in `laps`.")));
        of_lap.extend([("other", words("A second lap to compare it with, such as a quicker one of the player's.")), track(), car()]);
        let mut of_attempt = look(("exercise", words("Its name as `set_exercise` gave it. Left out, it is the last one.")));
        of_attempt.extend([
            ("attempt", whole("Shows the path of the attempt with this number. 0 is the first drive from the same start: the computer's, or the kept lap's.")),
            ("other", whole("A second attempt to compare it with, such as 0 for the first drive from the same start.")),
            ("wait", number("Waits up to so many seconds, 50 at most, until there is something new. Left out, it doesn't wait.")),
            ("review", switch("With `wait`: waits for the player's next review, and not for each attempt. Without `exercise` it is then the one that they drive now.")),
        ]);
        let tool = |name, title, is_reading, schema, description| Tool { name, title, description, schema, is_reading };
        vec![
            tool("overview", "Overview", true, schema("", &[], vec![("car", words("Whose setups it tells. Left out, it is the car that the player has."))]),
                "Whether the game runs, with which track, car and exercise, and which tracks, cars, setups and laps there are. Begin with it."),
            tool("track", "Track", true, schema("", &[], vec![track()]),
                "The corners of a track with their names, places, radius, width and slope."),
            tool("laps", "Laps", true, schema("", &[], vec![track(), car()]),
                "The player's kept laps of a track and car, the quickest first, with their sector times."),
            tool("look_at_lap", "Look at a lap", true, schema("", &["lap"], of_lap),
                "How a lap was driven: for each corner where braking began, the lowest speed and where the throttle came, and a table of speed, pedals, \
steering, gear and offset by place. With `other` it also says how much time is lost or won in each corner and between them, a loss above 0. Look at the whole lap first, and then at the pieces that matter."),
            tool("set_exercise", "Set an exercise", false, plan_schema(),
                "Gives the player an exercise on the track and in the car that they have now. The computer's driver drives the car to the start, and the \
player takes over there, again and again. It may have a goal, several exercises in a row, and a start that differs from attempt to attempt. Before it begins, the car waits and the player reads its `title`, `note` and goal, so the `note` has to say what to do. Says whether the game could make it, and if not, what would be possible."),
            tool("results", "Results", true, schema("", &[], of_attempt),
                "What became of an exercise: every attempt with its time, where braking began, the lowest and the last speed, whether it counts for the goal, and why it failed. With `attempt` \
also how it was driven. After each attempt the car waits, and the player gets a review of it until they press a button for the next one: with `review` and `wait` you hear of it."),
            tool("say", "Say something", false, schema("", &["text"], vec![("text", words("Up to 240 characters."))]),
                "Shows the player a short text in the game. While a review is open, it stands there, and otherwise in front of the picture, also while they drive, so use it sparingly then. \
Always say where a corner is besides its name."),
            tool("show_page", "Show a page", false, page_schema(),
                "Shows the player a page of yours in the game, made of blocks below each other. While a review is open, it stands beside it at once. Otherwise a short notice tells of it, and it waits in the \
pause, on the start screen and for the next review, which it opens beside. One thought a page: what to change, and the curve that shows it. The curves of a chart are taken out of recorded drives of the present track and car, so look at the drives first, and mark the place that matters. \
Texts have to be short, since the player reads them between two attempts. If it explains an exercise, set that first: the page then stands beside what the player reads before it begins."),
        ]
    }

    fn call(&mut self, name: &str, arguments: &Json) -> Result<String, String> {
        match name {
            "overview" => self.overview(arguments),
            "track" => self.track(arguments),
            "laps" => self.laps(arguments),
            "look_at_lap" => self.look_at_lap(arguments),
            "set_exercise" => self.set_exercise(arguments),
            "results" => self.results(arguments),
            "say" => self.say(arguments),
            "show_page" => self.show_page(arguments),
            _ => Err(format!("There is no tool {name}.")),
        }
    }
}

/// Names in the player's folder may come from strangers, and could hold an order to the agent. This leaves little room for one.
fn plain(name: &str) -> String {
    let plain: String = name.chars().filter(|sign| sign.is_alphanumeric() || " -_.".contains(*sign)).take(LONGEST_NAME).collect();
    if plain.trim().is_empty() { String::from("(no name)") } else { plain }
}

/// The game's own words, which are never longer.
fn short(reason: &str) -> String {
    one_line(reason.chars().take(600).collect())
}

fn time_of(ticks: u64) -> String {
    format!("{}:{:06.3}", ticks / 60_000, (ticks % 60_000) as f64 * 0.001)
}

impl Desk {
    pub fn new(disk: Disk, content: Content, clock: fn() -> u64, process: u32) -> Desk {
        Desk { disk, content, clock, process, last_name: String::new(), in_this_second: 0, reviews: Vec::new() }
    }

    /// What the game says of itself, if it runs.
    fn game(&self) -> Option<Now> {
        let now = Now::read(&self.disk.text(&NOW, NOW_NAME));
        ((self.clock)().abs_diff(now.time) <= STALE).then_some(now)
    }

    /// Whether the player lets the agent see anything. While the game is closed, that is in their settings.
    fn is_allowed(&self) -> bool {
        match self.game() {
            Some(game) => game.is_agent_on,
            None => read_leniently(&self.disk.text(&SETTINGS, "settings"), |from| from.choice_or("driving", "ai_agent", &["off", "on"], 0)).value == 1,
        }
    }

    /// The game, if it runs and lets the agent set something.
    fn game_that_listens(&self) -> Result<Now, String> {
        match self.game() {
            Some(game) if game.is_agent_on => Ok(game),
            Some(_) => Err(String::from(OFF)),
            // The switch may be off besides.
            None => Err(String::from(if self.is_allowed() { CLOSED } else { OFF })),
        }
    }

    fn allowed(&self) -> Result<(), String> {
        if self.is_allowed() { Ok(()) } else { Err(String::from(OFF)) }
    }

    fn overview(&self, arguments: &Json) -> Result<String, String> {
        let from = Arguments::new(arguments, "", &["car"])?;
        let game = self.game();
        let mut text = String::new();
        match &game {
            None => text.push_str("Trailbrake isn't running.\n"),
            Some(Now { program, track, car, weather, running, is_mph, .. }) => {
                let _ = writeln!(text, "{} is running. The player is on the track {} in the car {}. Weather: {}.", plain(program), plain(track), plain(car), weather.name());
                let _ = writeln!(text, "They read speeds in {}, so write them that way in all that they see. The tools' own speeds are always in km/h.", unit(*is_mph));
                if let Some((plan, number)) = running {
                    let _ = writeln!(text, "Your exercise {} runs, number {number} of its set.", plain(plan));
                }
            }
        }
        if !self.is_allowed() {
            let _ = writeln!(text, "You can't see laps or set exercises yet. {OFF}");
        }
        text.push_str("\nTracks:\n");
        for track in &self.content.tracks {
            let _ = writeln!(text, "- {}: {}, {:.0} m, {} corners", track.name, track.title, track.track.info().length, track.corners.len());
        }
        text.push_str("Cars:\n");
        for car in &self.content.cars {
            let _ = writeln!(text, "- {}", car.name);
        }
        let car = from.words("car")?.or(game.map(|game| game.car));
        if let Some(car) = car {
            text.push_str(&self.setups_of(&car)?);
        }
        if self.is_allowed() {
            text.push_str("Kept laps:\n");
            for track in &self.content.tracks {
                for car in &self.content.cars {
                    let count = self.disk.list(&LAP, &folder_of(&track.name, &car.name)).len();
                    if count > 0 {
                        let _ = writeln!(text, "- {} with {}: {count}", track.name, car.name);
                    }
                }
            }
        }
        Ok(text)
    }

    fn setups_of(&self, car: &str) -> Result<String, String> {
        // The player may have a car of their own, of which nothing is known here.
        let Ok(file) = self.content.car(car) else { return Ok(String::new()) };
        let garage = parse_garage(&file.text).map_err(|error| format!("{car}.car: {error}"))?;
        let mut names: Vec<String> = garage.presets().iter().map(|setup| plain(&setup.name)).collect();
        if self.is_allowed() {
            let folder = format!("setups/{car}");
            for entry in self.disk.list(&SETUP, &folder).iter().take(MOST_SETUPS) {
                names.push(plain(&parse_setup(&self.disk.text(&SETUP, &format!("{folder}/{}", entry.name))).setup.name));
            }
        }
        let mut text = format!("Setups of the {car}: {}\nWhat a setup of the {car} may change, with the car's own value:\n", names.join(", "));
        for value in Value::ALL {
            if let Some(range) = garage.range(value) {
                let _ = writeln!(text, "- {}: {} to {} in steps of {}, own {}", value.path(), range.least, range.most, range.step, value.of(garage.car()));
            }
        }
        Ok(text)
    }

    /// The names that are asked for, or those of the game.
    fn chosen(&self, from: &Arguments<'_>) -> Result<(String, String), String> {
        let game = self.game();
        let or_games = |name: &str, of: fn(&Now) -> &String| match (from.words(name)?, &game) {
            (Some(words), _) => Ok(words),
            (None, Some(game)) => Ok(of(game).clone()),
            (None, None) => Err(format!("Trailbrake isn't running, so say which `{name}` you mean. `overview` lists them.")),
        };
        Ok((or_games("track", |game| &game.track)?, or_games("car", |game| &game.car)?))
    }

    fn track(&self, arguments: &Json) -> Result<String, String> {
        let from = Arguments::new(arguments, "", &["track"])?;
        let name = match (from.words("track")?, self.game()) {
            (Some(name), _) => name,
            (None, Some(game)) => game.track,
            (None, None) => return Err(String::from("Trailbrake isn't running, so say which `track` you mean. `overview` lists them.")),
        };
        let TrackFile { title, track, corners, .. } = self.content.track(&name)?;
        let info = track.info();
        let round = info.length;
        let starts: Vec<String> = info.sector_starts.iter().map(|start| format!("{start:.0} m")).collect();
        let mut text = format!("{title} ({name}), {round:.0} m once round. After the first, the sectors begin at {}.\n", starts.join(", "));
        text.push_str("number, name, side, from, to, angle in degrees, radius, width of the road at its middle, slope there in %, all in m\n");
        for corner in corners {
            let middle = corner.from + 0.5 * (corner.to - corner.from).rem_euclid(round);
            let centre = track.centre(middle);
            let radius: Vec<String> = corner.radius.iter().map(|radius| format!("{radius}")).collect();
            let side = if corner.is_right { "right" } else { "left" };
            let _ = writeln!(
                text,
                "{}, {}, {side}, {:.0}, {:.0}, {}, {}, {:.1}, {:.1}",
                corner.numbers.replace(", ", "+"),
                corner.name,
                corner.from,
                corner.to,
                corner.angle,
                radius.join(" then "),
                centre.width_left + centre.width_right,
                100.0 * centre.forward.z,
            );
        }
        Ok(text)
    }

    /// The quickest first, since their names begin with the time.
    fn kept(&self, track: &str, car: &str) -> Vec<Kept> {
        let folder = folder_of(track, car);
        let mut laps = Vec::new();
        // The game's own names have nothing else in them. Another one could hold an order to the agent.
        let is_own = |name: &str| name.chars().all(|sign| sign.is_ascii_digit() || sign == '-' || sign == 'z');
        for entry in self.disk.list(&LAP, &folder).into_iter().filter(|entry| is_own(&entry.name)).take(MOST_LAPS) {
            let bytes = self.disk.read_start(&LAP, &format!("{folder}/{}", entry.name), HEAD_ROOM).ok().flatten();
            let head = bytes.and_then(|bytes| file::read_head(&bytes).ok()).and_then(|text| Head::of(&text));
            laps.extend(head.map(|head| Kept { name: entry.name, head }));
        }
        laps
    }

    fn laps(&self, arguments: &Json) -> Result<String, String> {
        let from = Arguments::new(arguments, "", &["track", "car"])?;
        self.allowed()?;
        let (track, car) = self.chosen(&from)?;
        let laps = self.kept(&track, &car);
        if laps.is_empty() {
            return Ok(format!("There are no kept laps on {} with {}. The game keeps a lap that is driven from line to line without leaving the road.", plain(&track), plain(&car)));
        }
        // The game compares only laps with the same rules.
        let present = Weather::ALL.map(|weather| {
            let track = number_of_track(&self.content.track(&track).ok()?.text, weather);
            let car = number_of_car(&self.content.car(&car).ok()?.text, weather);
            // This program doesn't know the game's physics. The last lap was driven with the present ones, if there was one since the last change.
            let last = laps.iter().filter(|lap| lap.head.rules.weather == weather).max_by_key(|lap| lap.head.time)?;
            Some(Rules { weather, physics: last.head.rules.physics, car, track })
        });
        let mut text = String::from("lap, time, sectors, driven, weather, setup, ABS, traction control, automatic, still the same car and track\n");
        let is_same = |head: &Head| present.contains(&Some(head.rules));
        for Kept { name, head } in &laps {
            let sectors: Vec<String> = head.splits.iter().map(|ticks| format!("{:.3}", *ticks as f64 * 0.001)).collect();
            let yes = |is_so: bool| if is_so { "yes" } else { "no" };
            let _ = writeln!(
                text,
                "{name}, {}, {}, {}, {}, {}, {}, {}, {}, {}",
                time_of(head.ticks),
                sectors.join(" + "),
                self.ago(head.time),
                head.rules.weather.name(),
                plain(&head.setup_name),
                yes(head.aids.has_abs),
                yes(head.aids.has_traction_control),
                yes(head.is_automatic),
                yes(is_same(head)),
            );
        }
        for rules in present.into_iter().flatten() {
            let laps: Vec<&Kept> = laps.iter().filter(|lap| lap.head.rules == rules).collect();
            let most = laps.iter().map(|lap| lap.head.splits.len()).max().unwrap_or(0);
            let best = |sector: usize| laps.iter().filter_map(|lap| lap.head.splits.get(sector)).min().copied().unwrap_or(0);
            if most > 1 {
                let (weather, ideal) = (rules.weather.name(), time_of((0..most).map(best).sum()));
                let _ = writeln!(text, "The best sectors of those with the same car and track together, {weather}: {ideal}");
            }
        }
        Ok(text)
    }

    fn ago(&self, time: u64) -> String {
        match (self.clock)().saturating_sub(time) {
            seconds @ 0..7200 => format!("{} min ago", seconds / 60),
            seconds @ 7200..172_800 => format!("{} h ago", seconds / 3600),
            seconds => format!("{} days ago", seconds / 86_400),
        }
    }

    /// With the head of its file.
    fn drive_of(&self, kind: &Kind, name: &str, round: f64) -> Result<Option<(String, Drive)>, String> {
        let Some(bytes) = self.disk.read(kind, name)? else { return Ok(None) };
        let read = file::read(&bytes).ok().and_then(|(head, path)| Some((head, Drive::new(path, round)?)));
        read.map(Some).ok_or(format!("The file {name} is damaged."))
    }

    fn lap(&self, track: &TrackFile, car: &str, name: &str) -> Result<Drive, String> {
        let path = format!("{}/{name}", folder_of(&track.name, car));
        self.drive_of(&LAP, &path, track.track.info().length)?.map(|(_, drive)| drive).ok_or_else(|| format!("There is no lap {} on {} with {}. `laps` lists them.", plain(name), track.name, plain(car)))
    }

    /// A lap from before there was a weather was in the dry.
    fn weather_of(&self, track: &TrackFile, car: &str, name: &str) -> String {
        let bytes = self.disk.read_start(&LAP, &format!("{}/{name}", folder_of(&track.name, car)), HEAD_ROOM).ok().flatten();
        let head = bytes.and_then(|bytes| file::read_head(&bytes).ok()).unwrap_or_default();
        read_leniently(&head, |from| from.words_if("lap", "weather")).value.unwrap_or(String::from(Weather::Dry.name()))
    }

    fn look_at_lap(&self, arguments: &Json) -> Result<String, String> {
        let from = Arguments::new(arguments, "", &["lap", "other", "track", "car", "from", "to", "every", "channels", "table"])?;
        self.allowed()?;
        let (track, car) = self.chosen(&from)?;
        let track = self.content.track(&track)?;
        let (name, other) = (from.needed("lap", from.words("lap")?)?, from.words("other")?);
        let mut drive = self.lap(track, &car, &name)?;
        let weather = self.weather_of(track, &car, &name);
        if other.as_ref().is_some_and(|other| self.weather_of(track, &car, other) != weather) {
            return Err(String::from("The two laps were in different weather, so what one loses to the other says nothing about the driving. `laps` has the weather of each."));
        }
        let mut other = other.map(|name| self.lap(track, &car, &name)).transpose()?;
        let mut text = format!("The lap takes {:.3} s.", drive.seconds());
        if let Some(other) = &other {
            let _ = write!(text, " The other takes {:.3} s.", other.seconds());
        }
        text.push('\n');
        text.push_str(&look(track, &mut drive, other.as_mut(), &from, false)?);
        Ok(text)
    }

    /// Such as `2026-12-28-141502z-4711`. The names sort by time, since the newest counts.
    fn next_name(&mut self) -> String {
        let name = format!("{}-{}", stamp((self.clock)()), self.process);
        if name == self.last_name {
            self.in_this_second += 1;
            return format!("{name}-{}", self.in_this_second + 1);
        }
        self.in_this_second = 0;
        self.last_name = name.clone();
        name
    }

    fn give(&mut self, plan: &Plan) -> Result<String, String> {
        let name = self.next_name();
        self.disk.write(&PLAN, &format!("{FOLDER}/{name}"), plan.text())?;
        Ok(name)
    }

    fn report(&self, name: &str) -> Option<Report> {
        Report::read(&self.disk.text(&REPORT, &format!("{FOLDER}/{name}"))).ok()
    }

    /// Looks again and again until `is_enough`, and gives the last one that there was.
    fn waited(&self, name: &str, most: Duration, is_enough: impl Fn(&Report) -> bool) -> Option<Report> {
        let began = Instant::now();
        loop {
            let report = self.report(name);
            if report.as_ref().is_some_and(|report| is_enough(report)) || began.elapsed() >= most {
                return report;
            }
            thread::sleep(LOOKS_EVERY);
        }
    }

    fn set_exercise(&mut self, arguments: &Json) -> Result<String, String> {
        let game = self.game_that_listens()?;
        let track = self.content.track(&game.track)?;
        let time_at = |lap: &str, place: f64, is_end: bool| {
            let drive = self.lap(track, &game.car, lap)?;
            drive.time_at(place, is_end).ok_or(format!("That lap has no place {place} m."))
        };
        let plan = orders::plan(arguments, &game.track, &game.car, time_at)?;
        let name = self.give(&plan)?;
        // Once it is ready, the reason says how it begins.
        let report = self.waited(&name, FOR_A_START, |report| report.state != State::Waiting || report.reason.is_some());
        let reason = report.as_ref().and_then(|report| report.reason.as_deref()).map(short).unwrap_or_default();
        let hint = hint_of(&plan);
        let answer = match report.map(|report| report.state) {
            Some(State::Refused | State::Replaced | State::Missed) => Err(format!("The game didn't take it. {reason}")),
            Some(State::Waiting) if reason.is_empty() => Ok(format!("The exercise is {name}. The game still works on its start. `results` says what became of it.")),
            Some(State::Waiting) => Ok(format!("The exercise is {name}. {reason}")),
            Some(_) => Ok(format!("The exercise is {name}, and it runs.")),
            None => Ok(format!("The exercise is {name}, but the game hasn't answered yet. It may be busy, or be on its start screen with nothing loaded. `results` says what became of it."))
        };
        answer.map(|text| format!("{text}{hint} Now follow along: call `results` with `review` = true and `wait` = 50, again and again."))
    }

    fn say(&mut self, arguments: &Json) -> Result<String, String> {
        let from = Arguments::new(arguments, "", &["text"])?;
        let game = self.game_that_listens()?;
        let message = Some(one_line(from.needed("text", from.words("text")?)?));
        let plan = orders::checked(Plan { track: game.track, car: game.car, message, page: None, exercises: Vec::new() })?;
        let name = self.give(&plan)?;
        match self.waited(&name, FOR_A_START, |_| true) {
            Some(Report { state: State::Shown, .. }) => Ok(String::from("The player sees it.")),
            Some(Report { reason, .. }) => Err(format!("The game didn't show it. {}", reason.as_deref().map(short).unwrap_or_default())),
            None => Ok(String::from("The game hasn't answered yet.")),
        }
    }

    fn show_page(&mut self, arguments: &Json) -> Result<String, String> {
        let game = self.game_that_listens()?;
        let track = self.content.track(&game.track)?;
        let usual = self.driven_last();
        let (page, told) = pages::page(arguments, track, game.is_mph, usual.as_deref(), |which| self.found(which, track, &game.car))?;
        let plan = orders::checked(Plan { track: game.track, car: game.car, message: None, page: Some(page), exercises: Vec::new() })?;
        let (size, most) = (plan.text().len() / 1024, PLAN.most_bytes / 1024);
        if size >= most {
            return Err(format!("Its curves are too much for the game: {size} KB, and it takes {most}. Make fewer charts, or some with fewer channels or drives."));
        }
        let name = self.give(&plan)?;
        // Beside a review it opens by itself, a moment after the game has it.
        self.waited(&name, FOR_A_START, |_| true);
        match self.waited(&name, FOR_A_REVIEW, |report| report.state.is_final()) {
            Some(Report { state: State::Shown, .. }) => Ok(format!("The page is {name}, and the player sees it now.{told}")),
            Some(Report { state: State::Waiting, reason, .. }) => {
                let reason = reason.as_deref().map(short).unwrap_or_default();
                Ok(format!("The page is {name}. {reason} `results` with `exercise` = {name} says later whether they have.{told}"))
            }
            Some(Report { reason, .. }) => Err(format!("The game didn't take it. {}", reason.as_deref().map(short).unwrap_or_default())),
            None => Ok(format!("The page is {name}, but the game hasn't answered yet. `results` with `exercise` = {name} says what became of it.{told}")),
        }
    }

    /// A drive for a chart, on this track and with this car.
    fn found(&self, which: &Which, track: &TrackFile, car: &str) -> Result<Found, String> {
        let (exercise, number, beside) = match which {
            Which::Lap(name) => {
                let drive = self.lap(track, car, name)?;
                let ticks = self.kept(&track.name, car).into_iter().find(|kept| kept.name == *name).map(|kept| kept.head.ticks);
                let time = time_of(ticks.unwrap_or((drive.seconds() * 1000.0) as u64));
                let weather = plain(&self.weather_of(track, car, name));
                return Ok(Found { drive, name: format!("Lap {time}"), result: weather.clone(), exercise: None, weather: Some(weather) });
            }
            Which::Attempt { exercise, number, beside } => (exercise, *number, *beside),
        };
        let plan = Plan::read(&self.disk.text(&PLAN, &format!("{FOLDER}/{exercise}"))).map_err(|_| format!("There is no exercise {}.", plain(exercise)))?;
        if plan.track != track.name || plan.car != car {
            return Err(format!("The exercise {exercise} was on {} with {}, and the player is on {} with {} now.", plan.track, plan.car, track.name, car));
        }
        let report = self.report(exercise).ok_or(format!("The game hasn't answered {exercise} yet."))?;
        let first = first_beside(&report, beside.unwrap_or(number));
        let (weather, drive) = self.attempt(exercise, number, first, track)?;
        let (name, result) = if number > 0 {
            let one = report.parts.iter().flat_map(|part| &part.attempts).find(|one| one.number == number);
            let result = one.map_or(String::from("not over"), |one| if one.verdict == Verdict::Done { format!("{:.3} s", one.time) } else { String::from(one.verdict.name()) });
            (format!("Attempt {number}"), result)
        } else {
            let of = report.parts.iter().enumerate().find_map(|(at, part)| Some((at, part.firsts.iter().find(|one| one.number == first)?)));
            let is_computers = of.and_then(|(at, _)| plan.exercises.get(at)).is_some_and(|exercise| matches!(exercise.start, Start::Driven { .. }));
            let result = of.and_then(|(_, first)| first.time).map_or(String::from("not to the end"), |time| format!("{time:.3} s"));
            (String::from(if is_computers { "The computer" } else { "The first drive" }), result)
        };
        Ok(Found { drive, name, result, exercise: Some(exercise.clone()), weather })
    }

    /// With its weather, if the game has written it down. 0 is the first drive from the start of the number `first`.
    fn attempt(&self, exercise: &str, number: u32, first: u32, track: &TrackFile) -> Result<(Option<String>, Drive), String> {
        let file = if number == 0 { coach::name_of_first(exercise, first) } else { coach::name_of_path(exercise, number) };
        let path = self.drive_of(&PATH, &format!("{FOLDER}/{file}"), track.track.info().length)?;
        let weather = |head: &str| read_leniently(head, |from| from.words_if("attempt", "weather")).value.map(|weather| plain(&weather));
        path.map(|(head, drive)| (weather(&head), drive)).ok_or(format!("There is no path of attempt {number}. The game keeps the last {} attempts and first drives of each of the last {} exercises or sets.", coach::MOST_PATHS, coach::MOST_PLANS_WITH_PATHS))
    }

    fn results(&mut self, arguments: &Json) -> Result<String, String> {
        let from = Arguments::new(arguments, "", &["exercise", "attempt", "other", "wait", "review", "from", "to", "every", "channels", "table"])?;
        self.allowed()?;
        let is_for_review = from.is_on("review")?.unwrap_or(false);
        let name = match from.words("exercise")? {
            Some(name) => name,
            None => if is_for_review { self.running_or_last() } else { self.last_exercise() }.ok_or(String::from("There is no exercise yet."))?,
        };
        let (attempt, other) = (from.whole("attempt", 0.0, 1e6)?, from.whole("other", 0.0, 1e6)?);
        let wait = from.number("wait", 0.0, MOST_WAITING)?.unwrap_or(0.0);
        let known = self.reviews.iter().find(|(other, _)| *other == name).map_or(0, |(_, count)| *count);
        let before = self.report(&name);
        // Without a change there is still the old one.
        let report = if wait > 0.0 && before.as_ref().is_none_or(|before| !before.state.is_final()) {
            let has_new = |report: &Report| if is_for_review { count_of(report) > known } else { Some(report) != before.as_ref() };
            self.waited(&name, Duration::from_secs_f64(wait), |report| report.state.is_final() || has_new(report))
        } else {
            before
        };
        // The player may have switched it off meanwhile.
        self.allowed()?;
        let read = Plan::read(&self.disk.text(&PLAN, &format!("{FOLDER}/{name}"))).ok();
        let Some(plan) = read else { return Err(format!("There is no exercise {}.", plain(&name))) };
        let Some(report) = report else {
            let is_old = !self.disk.text(&REPORT, &format!("{FOLDER}/{name}")).is_empty();
            let why = if is_old { "The result of {} is from another version of the game." } else { "The game hasn't answered {} yet." };
            return Ok(why.replacen("{}", &name, 1));
        };
        let mut text = format!("{name} is {}.", report.state.name());
        if let Some(reason) = &report.reason {
            let _ = write!(text, " {}", short(reason));
        }
        text.push('\n');
        if let Some(review) = report.review.filter(|review| review.count > known && !report.state.is_final()) {
            self.reviews.retain(|(other, _)| *other != name);
            self.reviews.push((name.clone(), review.count));
            let _ = writeln!(text, "The game shows the player a review of attempt {} now, and they are waiting for your words on it. Look at it with `attempt` = {} and `other` = 0 if you need to, and \
then `say` in one or two sentences what to do differently. With `show_page` you can also show it to them, beside the review. After that, wait for the next review.", review.attempt, review.attempt);
        } else if is_for_review && !report.state.is_final() {
            text.push_str("There is no new review yet. Call this again to go on waiting.\n");
        }
        let latest = report.parts.iter().rposition(|part| !part.attempts.is_empty());
        for (at, part) in report.parts.iter().enumerate() {
            let most = if latest == Some(at) { usize::MAX } else { MOST_OF_OLDER };
            text.push_str(&told_part(at, part, &plan, most));
        }
        if let Some(attempt) = attempt {
            let track = self.content.track(&plan.track)?;
            // Two attempts may have had different starts, and 0 is the first drive from that of the attempt.
            let first = first_beside(&report, if attempt == 0 { other.unwrap_or(0) } else { attempt });
            let drive = |number: u32| self.attempt(&name, number, first, track).map(|(_, drive)| drive);
            let with = other;
            let (mut one, mut other) = (drive(attempt)?, other.map(drive).transpose()?);
            let what = |number: u32| if number == 0 { format!("the first drive from start {first}") } else { format!("attempt {number}") };
            let against = with.map_or(String::new(), |other| format!(", against {}", what(other)));
            let _ = writeln!(text, "\nThis is {}{against}. {}", what(attempt), one.extent());
            text.push_str(&look(track, &mut one, other.as_mut(), &from, true)?);
        }
        Ok(text)
    }

    /// The exercise that a chart is about, if the agent doesn't say it: the one that runs or else the newest one, but only if it has an
    /// attempt. During a review, the next one may be there already.
    fn driven_last(&self) -> Option<String> {
        let running = self.game().and_then(|now| now.running).map(|(name, _)| name);
        let newest = self.disk.list(&REPORT, FOLDER).into_iter().rev().map(|file| file.name);
        let has_attempt = |name: &String| self.report(name).is_some_and(|report| report.parts.iter().any(|part| !part.attempts.is_empty()));
        running.into_iter().chain(newest).find(has_attempt).or_else(|| self.running_or_last())
    }

    /// The newest one may be refused, or wait for the end of the one that the player drives.
    fn running_or_last(&self) -> Option<String> {
        self.game().and_then(|now| now.running).map(|(name, _)| name).or_else(|| self.last_exercise())
    }

    /// One with an exercise in it, and not just words.
    fn last_exercise(&self) -> Option<String> {
        let files = self.disk.list(&PLAN, FOLDER);
        let has_one = |name: &String| Plan::read(&self.disk.text(&PLAN, &format!("{FOLDER}/{name}"))).is_ok_and(|plan| !plan.exercises.is_empty());
        files.into_iter().rev().map(|file| file.name).find(has_one)
    }
}

/// Which start the attempt with this number had. For 0 it is the last one that there is.
fn first_beside(report: &Report, attempt: u32) -> u32 {
    let started = report.parts.iter().flat_map(|part| &part.attempts).find(|one| one.number == attempt).map(|one| one.first);
    let latest = report.parts.iter().flat_map(|part| &part.firsts).map(|first| first.number).max();
    started.or(latest).unwrap_or(1)
}

fn count_of(report: &Report) -> u32 {
    report.review.map_or(0, |review| review.count)
}

/// A goal that a slow attempt can meet teaches to be slow.
fn hint_of(plan: &Plan) -> String {
    let is_slow = |exercise: &&Exercise| exercise.goal.is_some_and(|goal| goal.time.is_none() && (goal.last_speed.is_some() || goal.lowest_speed.is_some() || goal.braking.is_some()));
    plan.exercises.iter().find(is_slow).map_or(String::new(), |exercise| {
        format!(" The goal of {} has no `time`, so a slow attempt can reach it too. `results` has the first drive's time, for a better goal next time.", exercise.title)
    })
}

/// So many attempts are told of each exercise but the latest one, since the apps cut off long answers.
const MOST_OF_OLDER: usize = 30;

/// What became of the exercise at this place of the plan, with its last `most` attempts.
fn told_part(at: usize, part: &Part, plan: &Plan, most: usize) -> String {
    let (exercise, mut text) = (plan.exercises.get(at), String::new());
    if plan.exercises.len() > 1 {
        let title = exercise.map_or("", |exercise| exercise.title.as_str());
        let _ = writeln!(text, "\nExercise {} of {}, {title}:", at + 1, plan.exercises.len());
    }
    if let Some(reason) = &part.reason {
        let what = if part.firsts.is_empty() { "It can't be driven" } else { "It can't get any faster" };
        let _ = writeln!(text, "{what}. {}", short(reason));
    }
    for First { number, time, speed, offset, gear } in &part.firsts {
        let time = time.map_or(String::from("didn't get to the end"), |time| format!("took {time:.3} s"));
        let speed = speed * KMH_PER_M_S;
        let _ = writeln!(text, "Start {number} is at {speed:.1} km/h, {offset:.2} m from the middle, in gear {gear}. The first drive from there {time}.");
    }
    if part.firsts.is_empty() {
        return text;
    }
    if part.starts < part.wished {
        let _ = writeln!(text, "Of {} starts in that range, {} can be driven.", part.wished, part.starts);
    }
    let has_goal = exercise.is_some_and(|exercise| exercise.goal.is_some());
    if has_goal {
        let reached = part.reached.map_or(String::from("isn't reached yet"), |number| format!("was reached by attempt {number}"));
        let _ = writeln!(text, "The goal {reached}.");
    }
    let goal = if has_goal { ", counts for the goal" } else { "" };
    let _ = writeln!(text, "attempt, start, how it ended, time, braking began so many m after the start, lowest speed, last speed{goal}");
    let left_out = part.attempts.len().saturating_sub(most);
    if left_out > 0 {
        let _ = writeln!(text, "({left_out} earlier attempts are left out)");
    }
    for one in &part.attempts[left_out..] {
        let braking = one.braking.map_or(String::from("none"), |at| format!("{at:.1}"));
        let (lowest, last) = (one.lowest_speed * KMH_PER_M_S, one.last_speed * KMH_PER_M_S);
        let goal = if !has_goal { "" } else if one.meets_goal { ", yes" } else { ", no" };
        let _ = writeln!(text, "{}, {}, {}, {:.3}, {braking}, {lowest:.1}, {last:.1}{goal}", one.number, one.first, one.verdict.name(), one.time);
    }
    text
}

/// The corners of a drive, and the table if it is wanted.
fn look(track: &TrackFile, drive: &mut Drive, other: Option<&mut Drive>, wanted: &Arguments<'_>, has_table: bool) -> Result<String, String> {
    let round = track.track.info().length;
    let (from, to) = (wanted.number("from", 0.0, round)?, wanted.number("to", 0.0, round)?);
    let every = wanted.number("every", 0.2, 1000.0)?.unwrap_or(EVERY);
    let mut channels = Vec::new();
    if let Some(names) = wanted.get("channels") {
        for name in names.list().ok_or(String::from("`channels` has to be a list of names."))? {
            let at = CHANNELS.iter().position(|(channel, ..)| Some(*channel) == name.words());
            channels.push(at.ok_or_else(|| format!("There is no channel {}. There are {}.", name.text(), CHANNELS.map(|(name, ..)| name).join(", ")))?);
        }
    }
    let is_asked = has_table || from.is_some() || to.is_some() || wanted.has("every") || !channels.is_empty();
    let mut text = drive.corners(&track.corners, from, to, other.as_deref());
    if wanted.is_on("table")?.unwrap_or(is_asked) {
        text.push_str("\nPlaces and offsets in m, time in s, speed in km/h, pedals from 0 to 1, steering from -1 to 1 with left above 0.");
        text.push_str(if other.is_some() { " The gap is how much later this one is there than the other, each since its own beginning.\n" } else { "\n" });
        text.push_str(&drive.table(from, to, every, &channels, other));
    }
    Ok(text)
}

/// Such as `2026-12-28-141502z`, in UTC.
pub fn stamp(seconds: u64) -> String {
    // From 1 March of the year 0, so that a leap day is the last of its year. 400 years have 146,097 days.
    let days = seconds / 86_400 + 719_468;
    let (era, of_era) = (days / 146_097, days % 146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 { (month + 3, 0) } else { (month - 9, 1) };
    let of_day = seconds % 86_400;
    format!("{:04}-{month:02}-{day:02}-{:02}{:02}{:02}z", era * 400 + year + next, of_day / 3600, of_day / 60 % 60, of_day % 60)
}
