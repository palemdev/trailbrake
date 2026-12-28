//! What the made-up players do: drives of the AI driver with restless hands, or recorded ones.
//!
//! A drive is cut into pieces, and at the start of each piece everybody puts the car where the piece begins. So a car
//! that lost an input is back on its way soon, although nobody steers it there.

use driver::{Course, Driver, Hands, Limits, Origin, Plan, PractisedLine, Station};
use math::clamp;
use replay::{Played, Player, Recording, TrackFile};
use sim::{Car, Observer, State};
use tb_types::{Aids, ControlInput, Weather, DT};
use track::{Centre, Track};

use crate::noise;
use crate::wire::rounded;

/// Of a piece, in ticks.
pub const PIECE: usize = 8000;

pub struct Piece {
    pub start: State,
    pub inputs: Vec<ControlInput>,
}

impl Piece {
    pub fn start_at(&self, tick: u64) -> State {
        State { tick, ..self.start }
    }
}

pub struct World {
    pub car: Car,
    pub track: Track,
    pub track_file: TrackFile,
    course: Course,
    limits: Limits,
    line: PractisedLine,
}

impl World {
    pub fn read() -> Result<World, String> {
        let read = |path: &str| std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"));
        let (car_text, track_text) = (read(garage::CAR_FILE)?, read("content/tracks/falkenbruch.track")?);
        let car = garage::load("@live", &car_text)?;
        let track = track::parse_track(&track_text).map_err(|error| error.to_string())?;
        let limits = Limits::of(&garage::load("", &car_text)?);
        let course = Course::new(track.info().length, |distance| {
            let Centre { position, forward, left, width_left, width_right, .. } = track.centre(distance);
            Station { distance, position, forward, left, width_left, width_right }
        });
        let text = read("content/tracks/falkenbruch.roadster.line")?;
        let line = PractisedLine::read(&text, &Origin::of(&track_text, &car_text), &course, limits.width)
            .map_err(|error| error.to_string())?;
        let track_file = TrackFile::new("falkenbruch.track", &track_text, Weather::Dry);
        Ok(World { car, track, track_file, course, limits, line })
    }

    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// The practised line, moved to the left as far as the track allows.
    pub fn plan(&self, share: f64, shift: f64) -> Plan {
        let moved = |(station, offset): (&Station, &f64)| clamp(offset + shift, 1.25 - station.width_right, station.width_left - 1.25);
        let offsets: Vec<f64> = self.course.stations.iter().zip(&self.line.offsets).map(moved).collect();
        let mut plan = Plan::along(&self.course, &self.limits, &offsets, 1.0);
        for (mark, grip) in plan.marks.iter_mut().zip(&self.line.grips) {
            mark.grip = share * grip;
        }
        plan.pace(&self.limits);
        plan
    }

    pub fn standing(&self, from: f64, shift: f64) -> State {
        let from = from.rem_euclid(self.course.length);
        let centre = self.track.centre(from);
        let near = (from / self.course.length * self.course.stations.len() as f64) as usize;
        let offset = self.line.offsets[near.min(self.line.offsets.len() - 1)] + shift;
        sim::standing(&self.car, &self.track, centre.position + centre.left * offset, centre.forward)
    }
}

/// The AI driver at a share of the grip, from a place along the track. `restless` is for `noise::Hands`.
pub fn driven(world: &World, from: f64, share: f64, restless: f64, pieces: usize, seed: u64) -> Vec<Piece> {
    let World { car, track, course, limits, line, .. } = world;
    let mut wobble = noise::Hands::new(seed, restless);
    let plan = line.plan(course, limits, share);
    let centre = track.centre(from.rem_euclid(course.length));
    let mut state = sim::standing(car, track, centre.position, centre.forward);
    let mut observer = Observer::new(car);
    let mut snapshot = observer.begin(car, track, &state);
    let mut driver = Driver::new(limits, &sim::info(car), Hands::QUICK, DT);
    let mut found = Vec::new();
    // The first seconds only get the car going.
    let warm_up = 6000;
    for tick in 0..warm_up + pieces * PIECE {
        let mut input = driver.drive(&plan, &snapshot);
        input.steering = (input.steering + wobble.next()).clamp(-1.0, 1.0);
        input.aids = Aids::ALL;
        let input = rounded(&input);
        if tick >= warm_up {
            if (tick - warm_up) % PIECE == 0 {
                found.push(Piece { start: state, inputs: Vec::with_capacity(PIECE) });
            }
            found.last_mut().unwrap().inputs.push(input);
        }
        match sim::step(car, track, &mut state, &input) {
            Ok(feedback) => snapshot = observer.after(car, track, &state, &input, &feedback),
            Err(_) => break,
        }
    }
    found.retain(|piece| piece.inputs.len() == PIECE);
    found
}

/// All pieces of a recording in which the car drives.
pub fn recorded(world: &World, path: &str) -> Result<Vec<Piece>, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let recording = Recording::open(bytes).map_err(|error| format!("{path}: {error:?}"))?;
    let mut player = Player::new(recording, world.track_file.hash, world.track.clone()).map_err(|error| format!("{path}: {error:?}"))?;
    let mut found: Vec<Piece> = Vec::new();
    let mut piece = Piece { start: *player.state(), inputs: Vec::new() };
    let mut moved = 0.0;
    while let Some(played) = player.advance() {
        match played {
            Played::Tick(_) => {
                piece.inputs.push(rounded(&player.latest().control));
                moved += player.state().chassis.velocity.length() * DT;
            }
            Played::Jump(_) => piece.inputs.clear(),
        }
        if piece.inputs.is_empty() || piece.inputs.len() == PIECE {
            let done = std::mem::replace(&mut piece, Piece { start: *player.state(), inputs: Vec::new() });
            if !done.inputs.is_empty() && moved > 40.0 {
                found.push(done);
            }
            moved = 0.0;
        }
    }
    Ok(found)
}
