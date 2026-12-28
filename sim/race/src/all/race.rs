//! What is fixed for a race, and its tick.

use std::sync::Arc;

use math::vec3;
use sim::{Car, Observer, Presence, State};
use stewards::{Kind, Reference};
use tb_types::{ControlInput, Snapshot, SurfaceKind, TrackPoint};
use track::Track;
use tyre::Tread;

use super::dice::Dice;
use super::field::{Fate, Field, Finish, Phase, Runner};
use super::progress::{Gates, Progress};
use super::rules::{penalty_for, Counted, Judged, Level, BLACK_FLAG};
use super::{Order, Wish, GRID_GAP, MOST_CARS, MOST_LAPS};

/// In ticks, which are ms.
const LEAST_LIGHTS: u64 = 3_000;
const MORE_LIGHTS: u64 = 2_000;
/// From the first person's finish to the end of the race for the other people, and from there to the end for all.
const PATIENCE: u64 = 60_000;
pub(super) const RESULTS_AFTER: u64 = 3_000;

/// A car that takes part.
#[derive(Clone, Debug)]
pub struct Entry {
    pub car: Car,
    /// How its tyres begin.
    pub treads: [Tread; 4],
    /// Whether the race waits for it, as for a person. If it waits for none of them, it waits for all.
    pub is_awaited: bool,
}

/// Why there can't be such a race.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// None at all, or more than `MOST_CARS` places.
    Cars,
    /// The car at this place, or its tyres, aren't valid.
    Car(usize),
    /// None, or more than `MOST_LAPS`.
    Laps,
    /// It doesn't name each place that isn't empty once.
    Grid,
    /// It is too short for so many cars.
    Track,
    /// Its times are none for these cars on this track.
    Reference,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Cars => write!(f, "a race needs 1 to {MOST_CARS} cars"),
            Refusal::Car(place) => write!(f, "car {place} of the race isn't valid"),
            Refusal::Laps => write!(f, "a race has 1 to {MOST_LAPS} laps"),
            Refusal::Grid => write!(f, "the grid has to name each car once"),
            Refusal::Track => write!(f, "the track is too short for so many cars"),
            Refusal::Reference => write!(f, "the reference lap makes no sense"),
        }
    }
}

/// What stays the same for the whole race. A clone shares the track.
#[derive(Clone, Debug)]
pub struct Race {
    pub(super) track: Arc<Track>,
    pub(super) gates: Gates,
    /// One for each place. An empty place has some car too, which nothing looks at.
    pub(super) cars: Vec<Car>,
    entries: Vec<Option<Seat>>,
    laps: u32,
    /// The places from the first car on the grid to the last.
    grid: Vec<usize>,
    /// How long the lights stay on, in ticks.
    lights: u64,
    has_contact: bool,
    level: Level,
    reference: Option<Reference>,
}

#[derive(Clone, Copy, Debug)]
struct Seat {
    treads: [Tread; 4],
    is_awaited: bool,
}

impl Race {
    /// Each of the `entries` is a place, which may be empty. `grid` has the places from the first to the last.
    pub fn new(
        track: Arc<Track>,
        entries: &[Option<Entry>],
        laps: u32,
        grid: &[usize],
        seed: u64,
    ) -> Result<Race, Refusal> {
        let Some(some) = entries.iter().flatten().next() else { return Err(Refusal::Cars) };
        if entries.len() > MOST_CARS {
            return Err(Refusal::Cars);
        }
        for (place, entry) in entries.iter().enumerate() {
            if let Some(Entry { car, treads, .. }) = entry {
                if !car.is_valid() || !treads.iter().all(|tread| tread.is_valid()) {
                    return Err(Refusal::Car(place));
                }
            }
        }
        if laps < 1 || laps > MOST_LAPS {
            return Err(Refusal::Laps);
        }
        for (place, entry) in entries.iter().enumerate() {
            let named = grid.iter().filter(|&&other| other == place).count();
            if named != entry.is_some() as usize {
                return Err(Refusal::Grid);
            }
        }
        if grid.iter().any(|&place| place >= entries.len()) {
            return Err(Refusal::Grid);
        }
        let gates = Gates::new(track.info());
        if !(gates.length >= GRID_GAP * (grid.len() + 2) as f64) {
            return Err(Refusal::Track);
        }
        let any_awaited = entries.iter().flatten().any(|entry| entry.is_awaited);
        Ok(Race {
            track,
            gates,
            cars: entries.iter().map(|entry| entry.as_ref().unwrap_or(some).car.clone()).collect(),
            entries: entries
                .iter()
                .map(|entry| {
                    let entry = entry.as_ref()?;
                    Some(Seat { treads: entry.treads, is_awaited: entry.is_awaited || !any_awaited })
                })
                .collect(),
            laps,
            grid: grid.to_vec(),
            lights: LEAST_LIGHTS + Dice::new(seed).below(MORE_LIGHTS + 1),
            has_contact: true,
            level: Level::Off,
            reference: None,
        })
    }

