//! Whole races on the real tracks, against the opponents of `sim/racecraft`.

use std::sync::Arc;

use driver::{Driver, Hands, Limits, Origin, Plan, PractisedLine, Style};
use race::{Fate, Finish, Level, Order, Phase, Wish};
use racecraft::{field_of, Circuit, Contest, Start, Tyres};
use replay::{CarFile, FileHash, TrackFile};
use tape::{CircuitFiles, Header, Place, Player, Recorder, Recording};
use tb_types::{Aids, Weather, DT};

/// Half an hour in ticks. No race of the checks takes that long.
const TOO_LONG: u64 = 1_800_000;

pub struct Ring {
    pub files: CircuitFiles,
    pub circuit: Circuit,
    pub marks: Marks,
    /// Whether its races have the rules on, if they come from `contest`.
    pub has_rules: bool,
}

/// Where the trials look at how things stand, in m from the line.
#[derive(Clone, Copy)]
pub struct Marks {
    /// Behind the first bend, when the field has sorted itself out.
    pub first_bend: f64,
    /// Before and after the first bend, before the second one, and after the third.
    pub start: [f64; 4],
    /// Where eight bends end, with room for running wide after them.
    pub exits: [f64; 8],
    /// The middle of the bends in which a street can be blocked, if the track is one.
    pub tight: &'static [f64],
}

impl Marks {
    /// For a made-up track, where nobody asks.
    pub const NONE: Marks = Marks { first_bend: 0.0, start: [0.0; 4], exits: [0.0; 8], tight: &[] };

    /// All follow the corners that are listed at the top of each track's file.
    fn of(track: &str) -> Result<Marks, String> {
        match track {
            "falkenbruch" => Ok(Marks {
                first_bend: 550.0,
                start: [240.0, 494.0, 660.0, 942.0],
                exits: [744.0, 916.0, 2_176.0, 2_536.0, 3_012.0, 3_272.0, 3_608.0, 4_236.0],
                tight: &[],
            }),
            "rabenkamm" => Ok(Marks {
                first_bend: 453.0,
                start: [252.0, 397.0, 442.0, 793.0],
                exits: [397.0, 596.0, 793.0, 1_354.0, 2_387.0, 2_706.0, 3_425.0, 3_706.0],
                tight: &[],
            }),
            // Walls stand beside the road, so nobody can run wide there as the judge's trial wants it.
            "moewenkai" => Ok(Marks {
                first_bend: 225.0,
                start: [170.0, 212.0, 663.0, 930.0],
                exits: [212.0, 791.0, 1_260.0, 1_509.0, 1_859.0, 2_260.0, 2_719.0, 3_064.0],
                // Zollhaus, Kornmarkt and Speicher.
                tight: &[192.0, 1_483.0, 2_240.0],
            }),
            _ => Err(format!("simlab/race/src/whole.rs doesn't know where the first bends of {track} are")),
        }
    }
}

/// What all races of a command have.
pub struct Choice {
    /// Of the car, as in `content/cars`, and with `@TRACK` for another track than the Falkenbruchring.
    pub car: String,
    pub has_rules: bool,
}

impl Choice {
    /// The car and the track.
    fn parts(&self) -> (&str, &str) {
        self.car.split_once('@').unwrap_or((&self.car, "falkenbruch"))
    }
}

pub fn read(path: &str) -> Result<String, String> {
    // Git may have made the ends of the lines those of Windows.
    std::fs::read_to_string(path).map(|text| text.replace('\r', "")).map_err(|error| format!("{path}: {error}"))
}

impl Ring {
    /// `choice.car` is `CAR` or `CAR@TRACK`. All drive this car, on the line that was practised with it there.
    pub fn real(choice: &Choice) -> Result<Ring, String> {
        let (_, place) = choice.parts();
        Ok(Ring { marks: Marks::of(place)?, ..Ring::on(&format!("content/tracks/{place}.track"), choice)? })
    }

