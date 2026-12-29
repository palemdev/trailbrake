//! A race weekend: practice, qualifying, and the race from the grid that comes of it.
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

/// So many laps count in qualifying, for each driver. The opponents drive as many in practice.
pub const LAPS: usize = 2;
/// How long the car drives on after the last lap has ended, in s.
const DRIVES_ON: f64 = 3.0;
/// The number of the player's car.
const PLAYER: usize = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Practice,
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
    practice_seed: u64,
    /// For the seeds of the races.
    dice: Dice,
    /// What is being driven. `None` while the page between the parts is open.
    part: Option<Part>,
    /// The player's laps in practice, over all its drives.
    practice: Own,
    /// Those in qualifying.
    own: Own,
    has_practised: bool,
    is_qualifying_over: bool,
    /// The opponents' laps in practice, once they have driven them.
    practised: Option<Vec<Driven>>,
    /// Those in qualifying.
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
            practice_seed: dice.number(),
            dice,
            part: None,
            practice: Own::new(usize::MAX),
            own: Own::new(LAPS),
            has_practised: false,
            is_qualifying_over: false,
            practised: None,
            driven: None,
            results: None,
        }
    }

    /// How practice stands, in a few words. Empty before it.
    pub fn told_of_practice(&self) -> String {
        if self.is_qualifying_over { String::from("Over") } else { told(self.practice.best) }
    }

    /// The same of qualifying.
    pub fn told_of_qualifying(&self) -> String {
        match self.own.best {
            None if self.is_qualifying_over => String::from("No time"),
            best => told(best),
        }
    }

    pub fn opponents(&self) -> usize {
        self.names.len().saturating_sub(1)
    }

    pub fn qualifying_seed(&self) -> u64 {
        self.qualifying_seed
    }

    pub fn practice_seed(&self) -> u64 {
        self.practice_seed
    }

    /// Another one each time.
    pub fn race_seed(&mut self) -> u64 {
        self.dice.number()
    }

    /// The opponents' laps of qualifying. `None` if they got lost, and then nobody of them has a time.
    pub fn take_driven(&mut self, driven: Option<Vec<Driven>>) {
        self.driven = Some(self.of_all(driven));
    }

    /// The same for practice.
    pub fn take_practised(&mut self, driven: Option<Vec<Driven>>) {
        self.practised = Some(self.of_all(driven));
    }

    fn of_all(&self, driven: Option<Vec<Driven>>) -> Vec<Driven> {
        let nothing = || vec![Driven { laps: [None; LAPS] }; self.opponents()];
        driven.filter(|driven| driven.len() == self.opponents()).unwrap_or_else(nothing)
    }

    /// Whether the opponents are to drive their laps of practice now. Those of qualifying come first, since the race waits
    /// for them, and nobody sees the others without having been in practice.
    pub fn wants_practised(&self) -> bool {
        let is_seen = self.has_practised || self.is_in_practice();
        is_seen && self.is_practice_open() && self.driven.is_some() && self.practised.is_none()
    }

    /// Whether practice is on, or may be again.
    pub fn is_practice_open(&self) -> bool {
        !self.is_qualifying_over && !self.is_qualifying()
    }

    pub fn is_in_practice(&self) -> bool {
        self.part == Some(Part::Practice)
    }

    pub fn is_qualifying(&self) -> bool {
        self.part == Some(Part::Qualifying)
    }

    /// The focus of the page between the parts.
    pub fn next(&self) -> Part {
        match (self.is_qualifying_over, self.has_practised) {
            (true, _) => Part::Race,
            (false, true) => Part::Qualifying,
            (false, false) => Part::Practice,
        }
    }

    pub fn why_no_practice(&self) -> Option<&'static str> {
        (!self.is_practice_open()).then_some("Practice is over.")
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
            Some(_) => Start::Place(1 + self.grid_order().iter().take_while(|(number, _)| *number != PLAYER).count()),
        }
    }

    /// The car goes to the start for it. What was driven in it before still counts.
    pub fn begin_practice(&mut self) {
        self.practice.go_out_again();
        self.part = Some(Part::Practice);
    }

    pub fn end_practice(&mut self) {
        self.has_practised = true;
        self.part = None;
    }

    /// The car goes to the start for it, and what it did before doesn't count.
    pub fn begin_qualifying(&mut self) {
        self.own = Own::new(LAPS);
        self.part = Some(Part::Qualifying);
    }

    pub fn hear(&mut self, notes: &[Note]) {
        if let Some(own) = self.present() {
            notes.iter().for_each(|note| own.hear(note));
        }
    }

    /// So many seconds were driven.
    pub fn pass(&mut self, seconds: f64) {
        if let Some(own) = self.present() {
            own.pass(seconds);
        }
    }

    /// The laps that are being driven.
    fn present(&mut self) -> Option<&mut Own> {
        match self.part? {
            Part::Practice => Some(&mut self.practice),
            Part::Qualifying => Some(&mut self.own),
            Part::Race => None,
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
        Some(self.grid_order().into_iter().map(|(number, _)| number).collect())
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

    /// In practice and in qualifying. The opponents' times come as if the first of their laps had begun when the player's did.
    pub fn table(&self) -> Option<Table> {
        let (title, own, driven) = match self.part? {
            Part::Practice => ("Practice", &self.practice, &self.practised),
            Part::Qualifying => ("Qualifying", &self.own, &self.driven),
            Part::Race => return None,
        };
        let note = match (self.is_qualifying(), own.begun) {
            (true, 0) => format!("{LAPS} laps"),
            (true, begun) => format!("Lap {begun} of {LAPS}"),
            (false, 0) => String::new(),
            (false, begun) => format!("Lap {begun}"),
        };
        let row = |(number, time): (usize, Option<u64>)| Row {
            name: self.name(number),
            value: time.map_or(String::from("-"), clock),
            is_own: number == PLAYER,
            is_quiet: time.is_none(),
        };
        // Whoever comes back into practice has seen all times on the page.
        let is_known = self.is_in_practice() && self.has_practised;
        let passed = (!is_known).then_some((own.passed / DT) as u64);
        let rows = self.order(own, driven, passed).into_iter().map(row).collect();
        Some(Table { title: String::from(title), note, rows, foot: String::new() })
    }

    /// Of the last part, for the page: its name, and who came where with which time.
    pub fn last_part(&self) -> Option<(&'static str, Vec<(String, String)>)> {
        if let Some(results) = &self.results {
            return Some(("The last race", results.clone()));
        }
        let (name, own, driven) = match (self.is_qualifying_over, self.has_practised) {
            (true, _) if self.driven.is_some() => ("Qualifying", &self.own, &self.driven),
            (false, true) => ("Practice", &self.practice, &self.practised),
            _ => return None,
        };
        let order = self.order(own, driven, None);
        let first = order.first().and_then(|(_, time)| *time);
        let result = |number: usize, time: Option<u64>| match (time, first) {
            (None, _) if number != PLAYER && driven.is_none() => String::from("Still driving"),
            (Some(time), Some(first)) if time > first => format!("{}, +{:.3}", clock(time), (time - first) as f64 * DT),
            (Some(time), _) => clock(time),
            (None, _) => String::from("No time"),
        };
        let row = |(at, (number, time)): (usize, &(usize, Option<u64>))| (format!("{}  {}", at + 1, self.name(*number)), result(*number, *time));
        Some((name, order.iter().enumerate().map(row).collect()))
    }

    fn name(&self, number: usize) -> String {
        self.names.get(number).cloned().unwrap_or_default()
    }

    /// By qualifying.
    fn grid_order(&self) -> Vec<(usize, Option<u64>)> {
        self.order(&self.own, &self.driven, None)
    }

    /// The numbers of the cars with their best valid laps, the quickest first. `passed` is how many ticks ago the
    /// opponents' laps began, and `None` if they are over.
    fn order(&self, own: &Own, driven: &Option<Vec<Driven>>, passed: Option<u64>) -> Vec<(usize, Option<u64>)> {
        let mut order = vec![(PLAYER, own.best)];
        for i in 0..self.opponents() {
            let driven = driven.as_ref().and_then(|driven| driven.get(i));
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

fn told(best: Option<u64>) -> String {
    best.map_or(String::new(), |ticks| format!("Best lap {}", clock(ticks)))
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