    /// The same race, in which cars drive through each other and give no tow.
    pub fn without_contact(self) -> Race {
        Race { has_contact: false, ..self }
    }

    /// The same race with a judge, who shows flags and makes cars see-through that nobody should run into.
    pub fn with_rules(self) -> Race {
        Race { level: Level::Warnings, ..self }
    }

    /// The same as `with_rules`, and time gained off the road costs seconds in the result. Too many incident points bring
    /// the black flag.
    pub fn with_penalties(self) -> Race {
        Race { level: Level::Penalties, ..self }
    }

    /// The same race with a judge, who only warns unless the race has penalties already, and who knows how long each car
    /// needs at its best: one kind of car for each place, also for an
    /// empty one, and a time for each of the `pieces` of the lap.
    pub fn with_reference(self, reference: Reference) -> Result<Race, Refusal> {
        if !reference.fits(self.gates.length, self.count()) {
            return Err(Refusal::Reference);
        }
        let level = if self.has_rules() { self.level } else { Level::Warnings };
        Ok(Race { level, reference: Some(reference), ..self })
    }

    /// Of a reference lap.
    pub fn pieces(&self) -> usize {
        stewards::pieces(self.gates.length)
    }

    pub fn has_rules(&self) -> bool {
        self.level != Level::Off
    }

    pub fn level(&self) -> Level {
        self.level
    }

    pub fn track(&self) -> &Track {
        &self.track
    }

    /// How many places there are, the empty ones included.
    pub fn count(&self) -> usize {
        self.entries.len()
    }

    /// `None` if the place is empty.
    pub fn car(&self, place: usize) -> Option<&Car> {
        self.entries.get(place)?.as_ref()?;
        self.cars.get(place)
    }

    pub fn is_awaited(&self, place: usize) -> bool {
        matches!(self.entries.get(place), Some(Some(Seat { is_awaited: true, .. })))
    }

    pub fn laps(&self) -> u32 {
        self.laps
    }

    /// For so many ticks from the first one, all cars are held on the brakes.
    pub fn lights(&self) -> u64 {
        self.lights
    }

    /// The places from the first car on the grid to the last.
    pub fn grid(&self) -> &[usize] {
        &self.grid
    }

    /// All cars on the grid, before the first tick. It has all the memory that the race will need.
    pub fn begin(&self) -> Field {
        let mut runners = Vec::with_capacity(self.count());
        let mut states = Vec::with_capacity(self.count());
        for place in 0..self.count() {
            let row = self.grid.iter().position(|&other| other == place);
            let at = -GRID_GAP * (row.unwrap_or(0) + 1) as f64;
            // Left and right by turns, in the middle of each half.
            let side = if row.unwrap_or(0) % 2 == self.track.pole() { 0.5 } else { -0.5 };
            let state = State { treads: self.treads(place), ..self.standing(place, at, side) };
            let mut observer = Observer::new(&self.cars[place]);
            let snapshot = observer.begin(&self.cars[place], self.track(), &state);
            states.push(state);
            runners.push(Runner {
                fate: if row.is_some() { Fate::Held } else { Fate::Empty },
                is_on_road: row.is_some(),
                progress: Progress::new(at),
                good: at,
                recent_faults: [None; 2],
                penalty: 0,
                snapshot,
                observer,
            });
        }
        let mut field = Field::new(runners, states, &self.grid, self.gates.length);
        // Nobody asks it who drove into whom, so it needn't know how hard the cars brake.
        field.judged = self.has_rules().then(|| Judged::new(self, self.reference.as_ref(), |_| 0.0));
        field.counted = self.has_rules().then(|| Counted::new(self));
        field
    }

    /// All cars in the middle of a race, for trials: each in a state in which it drove elsewhere, and so many m since the
    /// line at the start. The clock begins at 0.
    pub fn begin_moving(&self, cars: &[(State, f64)]) -> Field {
        let mut field = self.begin();
        // Tick 0 for the lights would mean that they are still on.
        (field.tick, field.lights_out) = (1, 1);
        field.enter(Phase::Racing);
        for (place, (state, at)) in cars.iter().enumerate().take(self.count()) {
            let runner = &mut field.runners[place];
            if runner.fate == Fate::Empty {
                continue;
            }
            field.states[place] = State { tick: field.tick, ..state.clone() };
            runner.fate = Fate::Racing;
            runner.progress = Progress::driven(*at, &self.gates);
            runner.good = *at;
            runner.snapshot = runner.observer.begin(&self.cars[place], self.track(), &field.states[place]);
        }
        field.sort();
        field
    }