    /// With this car on the track of this file, whatever track the choice names. It has the line beside it. Nobody knows its marks.
    pub fn on(path: &str, choice: &Choice) -> Result<Ring, String> {
        let (name, _) = choice.parts();
        let line_path = format!("{}.{name}.line", path.strip_suffix(".track").unwrap_or(path));
        let (track_text, car_text, line) = (read(path)?, read(&format!("content/cars/{name}.car"))?, read(&line_path)?);
        let files = files(&track_text, &car_text, FileHash::of(line.as_bytes()))?;
        let track = track::parse_track(&track_text).map_err(|error| error.to_string())?;
        let car = car_file::parse_car(&car_text).map_err(|error| error.to_string())?;
        let origin = Origin::of(&track_text, &car_text);
        let circuit = Circuit::read(Arc::new(track), &car, &line, &origin).map_err(|error| format!("{line_path}: {error}"))?;
        Ok(Ring { files, circuit, marks: Marks::NONE, has_rules: choice.has_rules })
    }

    /// A race, with the rules on if the ring says so.
    pub fn contest(&self, start: &Start) -> Result<Contest, String> {
        let contest = Contest::new(&self.circuit, start).map_err(|refusal| refusal.to_string())?;
        if self.has_rules { contest.with_rules().map_err(|refusal| refusal.to_string()) } else { Ok(contest) }
    }

    /// The people's car.
    pub fn car(&self) -> sim::Car {
        car_file::parse_car(self.files.car.text()).unwrap()
    }

    /// In m.
    pub fn car_length(&self) -> f64 {
        let body = self.car().body;
        body.nose - body.tail
    }
}

pub fn files(track: &str, car: &str, line: FileHash) -> Result<CircuitFiles, String> {
    let car = CarFile::new(car).ok_or("the car's file is too long")?;
    Ok(CircuitFiles { track: TrackFile::new("track", track, Weather::Dry), line, car })
}

/// A race that is driven, and recorded on the way.
pub struct Driven {
    pub contest: Contest,
    pub bytes: Vec<u8>,
    /// Of the whole race, once a second.
    pub hashes: Vec<u64>,
    /// How often two cars hit each other faster than 0.5 m/s, and the hardest of it in m/s.
    pub blows: u32,
    pub hardest: f64,
    /// How often a car came back onto the road.
    pub returns: u64,
    /// The mean time of a tick and the longest one, with the recording, in s.
    pub times: [f64; 2],
}

/// `person` gives the orders of all people.
pub fn drive(ring: &Ring, header: &Header, mut person: impl FnMut(&Contest) -> Vec<Order>) -> Result<Driven, String> {
    let start = header.start().ok_or("a car can't be read")?;
    let contest = Contest::new(&ring.circuit, &start).and_then(|contest| contest.with_level(header.level));
    let mut contest = contest.map_err(|refusal| refusal.to_string())?;
    let mut recorder = Recorder::new(header);
    let (mut bytes, mut hashes, mut blows, mut hardest) = (Vec::new(), Vec::new(), 0, 0.0_f64);
    let mut times = [0.0_f64; 2];
    while contest.field().phase() != Phase::Ended {
        if contest.field().tick() > TOO_LONG {
            return Err(String::from("the race doesn't end"));
        }
        let orders = person(&contest);
        let began = std::time::Instant::now();
        contest.step(&orders);
        let block = recorder.tick(&orders, &contest);
        let took = began.elapsed().as_secs_f64();
        times = [times[0] + took, times[1].max(took)];
        bytes.extend(block.unwrap_or_default());
        for touch in contest.field().together().touches() {
            blows += (touch.speed > 0.5) as u32;
            hardest = hardest.max(touch.speed);
        }
        if contest.field().tick() % 1000 == 0 {
            hashes.push(contest.hash());
        }
    }
    hashes.push(contest.hash());
    times[0] /= contest.field().tick().max(1) as f64;
    bytes.extend(recorder.finish(&contest));
    let returns = contest.field().runners().iter().map(|runner| runner.snapshot().epoch).sum();
    Ok(Driven { contest, bytes, hashes, blows, hardest, returns, times })
}

/// A recording has to play back to the same race.
pub fn play_back(ring: &Ring, bytes: &[u8]) -> Result<Player, String> {
    let recording = Recording::open(bytes.to_vec()).map_err(|error| error.to_string())?;
    let mut player = Player::new(recording, &ring.files, &ring.circuit).map_err(|error| error.to_string())?;
    while player.advance() {}
    match player.divergence() {
        Some(divergence) => Err(format!("the race came out differently: {divergence:?}")),
        None => Ok(player),
    }
}

