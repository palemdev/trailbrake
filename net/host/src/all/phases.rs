//! What the server is doing, and the race.
//!
//! | Phase | Becomes |
//! |---|---|
//! | Empty | Practice, with the first player |
//! | Practice | Countdown, once two are present and either the time is up or all of them are ready |
//! | Countdown, 10 s | Race. Practice, if fewer than two are left. |
//! | Race | Results, once it is over for all, 60 s after the first has finished, or at the latest after 5 minutes for each lap |
//! | Results, 30 s | Practice |
//!
//! Without anybody who is present or away, a race and its results end at once. Without anybody at all, each phase
//! becomes Empty. These times count in ticks, and those of a silent connection by the clock.

use race::{Entry, Order, Race};
use tb_types::ControlInput;
use wire::{hands_off, Fate, Phase, Stage, Wish};

use super::{Host, Leaving, Note, Running};

/// In ticks.
const COUNTDOWN: u64 = 10_000;
const RESULTS: u64 = 30_000;
const MOST_FOR_A_LAP: u64 = 300_000;
const MINUTE: u64 = 60_000;
/// In microseconds: without a packet for so long, a connection counts as gone, and a place in a race is given up.
const SILENCE: u64 = 5_000_000;
const PATIENCE: u64 = 60_000_000;