    fn treads(&self, place: usize) -> [Tread; 4] {
        match &self.entries[place] {
            Some(seat) => seat.treads,
            None => self.cars[place].new_tyres(),
        }
    }

    /// At rest at `at` m since the line, and `side` of the way from the middle of the asphalt to its left edge.
    fn standing(&self, place: usize, at: f64, side: f64) -> State {
        let centre = self.track.centre(at);
        let offset = 0.5 * ((1.0 + side) * centre.width_left - (1.0 - side) * centre.width_right);
        sim::standing(&self.cars[place], self.track(), centre.position + centre.left * offset, centre.forward)
    }

    /// One tick, with an order for each place. A place without one gets `Order::NONE`. After the end it does nothing.
    pub fn step(&self, field: &mut Field, orders: &[Order]) {
        if field.phase == Phase::Ended {
            return;
        }
        if field.phase == Phase::Ready {
            field.enter(Phase::Lights);
        }
        field.tick += 1;
        if let Some(judged) = &mut field.judged {
            judged.prepare(&field.runners);
        }
        if let Some(counted) = &mut field.counted {
            counted.prepare(&field.runners);
        }
        let order = |place: usize| orders.get(place).copied().unwrap_or(Order::NONE);
        for place in 0..self.count() {
            field.take_wish(place, order(place).wish);
        }
        self.drive(field, &order);
        self.see(field);
        self.count_laps(field);
        self.judge(field, &order);
        self.count_points(field, &order);
        if matches!(field.phase, Phase::Racing | Phase::Over) {
            self.put_one_back(field, &order);
        }
        self.change_phase(field);
        field.sort();
    }

    /// The step of all cars that are on the road.
    fn drive(&self, field: &mut Field, order: &impl Fn(usize) -> Order) {
        for place in 0..self.count() {
            let given = order(place).input;
            field.inputs[place] = given;
            if field.runners[place].fate == Fate::Held {
                field.inputs[place] = ControlInput { throttle: 0.0, brake: 1.0, ..given };
                field.forget_shifts(place, &given);
            }
            let is_there = field.runners[place].is_on_road;
            let is_unsteered = self.has_rules() && order(place).wish == Wish::Unsteered;
            let is_solid = self.has_contact && !is_unsteered && !field.is_see_through(place);
            field.presences[place] = match (is_there, is_solid) {
                (false, _) => Presence::Absent,
                (true, true) => Presence::Full,
                (true, false) => Presence::Apart,
            };
        }
        let Field { together, states, inputs, presences, .. } = field;
        together.step_with(&self.cars, self.track(), states, inputs, presences);
    }

    /// What has become of each car, and faults.
    fn see(&self, field: &mut Field) {
        let Field { together, states, inputs, runners, tick, .. } = field;
        for (place, runner) in runners.iter_mut().enumerate() {
            if !runner.is_on_road {
                continue;
            }
            match &together.results()[place] {
                Ok(feedback) => {
                    let (car, state) = (&self.cars[place], &states[place]);
                    runner.snapshot = runner.observer.after(car, self.track(), state, &inputs[place], feedback);
                }
                Err(_) => runner.fault(*tick),
            }
        }
    }

    /// Progress, and who finishes.
    fn count_laps(&self, field: &mut Field) {
        let mut crossings = [None; MOST_CARS];
        for (place, runner) in field.runners.iter_mut().enumerate() {
            let Some(TrackPoint { distance, .. }) = runner.snapshot.place else { continue };
            if !runner.is_on_road || !matches!(runner.fate, Fate::Racing | Fate::Held) {
                continue;
            }
            crossings[place] = runner.progress.go_to(distance, &self.gates);
            if is_on_asphalt(&runner.snapshot) {
                runner.good = runner.progress.metres();
            }
            field.is_flag_out |= runner.progress.laps() >= self.laps;
        }
        // Who crosses the line in the tick of the winner has finished too.
        if !field.is_flag_out {
            return;
        }
        for (place, runner) in field.runners.iter_mut().enumerate() {
            if let (Some(crossing), Fate::Racing) = (crossings[place], runner.fate) {
                let (tick, laps) = (field.tick - field.lights_out, runner.progress.laps());
                runner.fate = Fate::Finished(Finish { ticks: tick, past: crossing.past, laps });
            }
        }
    }