/// One person at the back of the grid, and opponents.
pub fn header(ring: &Ring, cars: usize, laps: u32, seed: u64) -> Header {
    let mut places = vec![Place::Person(ring.files.car.clone())];
    places.extend(field_of(70.0, cars.max(1) - 1, seed).iter().map(|share| Place::Driver(*share)));
    Header {
        circuit: ring.files.clone(),
        grid: (0..places.len()).rev().collect(),
        places,
        laps,
        tyres: Tyres::Warm,
        seed,
        level: if ring.has_rules { Level::Warnings } else { Level::Off },
        program: String::from("simlab"),
    }
}

pub fn course_of(track: &track::Track) -> driver::Course {
    driver::Course::new(track.info().length, |distance| {
        let track::Centre { position, forward, left, width_left, width_right, .. } = track.centre(distance);
        driver::Station { distance, position, forward, left, width_left, width_right }
    })
}

/// Drives a calculated line at 0.9 of the grip and looks at nobody, so there is trouble. Whenever it has stood for 5 s,
/// it asks to be put back.
fn reckless(ring: &Ring) -> impl FnMut(&Contest) -> Vec<Order> {
    let car = ring.car();
    let limits = Limits::of(&car);
    let course = course_of(ring.circuit.track());
    let plan = Plan::new(&course, &limits, &Style { grip: 0.9, ..Style::FAST });
    let mut own = Driver::new(&limits, &sim::info(&car), Hands::QUICK, DT);
    let mut stood = 0;
    move |contest| {
        let runner = &contest.field().runners()[0];
        if runner.fate() == Fate::Held || !runner.is_on_road() {
            return vec![Order::NONE];
        }
        let mut input = own.drive(&plan, runner.snapshot());
        input.aids = Aids::ALL;
        stood = if runner.snapshot().body.velocity.length() < 0.5 { stood + 1 } else { 0 };
        let wish = if stood > 5_000 { Wish::PutBack } else { Wish::None };
        if wish == Wish::PutBack {
            stood = 0;
        }
        vec![Order { input, wish }]
    }
}

fn told(driven: &Driven) -> String {
    let field = driven.contest.field();
    let mut rows = String::new();
    for (i, &place) in field.order().iter().enumerate() {
        let runner = &field.runners()[place];
        let name = if place == 0 { String::from("person") } else { format!("car {place}") };
        let what = match runner.fate() {
            Fate::Finished(Finish { ticks, laps, .. }) => format!("{laps} laps in {:.3} s", ticks as f64 * DT),
            fate => format!("{fate:?} at {:.0} m", runner.progress().metres()),
        };
        rows.push_str(&format!("  {:2}  {name:7} {what}\n", i + 1));
    }
    let time = field.time() as f64 * DT;
    rows + &format!(
        "  {time:.1} s, {} blows of up to {:.1} m/s, {} times put back, {} kB; {:.0} us a tick, {:.0} at most",
        driven.blows,
        driven.hardest,
        driven.returns,
        driven.bytes.len() / 1000,
        driven.times[0] * 1e6,
        driven.times[1] * 1e6,
    )
}

pub fn whole(car: &Choice, words: &[String]) -> Result<(), String> {
    let number = |i: usize| words.get(i).and_then(|word| word.parse::<u64>().ok()).ok_or("see src/main.rs");
    let ring = Ring::real(car)?;
    let header = header(&ring, number(0)? as usize, number(1)? as u32, number(2)?);
    let driven = drive(&ring, &header, reckless(&ring))?;
    println!("{}", told(&driven));
    let player = play_back(&ring, &driven.bytes)?;
    println!("  played back, with {} hashes the same", player.ticks() / 1000 + 1);
    match words.get(3) {
        Some(path) => std::fs::write(path, &driven.bytes).map_err(|error| format!("{path}: {error}")),
        None => Ok(()),
    }
}

pub fn play(car: &Choice, words: &[String]) -> Result<(), String> {
    let path = words.first().ok_or("see src/main.rs")?;
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    // The track comes last, with a seat and the times or without them.
    let explains = words.len() >= 4;
    let ring = match words.get(if explains { 4 } else { 1 }) {
        Some(track) => Ring::on(track, car)?,
        None => Ring::real(car)?,
    };
    if explains {
        return explain(&ring, bytes, &words[1..4]);
    }
    let player = play_back(&ring, &bytes)?;
    let field = player.contest().field();
    println!("{} ticks, {:?}, {:?}, order {:?}", player.ticks(), player.recording().end(), field.phase(), field.order());
    if let Some(stewards) = field.stewards() {
        println!("with the rules on, and {} rulings", stewards.rulings().len());
    }
    Ok(())
}