impl Host {
    pub(super) fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.since = self.tick;
        self.notes.push(Note::Phase(phase));
        if phase != Phase::Practice {
            return;
        }
        // Everybody begins afresh, those who watched too.
        self.running = None;
        for place in 0..self.players.len() {
            let Some(player) = &mut self.players[place] else { continue };
            player.forget_laps(&self.world);
            player.fate = Fate::None;
            player.is_racing = false;
            player.is_ready = false;
            if player.stage == Stage::Away {
                self.remove(place, Leaving::Silent);
            } else if player.stage != Stage::Accepted {
                player.stage = Stage::Present;
                self.stand_at_the_start(place);
            }
        }
    }

    /// The tick at which this phase ends by itself.
    pub(super) fn ends(&self) -> Option<u64> {
        let time = match self.phase {
            Phase::Practice if self.settings.practice_minutes > 0 => self.settings.practice_minutes as u64 * MINUTE,
            Phase::Countdown => COUNTDOWN,
            Phase::Results => RESULTS,
            _ => return None,
        };
        Some(self.since + time)
    }

    fn count(&self, stage: Stage) -> usize {
        self.players.iter().flatten().filter(|player| player.stage == stage).count()
    }

    pub(super) fn change_phase(&mut self) {
        if self.player_count() == 0 {
            return self.enter(Phase::Empty);
        }
        let (present, away) = (self.count(Stage::Present), self.count(Stage::Away));
        let is_up = self.ends().is_some_and(|ends| self.tick >= ends);
        match self.phase {
            Phase::Empty => {}
            Phase::Practice => {
                let are_ready = self.players.iter().flatten().all(|player| player.is_ready || player.stage != Stage::Present);
                if self.settings.practice_minutes > 0 && present >= 2 && (is_up || are_ready) {
                    self.enter(Phase::Countdown);
                }
            }
            Phase::Countdown => {
                if present < 2 {
                    self.enter(Phase::Practice);
                } else if is_up {
                    self.begin_race();
                }
            }
            Phase::Race => {
                let Some(running) = &self.running else { return self.enter(Phase::Practice) };
                let is_over = running.field.are_results_open() || self.tick - self.since >= running.race.laps() as u64 * MOST_FOR_A_LAP;
                if present + away == 0 {
                    self.enter(Phase::Practice);
                } else if is_over {
                    self.end_race();
                }
            }
            Phase::Results => {
                if is_up || present + away == 0 {
                    self.enter(Phase::Practice);
                }
            }
        }
    }

    /// The grid goes by the best laps, and those without one come last.
    fn begin_race(&mut self) {
        let is_in = |place: usize| self.players[place].as_ref().is_some_and(|player| player.stage == Stage::Present);
        let mut grid: Vec<usize> = (0..self.players.len()).filter(|place| is_in(*place)).collect();
        grid.sort_by_key(|place| self.players[*place].as_ref().and_then(|player| player.best).unwrap_or(u64::MAX));
        let entry = |place: usize| {
            let car = self.cars[place].clone();
            if is_in(place) { Some(Entry { treads: car.new_tyres(), car, is_awaited: true }) } else { None }
        };
        let entries: Vec<Option<Entry>> = (0..self.players.len()).map(entry).collect();
        let seed = self.keys.seed(self.tick);
        // The track is too short, or a car can't be driven. Neither can happen with files that were checked at the start.
        let Ok(race) = Race::new(self.world.track.clone(), &entries, self.settings.race_laps, &grid, seed) else {
            return self.enter(Phase::Practice);
        };
        let race = if self.settings.has_contact { race } else { race.without_contact() };
        let field = race.begin();
        for place in 0..self.players.len() {
            let Some(player) = &mut self.players[place] else { continue };
            player.has_car = false;
            if player.stage != Stage::Present {
                continue;
            }
            let aids = player.inbox.last().aids;
            player.inbox.restart(&ControlInput { aids, ..ControlInput::NONE });
            player.epoch = player.epoch.wrapping_add(1);
            player.wants_exact = true;
            player.is_racing = true;
            player.is_apart = false;
            player.is_ready = false;
            player.fate = Fate::Racing;
            player.wish = Wish::None;
            player.forget_laps(&self.world);
            player.snapshot = *field.runners()[place].snapshot();
            player.time();
        }
        let name = |player: &Option<super::Player>| {
            player.as_ref().filter(|player| player.is_racing).map_or(String::new(), |player| player.name.clone())
        };
        let names = self.players.iter().map(name).collect();
        self.running = Some(Running { race, field, began: self.tick, names });
        self.enter(Phase::Race);
    }

    pub(super) fn go_at(&self) -> u64 {
        self.running.as_ref().map_or(0, |running| running.began + running.race.lights())
    }

    /// A tick of the race. Who has left stays in it as a car that is out.
    pub(super) fn race(&mut self) {
        let go_at = self.go_at();
        let Some(running) = &mut self.running else { return };
        let mut orders = [Order::NONE; wire::MOST_PLAYERS];
        for (place, order) in orders.iter_mut().enumerate() {
            let Some(player) = self.players[place].as_mut().filter(|player| player.is_racing) else {
                order.wish = race::Wish::Leave;
                continue;
            };
            let taken = player.inbox.take(self.tick);
            order.input = taken.input;
            if player.stage == Stage::Away {
                order.input = hands_off(&taken.input);
                order.wish = race::Wish::Away;
            } else {
                self.counts.late += taken.is_late as u64;
                player.wants_exact |= taken.is_late;
                // A setup is for practice, so the wish waits.
                if matches!(player.wish, Wish::PutBack | Wish::Restart) {
                    order.wish = race::Wish::PutBack;
                    player.wish = Wish::None;
                }
            }
            self.inputs[place] = order.input;
            if self.tick < go_at {
                self.inputs[place] = ControlInput { throttle: 0.0, brake: 1.0, ..order.input };
            }
        }
        running.race.step(&mut running.field, &orders);
        for place in 0..self.players.len() {
            let Some(player) = self.players[place].as_mut().filter(|player| player.is_racing) else { continue };
            let runner = &running.field.runners()[place];
            let fate = match runner.fate() {
                race::Fate::Out | race::Fate::Empty => Fate::Out,
                race::Fate::Finished(finish) => Fate::Finished { ticks: finish.ticks, laps: finish.laps },
                _ => Fate::Racing,
            };
            player.fate = fate;
            if !runner.is_on_road() {
                continue;
            }
            let has_jumped = runner.snapshot().epoch != player.snapshot.epoch;
            player.snapshot = *runner.snapshot();
            player.on_road = player.snapshot.place;
            if has_jumped {
                // The race takes the shifts so far as seen, so the counts go on from there.
                let last = orders[place].input;
                player.inbox.restart(&last);
                player.epoch = player.epoch.wrapping_add(1);
                player.wants_exact = true;
            }
            if let Some(lap) = player.time() {
                self.notes.push(Note::Lap { name: player.name.clone(), ticks: lap.ticks, is_valid: lap.is_valid });
            }
        }
    }

    /// Whoever is on the road drives on.
    fn end_race(&mut self) {
        let Some(running) = &self.running else { return };
        for (i, &place) in running.field.order().iter().enumerate() {
            if running.names[place].is_empty() {
                continue;
            }
            let runner = &running.field.runners()[place];
            let (laps, ticks) = match runner.fate() {
                race::Fate::Finished(finish) => (finish.laps, Some(finish.ticks)),
                _ => (runner.progress().laps(), None),
            };
            // Who has left after all counts too.
            self.notes.push(Note::Result { position: i + 1, name: running.names[place].clone(), laps, ticks });
            let Some(player) = self.players[place].as_mut().filter(|player| player.is_racing) else { continue };
            player.has_car = runner.is_on_road();
            player.is_apart = false;
            player.recent_faults = [None; 2];
            player.observer.change_car(&self.cars[place]);
            self.states[place] = running.field.states()[place];
        }
        self.enter(Phase::Results);
    }

    /// Who hasn't been heard of. In a race the place is kept for a while.
    pub(super) fn look_for_silent(&mut self) {
        let is_race = matches!(self.phase, Phase::Race);
        for place in 0..self.players.len() {
            let Some(player) = &mut self.players[place] else { continue };
            if player.stage == Stage::Away {
                if self.now - player.away_since >= PATIENCE {
                    self.remove(place, Leaving::Silent);
                }
            } else if self.now - player.heard >= SILENCE {
                if is_race && player.is_racing {
                    // Also one who has finished, and belongs into the results.
                    player.stage = Stage::Away;
                    player.away_since = self.now;
                    self.notes.push(Note::Away { place, name: player.name.clone() });
                } else {
                    self.remove(place, Leaving::Silent);
                }
            }
        }
        if self.phase != Phase::Empty && self.player_count() == 0 {
            self.enter(Phase::Empty);
        }
    }

    /// The place is free. A car of a race is out.
    pub(super) fn remove(&mut self, place: usize, why: Leaving) {
        if let Some(player) = self.players[place].take() {
            self.notes.push(Note::Left { place, name: player.name, why });
        }
    }
}
