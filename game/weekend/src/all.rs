//! A race weekend: qualifying, and the race from the grid that comes of it.
//!
//! It drives nothing itself. It hears of the player's laps and is given those of the opponents, and says what is open, who
//! stands where, and what the table shows. docs/RACE-WEEKENDS.md has the rules. Its pieces are called parts, since a
//! session is something else.

mod own;
#[cfg(test)]
mod tests;

use hud::{clock, Row, Table};
use own::Own;
use race::{Dice, Fate, Phase};
use session::{NewTyres, Note, RaceNow};
use tb_types::{LapTime, DT};

/// So many laps count, for each driver.
pub const LAPS: usize = 2;
/// How long the car drives on after the last lap has ended, in s.
const DRIVES_ON: f64 = 3.0;
/// The number of the player's car.
const PLAYER: usize = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Qualifying,
    Race,
}

/// What one opponent drove.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Driven {
    /// In their order, by the clock that the player's laps have. `None` is a lap without a time.
    pub laps: [Option<LapTime>; LAPS],
}

impl Driven {
    /// In ticks: the quickest valid lap.
    pub fn best(&self) -> Option<u64> {
        self.laps.iter().flatten().filter(|lap| lap.is_valid).map(|lap| lap.ticks).min()
    }
}

/// Where the player starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// There was a race already.
    AsBefore,
    /// Without a lap in qualifying.
    Last,
    /// From 1 on.
    Place(usize),
}

pub struct Weekend {
    /// Of all its drives.
    pub new_tyres: NewTyres,
    /// Of the cars, by their numbers.
    names: Vec<String>,
    qualifying_seed: u64,
    /// For the seeds of the races.
    dice: Dice,
    /// What is being driven. `None` while the page between the parts is open.
    part: Option<Part>,
    own: Own,
    is_qualifying_over: bool,
    /// The opponents' laps, once they have driven them.
    driven: Option<Vec<Driven>>,
    /// Of the last race that the player drove to its end.
    results: Option<Vec<(String, String)>>,
}

impl Weekend {
    /// `names` are those of the cars, with the player's first. The same seed gives the same laps and races.
    pub fn new(names: Vec<String>, new_tyres: NewTyres, seed: u64) -> Weekend {
        let mut dice = Dice::new(seed);
        Weekend {
            new_tyres,
            names,
            qualifying_seed: dice.number(),
            dice,
            part: None,
            own: Own::new(),
            is_qualifying_over: false,
            driven: None,
            results: None,
        }
    }

    pub fn opponents(&self) -> usize {
        self.names.len().saturating_sub(1)
    }

    pub fn qualifying_seed(&self) -> u64 {
        self.qualifying_seed
    }

    /// Another one each time.
    pub fn race_seed(&mut self) -> u64 {
        self.dice.number()
    }

    /// `None` if their laps got lost, and then nobody of them has a time.
    pub fn take_driven(&mut self, driven: Option<Vec<Driven>>) {
        let nothing = || vec![Driven { laps: [None; LAPS] }; self.opponents()];
        self.driven = Some(driven.filter(|driven| driven.len() == self.opponents()).unwrap_or_else(nothing));
    }

    pub fn is_qualifying(&self) -> bool {
        self.part == Some(Part::Qualifying)
    }

    /// The focus of the page between the parts.
    pub fn next(&self) -> Part {
        if self.is_qualifying_over { Part::Race } else { Part::Qualifying }
    }

