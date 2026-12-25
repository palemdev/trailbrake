//! Whole races on the real track, against the opponents of `sim/racecraft`.

use std::sync::Arc;

use driver::{Driver, Hands, Limits, Origin, Plan, Style};
use race::{Fate, Finish, Order, Phase, Wish};
use racecraft::{field_of, Circuit, Contest, Tyres};
use replay::{CarFile, FileHash, TrackFile};
use tape::{CircuitFiles, Header, Place, Player, Recorder, Recording};
use tb_types::{Aids, DT};

const TRACK: &str = "content/tracks/falkenbruch.track";
const LINE: &str = "content/tracks/falkenbruch.line";
/// Half an hour in ticks. No race of the checks takes that long.
const TOO_LONG: u64 = 1_800_000;

pub struct Ring {
    pub files: CircuitFiles,
    pub circuit: Circuit,
}

pub fn read(path: &str) -> Result<String, String> {
    // Git may have made the ends of the lines those of Windows.
    std::fs::read_to_string(path).map(|text| text.replace('\r', "")).map_err(|error| format!("{path}: {error}"))
}

impl Ring {
    pub fn real() -> Result<Ring, String> {
        let (track_text, car_text, line) = (read(TRACK)?, read(garage::CAR_FILE)?, read(LINE)?);
        let files = files(&track_text, &car_text, FileHash::of(line.as_bytes()))?;
        let track = track::parse_track(&track_text).map_err(|error| error.to_string())?;
        let car = car_file::parse_car(&car_text).map_err(|error| error.to_string())?;
        let origin = Origin::of(&track_text, &car_text);
        let circuit = Circuit::read(Arc::new(track), &car, &line, &origin).map_err(|error| format!("{LINE}: {error}"))?;
        Ok(Ring { files, circuit })
    }

    /// The people's car.
    pub fn car(&self) -> sim::Car {
        car_file::parse_car(self.files.car.text()).unwrap()
    }
}

pub fn files(track: &str, car: &str, line: FileHash) -> Result<CircuitFiles, String> {
    let car = CarFile::new(car).ok_or("the car's file is too long")?;
    Ok(CircuitFiles { track: TrackFile::new("track", track.as_bytes()), line, car })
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
    let mut contest = Contest::new(&ring.circuit, &start).map_err(|refusal| refusal.to_string())?;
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

pub fn whole(words: &[String]) -> Result<(), String> {
    let number = |i: usize| words.get(i).and_then(|word| word.parse::<u64>().ok()).ok_or("see src/main.rs");
    let ring = Ring::real()?;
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

pub fn play(words: &[String]) -> Result<(), String> {
    let path = words.first().ok_or("see src/main.rs")?;
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let player = play_back(&Ring::real()?, &bytes)?;
    let field = player.contest().field();
    println!("{} ticks, {:?}, {:?}, order {:?}", player.ticks(), player.recording().end(), field.phase(), field.order());
    Ok(())
}

/// Races of one lap with a reckless person. What has to hold whatever happens in them.
pub fn check() -> Result<(), String> {
    let ring = Ring::real()?;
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