/// What an opponent did in a recorded race and why, every 0.1 s, beside the next car ahead of it.
fn explain(ring: &Ring, bytes: Vec<u8>, words: &[String]) -> Result<(), String> {
    let seat: usize = words[0].parse().map_err(|_| "see src/main.rs")?;
    let time = |word: &String| word.parse::<f64>().map(|time| (time / DT) as u64).map_err(|_| "see src/main.rs");
    let (from, to) = (time(&words[1])?, time(&words[2])?);
    let recording = Recording::open(bytes).map_err(|error| error.to_string())?;
    let mut player = Player::new(recording, &ring.files, &ring.circuit).map_err(|error| error.to_string())?;
    while player.advance() {
        let field = player.contest().field();
        if field.time() > to {
            break;
        }
        if field.phase() == Phase::Racing && field.time() >= from && field.time() % 100 == 0 {
            let place = field.order().iter().position(|&other| other == seat).ok_or("there is no such seat")?;
            let ahead = place.checked_sub(1).map(|place| field.order()[place]);
            println!("{}", crate::duel::told(player.contest(), seat, ahead));
        }
    }
    match player.divergence() {
        Some(divergence) => Err(format!("the race came out differently: {divergence:?}")),
        None => Ok(()),
    }
}

/// Writes the calculated line for a track beside it, so that the game can have opponents on a track that nobody practised on.
pub fn line(car: &Choice, words: &[String]) -> Result<(), String> {
    let path = words.first().ok_or("see src/main.rs")?;
    let (name, _) = car.parts();
    let (track_text, car_text) = (read(path)?, read(&format!("content/cars/{name}.car"))?);
    let track = track::parse_track(&track_text).map_err(|error| error.to_string())?;
    let limits = Limits::of(&car_file::parse_car(&car_text).map_err(|error| error.to_string())?);
    let line = PractisedLine::of(&Plan::new(&course_of(&track), &limits, &Style::FAST));
    let line_path = format!("{}.{name}.line", path.strip_suffix(".track").unwrap_or(path));
    std::fs::write(&line_path, line.text(&Origin::of(&track_text, &car_text))).map_err(|error| format!("{line_path}: {error}"))
}

/// Races of one lap with a reckless person. What has to hold whatever happens in them.
pub fn check(car: &Choice) -> Result<(), String> {
    let ring = Ring::real(car)?;
    let (mut blows, mut returns, mut worst) = (0, 0, 0.0_f64);
    // Side by side, since each takes some seconds.
    let results: Vec<Result<Driven, String>> = std::thread::scope(|scope| {
        let ring = &ring;
        let races: Vec<_> = [(12, 1), (12, 2), (5, 3), (2, 4)]
            .map(|(cars, seed)| {
                scope.spawn(move || {
                    let header = header(ring, cars, 1, seed);
                    let driven = drive(ring, &header, reckless(ring))?;
                    play_back(ring, &driven.bytes)?;
                    Ok(driven)
                })
            })
            .into_iter()
            .collect();
        races.into_iter().map(|race| race.join().unwrap_or(Err(String::from("a race panicked")))).collect()
    });
    for driven in results {
        let driven = driven?;
        println!("{}", told(&driven));
        let field = driven.contest.field();
        let laps = |place: usize| match field.runners()[place].fate() {
            Fate::Finished(finish) => Some((finish.laps, finish.ticks)),
            _ => None,
        };
        let finished: Vec<(u32, u64)> = field.order().iter().filter_map(|&place| laps(place)).collect();
        if finished.first().map(|first| first.0) != Some(1) {
            return Err(String::from("nobody has won"));
        }
        if finished.windows(2).any(|pair| pair[0].0 == pair[1].0 && pair[0].1 > pair[1].1) {
            return Err(String::from("the order of the finish is wrong"));
        }
        // The person may crash. The opponents of a race with little trouble have to get round.
        if field.runners().iter().skip(1).any(|runner| runner.fate() == Fate::Out) {
            return Err(String::from("an opponent is out"));
        }
        (blows, returns, worst) = (blows + driven.blows, returns + driven.returns, worst.max(driven.hardest));
    }
    println!("4 races, {blows} blows of up to {worst:.1} m/s, {returns} times put back, all played back to the same hashes");
    Ok(())
}