    pub fn why_no_qualifying(&self) -> Option<&'static str> {
        self.is_qualifying_over.then_some("Qualifying is over.")
    }

    pub fn why_no_race(&self) -> Option<&'static str> {
        self.driven.is_none().then_some("The opponents are still driving their laps.")
    }

    pub fn start(&self) -> Start {
        match self.own.best {
            _ if self.results.is_some() => Start::AsBefore,
            None => Start::Last,
            Some(_) => Start::Place(1 + self.order(None).iter().take_while(|(number, _)| *number != PLAYER).count()),
        }
    }

    /// The car goes to the start for it, and what it did before doesn't count.
    pub fn begin_qualifying(&mut self) {
        self.own = Own::new();
        self.part = Some(Part::Qualifying);
    }

    pub fn hear(&mut self, notes: &[Note]) {
        if self.is_qualifying() {
            for note in notes {
                self.own.hear(note);
            }
        }
    }

    /// So many seconds were driven.
    pub fn pass(&mut self, seconds: f64) {
        if self.is_qualifying() {
            self.own.pass(seconds);
        }
    }

    /// Nothing is left to drive in qualifying, and the page may open.
    pub fn has_qualified(&self) -> bool {
        self.is_qualifying() && self.own.since_end >= DRIVES_ON
    }

    /// Whether going back to the start costs a lap.
    pub fn is_on_a_lap(&self) -> bool {
        self.is_qualifying() && self.own.is_on_a_lap
    }

    /// How many may still begin.
    pub fn laps_left(&self) -> usize {
        LAPS - self.own.begun
    }

    /// Nobody comes back into it.
    pub fn end_qualifying(&mut self) {
        self.is_qualifying_over = true;
        self.part = None;
    }

    /// The numbers of the cars from the front to the back. `None` while the opponents are still driving.
    pub fn grid(&self) -> Option<Vec<usize>> {
        self.driven.as_ref()?;
        Some(self.order(None).into_iter().map(|(number, _)| number).collect())
    }

    pub fn begin_race(&mut self) {
        self.is_qualifying_over = true;
        self.part = Some(Part::Race);
    }

    /// With who came where, at this moment. So some may still be on the way.
    pub fn end_race(&mut self, race: Option<&RaceNow>, results: Vec<(String, String)>) {
        if self.part == Some(Part::Race) && race.is_some_and(is_decided) {
            self.results = Some(results);
        }
        self.part = None;
    }

    /// Whether somebody would regret the end of the weekend. Not any more once a race of it has a result.
    pub fn would_be_missed(&self, race: Option<&RaceNow>) -> bool {
        let has_result = self.part == Some(Part::Race) && race.is_some_and(is_decided);
        self.results.is_none() && !has_result
    }

    /// In qualifying. The opponents' times come as if the first of their laps had begun when the player's did.
    pub fn table(&self) -> Option<Table> {
        if !self.is_qualifying() {
            return None;
        }
        let note = match self.own.begun {
            0 => format!("{LAPS} laps"),
            begun => format!("Lap {begun} of {LAPS}"),
        };
        let row = |(number, time): (usize, Option<u64>)| Row {
            name: self.name(number),
            value: time.map_or(String::from("-"), clock),
            is_own: number == PLAYER,
            is_quiet: time.is_none(),
        };
        let passed = (self.own.passed / DT) as u64;
        let rows = self.order(Some(passed)).into_iter().map(row).collect();
        Some(Table { title: String::from("Qualifying"), note, rows, foot: String::new() })
    }

    /// Of the last part, for the page: its name, and who came where with which time.
    pub fn last_part(&self) -> Option<(&'static str, Vec<(String, String)>)> {
        if let Some(results) = &self.results {
            return Some(("The last race", results.clone()));
        }
        if !self.is_qualifying_over || self.driven.is_none() {
            return None;
        }
        let order = self.order(None);
        let first = order.first().and_then(|(_, time)| *time);
        let result = |time: Option<u64>| match (time, first) {
            (Some(time), Some(first)) if time > first => format!("{}, +{:.3}", clock(time), (time - first) as f64 * DT),
            (Some(time), _) => clock(time),
            (None, _) => String::from("No time"),
        };
        let row = |(at, (number, time)): (usize, &(usize, Option<u64>))| (format!("{}  {}", at + 1, self.name(*number)), result(*time));
        Some(("Qualifying", order.iter().enumerate().map(row).collect()))
    }

    fn name(&self, number: usize) -> String {
        self.names.get(number).cloned().unwrap_or_default()
    }

    /// The numbers of the cars with their best valid laps, the quickest first. `passed` is how many ticks ago the
    /// opponents' laps began, and `None` if they are over.
    fn order(&self, passed: Option<u64>) -> Vec<(usize, Option<u64>)> {
        let mut order = vec![(PLAYER, self.own.best)];
        for i in 0..self.opponents() {
            let driven = self.driven.as_ref().and_then(|driven| driven.get(i));
            let best = driven.and_then(|driven| passed.map_or(driven.best(), |passed| best_by(driven, passed)));
            order.push((i + 1, best));
        }
        // Without a time, the player is behind all others.
        order.sort_by_key(|&(number, time)| match time {
            Some(time) => (time, number),
            None => (u64::MAX, if number == PLAYER { usize::MAX } else { number }),
        });
        order
    }
}

/// The best valid lap of those that were over after so many ticks. One without a time took nobody knows how long, so what
/// came after it shows only at the end.
fn best_by(driven: &Driven, passed: u64) -> Option<u64> {
    let mut ends = 0;
    let mut best: Option<u64> = None;
    for lap in &driven.laps {
        let Some(lap) = lap else { break };
        ends += lap.ticks;
        if ends > passed {
            break;
        }
        if lap.is_valid {
            best = Some(best.map_or(lap.ticks, |best| best.min(lap.ticks)));
        }
    }
    best
}

/// Whether the player's place in it is known, or that there is none. A race also ends for whoever is still on the way.
fn is_decided(race: &RaceNow) -> bool {
    race.phase == Phase::Ended || matches!(race.fate(), Fate::Finished(_) | Fate::Out | Fate::Disqualified { .. })
}