    fn judge(&self, field: &mut Field, order: &impl Fn(usize) -> Order) {
        let time = if field.phase == Phase::Lights { 0 } else { field.time() };
        let Field { judged, runners, together, .. } = field;
        let Some(judged) = judged else { return };
        judged.see(self.track(), runners, together.touches(), time, |place| order(place).wish != Wish::Unsteered);
        if self.level != Level::Penalties {
            return;
        }
        // Also for whoever finished in the tick before, since a time off that is open at the line is judged then. But the race
        // is over for whoever has the black flag.
        for ruling in judged.stewards().rulings().iter().rev().take_while(|ruling| ruling.time == time) {
            let runner = runners.get_mut(ruling.car).filter(|runner| !matches!(runner.fate, Fate::Disqualified { .. }));
            if let (Kind::Gain { seconds }, Some(runner)) = (ruling.kind, runner) {
                runner.penalty = runner.penalty.saturating_add(penalty_for(seconds));
            }
        }
    }

    /// Whoever has too many points gets the black flag, and is taken off the road some time later.
    fn count_points(&self, field: &mut Field, order: &impl Fn(usize) -> Order) {
        let time = if field.phase == Phase::Lights { 0 } else { field.time() };
        let Field { counted, runners, together, tick, .. } = field;
        let Some(counted) = counted else { return };
        counted.see(runners, together.touches(), time, |place| order(place).wish != Wish::Unsteered);
        if self.level != Level::Penalties {
            return;
        }
        for (place, runner) in runners.iter_mut().enumerate() {
            match runner.fate {
                // Whoever has finished in this very tick keeps the place.
                Fate::Racing if counted.points().is_at_limit(place) => {
                    runner.fate = Fate::Disqualified { since: *tick };
                }
                Fate::Disqualified { since } if *tick - since >= BLACK_FLAG => runner.is_on_road = false,
                _ => {}
            }
        }
    }

    /// The first of those who wait for whom there is a place, so that the next one sees it there.
    fn put_one_back(&self, field: &mut Field, order: &impl Fn(usize) -> Order) {
        for place in 0..self.count() {
            let Fate::Waiting { since } = field.runners[place].fate else { continue };
            if order(place).wish == Wish::Away {
                continue;
            }
            let Some(at) = self.free_place(field, place, field.tick - since) else { continue };
            let old = field.states[place].treads;
            let treads = if old.iter().all(|tread| tread.is_valid()) { old } else { self.treads(place) };
            field.states[place] = State { tick: field.tick, treads, ..self.standing(place, at, 0.0) };
            field.forget_shifts(place, &order(place).input);
            let runner = &mut field.runners[place];
            runner.progress.put(at);
            runner.good = at;
            runner.fate = Fate::Racing;
            runner.is_on_road = true;
            runner.snapshot = runner.observer.begin(&self.cars[place], self.track(), &field.states[place]);
            return;
        }
    }

    fn change_phase(&self, field: &mut Field) {
        let (mut have_left, mut are_awaited_done, mut are_all_done, mut is_one_home) = (true, true, true, false);
        for (place, runner) in field.runners.iter().enumerate() {
            let is_home = matches!(runner.fate, Fate::Finished(_));
            let is_done = runner.is_done();
            are_all_done &= is_done;
            if self.is_awaited(place) {
                have_left &= field.has_left[place];
                are_awaited_done &= is_done;
                is_one_home |= is_home;
            }
        }
        if have_left {
            return field.enter(Phase::Ended);
        }
        if field.first_home.is_none() && is_one_home {
            field.first_home = Some(field.tick);
        }
        let waited = field.tick - field.since;
        match field.phase {
            Phase::Lights if waited >= self.lights => {
                field.lights_out = field.tick;
                for runner in &mut field.runners {
                    if runner.fate == Fate::Held {
                        runner.fate = Fate::Racing;
                    }
                }
                field.enter(Phase::Racing);
            }
            Phase::Racing => {
                let is_late = field.first_home.is_some_and(|tick| field.tick - tick >= PATIENCE);
                if is_late || are_awaited_done {
                    field.enter(Phase::Over);
                }
            }
            Phase::Over => {
                if waited >= PATIENCE || (waited >= RESULTS_AFTER && are_all_done) {
                    field.enter(Phase::Ended);
                }
            }
            _ => {}
        }
    }
}

/// All wheels on it, as for a car alone. Run-off beside the track isn't the road.
fn is_on_asphalt(snapshot: &Snapshot) -> bool {
    let is_paved = |kind| matches!(kind, SurfaceKind::Asphalt | SurfaceKind::Kerb);
    snapshot.wheels.iter().all(|wheel| is_paved(wheel.surface) && wheel.is_touching())
}

/// How fast a car goes along the track at its place in m/s, below 0 the wrong way.
pub(super) fn speed_along(track: &Track, snapshot: &Snapshot, distance: f64) -> f64 {
    let (velocity, forward) = (snapshot.body.velocity, track.centre(distance).forward);
    vec3(velocity.x, velocity.y, 0.0).dot(forward)
}
