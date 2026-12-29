//! What the server is doing, and the race.
//!
//! | Phase | Becomes |
//! |---|---|
//! | Empty | Practice, with the first player |
//! | Practice | Qualifying, or the countdown if the server has none, once enough are present and either the time is up or all of them are ready |
//! | Qualifying | Countdown, once all are ready, or the time is up and every lap that had begun by then is over, but at most 3 minutes later. Practice, if too few are left. |
//! | Countdown, 10 s | Race. Practice, if too few are left. |
//! | Race | Results, once it is over for all and nobody on the way can still beat a player with a penalty. That is about 60 s after the first has finished, or up to a minute more while such a place is open, and at the latest after 5 minutes for each lap |
//! | Results, 30 s | Practice |
//!
//! In qualifying and the countdown after it, those who have lost the connection within the last minute still count, and the
//! race waits for them if it needs them. So a short gap costs nobody their lap.
//!
//! Enough are two, or one if the computer's drivers fill the grid. Those have places from the start of a race to the end
//! of its results. Their cars leave the road with the race. A player who comes in between and finds no free place gets
//! that of the last one of them.
//!
//! Without anybody who is present or away, a race and its results end at once. Without anybody at all, each phase
//! becomes Empty, for those who broadcast don't count. These times count in ticks, and those of a silent connection by the clock.

use race::{Order, What};
use racecraft::field_of;
use tb_types::{ControlInput, DT};
use wire::{hands_off, Contact, Fate, Phase, Ruling, Stage, Wish};

use super::player::{KeptLap, Player};
use super::running::{Plan, Running};
use super::{Host, Leaving, Note};

/// In ticks.
const COUNTDOWN: u64 = 10_000;
const RESULTS: u64 = 30_000;
const MOST_FOR_A_LAP: u64 = 300_000;
const MINUTE: u64 = 60_000;
/// For the laps that have begun when the time of qualifying is up.
const LAST_LAPS: u64 = 180_000;
/// In microseconds: without a packet for so long, a connection counts as gone, and a place in a race is given up.
pub(super) const SILENCE: u64 = 5_000_000;
const PATIENCE: u64 = 60_000_000;
/// So many who have lost the connection.
const MOST_KEPT: usize = 2 * wire::MOST_PLAYERS;

impl Host {
    pub(super) fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.since = self.tick;
        self.signs_at = self.now;
        self.told_from = self.board.version() + 1;
        if phase != Phase::Countdown {
            self.kept.clear();
        }
        self.notes.push(Note::Phase(phase));
        if matches!(phase, Phase::Practice | Phase::Empty) {
            for player in &mut self.players {
                player.take_if(|player| player.is_computer);
            }
        }
        if !matches!(phase, Phase::Practice | Phase::Qualifying) {
            return;
        }
        // Everybody begins afresh, those who watched too.
        self.running = None;
        for place in 0..self.players.len() {
            let Some(player) = &mut self.players[place] else { continue };
            player.forget_laps(&self.world);
            player.fate = Fate::None;
            player.forget_rules();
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

    pub(super) fn has_qualifying(&self) -> bool {
        self.settings.practice_minutes > 0 && self.settings.qualifying_minutes > 0
    }

    /// The last tick in which a lap may begin that counts for the grid.
    pub(super) fn last_begin(&self) -> u64 {
        match self.phase {
            Phase::Qualifying => self.ends().unwrap_or(u64::MAX),
            // The times of qualifying are fixed.
            Phase::Countdown if self.has_qualifying() => 0,
            _ => u64::MAX,
        }
    }

    /// The tick at which this phase ends by itself. Qualifying waits for the last laps then.
    pub(super) fn ends(&self) -> Option<u64> {
        let time = match self.phase {
            Phase::Practice if self.settings.practice_minutes > 0 => self.settings.practice_minutes as u64 * MINUTE,
            Phase::Qualifying => self.settings.qualifying_minutes as u64 * MINUTE,
            Phase::Countdown => COUNTDOWN,
            Phase::Results => RESULTS,
            _ => return None,
        };
        Some(self.since + time)
    }

    fn count(&self, stage: Stage) -> usize {
        self.people().filter(|player| player.stage == stage).count()
    }

    /// The strength of the computer's drivers, if a race would have any.
    fn opponents(&self) -> Option<f64> {
        self.settings.opponents.filter(|_| self.world.circuit.is_some() && self.settings.most_players > 1)
    }

    /// So many people make a race.
    fn enough(&self) -> usize {
        if self.opponents().is_some() { 1 } else { 2 }
    }

    pub(super) fn has_grid(&self) -> bool {
        self.phase == Phase::Qualifying || (self.phase == Phase::Countdown && self.has_qualifying())
    }

    /// So many have lost the connection only just now and may come back, or are back and haven't sent an input yet.
    fn missing(&self) -> usize {
        if !self.has_grid() {
            return 0;
        }
        let returning = self.people().filter(|player| player.stage == Stage::Accepted && player.came_with != 0).count();
        self.kept.iter().filter(|kept| self.now - kept.lost_at < PATIENCE).count() + returning
    }

    pub(super) fn change_phase(&mut self) {
        let missing = self.missing();
        if self.player_count() + missing == 0 {
            return self.enter(Phase::Empty);
        }
        let (present, away) = (self.count(Stage::Present), self.count(Stage::Away));
        let is_up = self.ends().is_some_and(|ends| self.tick >= ends);
        let are_ready = self.people().all(|player| player.is_ready || player.stage != Stage::Present);
        match self.phase {
            Phase::Empty => {}
            Phase::Practice => {
                if self.settings.practice_minutes > 0 && present >= self.enough() && (is_up || are_ready) {
                    self.enter(if self.has_qualifying() { Phase::Qualifying } else { Phase::Countdown });
                }
            }
            Phase::Qualifying => {
                let ends = self.last_begin();
                let is_waiting = |player: &Player| !player.is_ready && player.is_on_a_lap_of(ends);
                let is_over = is_up && (self.tick >= ends + LAST_LAPS || !self.people().any(is_waiting));
                if present + missing < self.enough() {
                    self.enter(Phase::Practice);
                } else if (are_ready && present >= self.enough()) || is_over {
                    self.enter(Phase::Countdown);
                }
            }
            Phase::Countdown => {
                if present + missing < self.enough() {
                    self.enter(Phase::Practice);
                } else if is_up && present >= self.enough() {
                    self.begin_race();
                }
            }
            Phase::Race => {
                let Some(running) = &self.running else { return self.enter(Phase::Practice) };
                let field = running.field();
                let is_open = |place: usize| self.players[place].as_ref().is_some_and(|player| !player.is_computer) && field.can_be_passed(place);
                let is_certain = !(0..self.players.len()).any(is_open);
                let is_over = (field.are_results_open() && is_certain) || self.tick - self.since >= running.race().laps() as u64 * MOST_FOR_A_LAP;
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

    /// The computer's drivers take places until there are `most_players`, whoever has only just joined included. It gives
    /// the share of the grip of each, by place.
    fn seat_computers(&mut self, seed: u64) -> Vec<Option<f64>> {
        let mut shares = vec![None; self.players.len()];
        let Some(strength) = self.opponents() else { return shares };
        let count = self.settings.most_players.saturating_sub(self.player_count());
        let free: Vec<usize> = (0..self.players.len()).filter(|place| self.players[*place].is_none()).take(count).collect();
        for (i, (place, share)) in free.iter().zip(field_of(strength, free.len(), seed)).enumerate() {
            let Some(name) = self.free_name(&format!("Computer {}", i + 1)) else { continue };
            let livery = self.free_livery(0);
            self.players[*place] = Some(Player { livery, ..Player::computer(name, &self.world, self.now) });
            self.cars[*place] = self.world.garage.car().clone();
            shares[*place] = Some(share);
        }
        shares
    }

    /// Whose place a player gets if there is no other.
    pub(super) fn last_computer(&self) -> Option<usize> {
        let is_computer = |place: &usize| self.players[*place].as_ref().is_some_and(|player| player.is_computer);
        self.running.as_ref()?.field().order().iter().rev().copied().find(is_computer)
    }

    /// The place is free, and the car is out.
    pub(super) fn send_home(&mut self, place: usize) {
        self.players[place] = None;
        if let Some(running) = &mut self.running {
            running.send_home(place);
        }
    }

    /// The grid goes by the best laps, and those without one come last. The computer's drivers stand behind the people.
    fn begin_race(&mut self) {
        let seed = self.keys.seed(self.tick);
        let shares = self.seat_computers(seed);
        let is_in = |place: usize| self.players[place].as_ref().is_some_and(|player| player.stage == Stage::Present);
        let mut grid: Vec<usize> = (0..self.players.len()).filter(|place| is_in(*place)).collect();
        grid.sort_by_key(|place| {
            let player = self.players[*place].as_ref();
            (shares[*place].is_some(), player.and_then(|player| player.best).unwrap_or(u64::MAX))
        });
        let car = |place: usize| (is_in(place) && shares[place].is_none()).then(|| self.cars[place].clone());
        let cars: Vec<_> = (0..self.players.len()).map(car).collect();
        let settings = &self.settings;
        let plan = Plan { grid: &grid, laps: settings.race_laps, seed, has_contact: settings.has_contact, level: settings.level };
        let circuit = &self.world.circuit;
        let running = match circuit {
            Some(circuit) if shares.iter().any(|share| share.is_some()) => Running::mixed(circuit, &cars, &shares, &plan),
            _ => Running::of_people(self.world.track.clone(), circuit.as_ref(), &cars, &plan),
        };
        // The track is too short, or a car can't be driven. Neither can happen with files that were checked at the start.
        let Ok(mut running) = running else { return self.enter(Phase::Practice) };
        for place in 0..self.players.len() {
            let Some(player) = &mut self.players[place] else { continue };
            player.has_car = false;
            if player.stage != Stage::Present {
                continue;
            }
            let aids = player.inbox.last().aids;
            player.inbox.restart(&ControlInput { aids, ..ControlInput::NONE }, self.tick);
            player.epoch = player.epoch.wrapping_add(1);
            player.wants_exact = true;
            player.is_racing = true;
            player.is_apart = false;
            player.is_ready = false;
            player.fate = Fate::Racing;
            player.forget_rules();
            player.wish = Wish::None;
            player.forget_laps(&self.world);
            player.snapshot = *running.field().runners()[place].snapshot();
            player.time(self.tick);
        }
        let name = |player: &Option<Player>| {
            player.as_ref().filter(|player| player.is_racing).map_or(String::new(), |player| player.name.clone())
        };
        let names = self.players.iter().map(name).collect();
        (running.began, running.names) = (self.tick, names);
        self.running = Some(running);
        self.enter(Phase::Race);
    }

    pub(super) fn go_at(&self) -> u64 {
        self.running.as_ref().map_or(0, |running| running.began + running.race().lights())
    }

    /// A tick of the race. Who has left stays in it as a car that is out.
    pub(super) fn race(&mut self) {
        let go_at = self.go_at();
        let Some(running) = &mut self.running else { return };
        let has_rules = running.race().has_rules();
        let mut orders = [Order::NONE; wire::MOST_PLAYERS];
        for (place, order) in orders.iter_mut().enumerate() {
            let Some(player) = self.players[place].as_mut().filter(|player| player.is_racing) else {
                order.wish = race::Wish::Leave;
                continue;
            };
            if player.is_computer {
                continue;
            }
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
                let is_racing = running.field().runners()[place].fate() == race::Fate::Racing;
                if has_rules && self.tick >= go_at {
                    let is_stall = taken.is_stall && is_racing;
                    if is_stall && !player.has_stalled {
                        player.stalls += 1;
                        self.notes.push(Note::Stall { name: player.name.clone(), count: player.stalls });
                    }
                    player.has_stalled = is_stall;
                    if taken.is_unsteered && order.wish == race::Wish::None {
                        order.wish = race::Wish::Unsteered;
                    }
                }
            }
            self.inputs[place] = order.input;
            if self.tick < go_at {
                self.inputs[place] = ControlInput { throttle: 0.0, brake: 1.0, ..order.input };
            }
        }
        running.step(&mut orders);
        for place in 0..self.players.len() {
            let Some(player) = self.players[place].as_mut().filter(|player| player.is_racing) else { continue };
            if player.is_computer {
                self.inputs[place] = orders[place].input;
            }
            let runner = &running.field().runners()[place];
            let fate = match runner.fate() {
                race::Fate::Out | race::Fate::Empty => Fate::Out,
                race::Fate::Disqualified { .. } => Fate::Disqualified,
                race::Fate::Finished(finish) => Fate::Finished { ticks: finish.ticks, laps: finish.laps },
                _ => Fate::Racing,
            };
            let has_black_flag = fate == Fate::Disqualified && player.fate != fate;
            player.fate = fate;
            player.penalty = runner.penalty();
            if let Some(points) = running.field().points() {
                player.points = points.of(place);
                if let Some(charge) = points.last(place).filter(|charge| (charge.number, charge.points) != player.charged) {
                    player.charged = (charge.number, charge.points);
                    let other = if let What::Contact { other, .. } = charge.what { Some(other) } else { None };
                    if let Some(other) = other {
                        let tick = go_at + charge.time;
                        player.contact = Some(Contact { tick, other: other as u8, points: charge.points.min(255) as u8 });
                    }
                    if !player.is_computer {
                        self.notes.push(Note::Points {
                            name: player.name.clone(),
                            charge: *charge,
                            other: other.map(|other| running.names[other].clone()),
                            metres: runner.progress().metres(),
                            lap: self.world.track.info().length,
                            total: player.points,
                            limit: points.limit(),
                        });
                    }
                }
            }
            if has_black_flag {
                self.notes.push(Note::BlackFlag { name: player.name.clone(), points: player.points });
            }
            player.is_apart = running.field().is_see_through(place);
            if let Some(account) = running.field().stewards().and_then(|stewards| stewards.account(place)) {
                if account.at != player.judged_at {
                    player.judged_at = account.at;
                    // The race is over for whoever has the black flag, and nothing costs them seconds any more.
                    if let Some(seconds) = account.ruled.filter(|_| fate != Fate::Disqualified) {
                        // In the tenths that the penalty goes by, or else the game could work out another one.
                        let gained = ((seconds * 10.0).round() * 0.1 / DT).round() as u32;
                        player.ruling = Some(Ruling { tick: self.tick, gained });
                    }
                    if is_worth_a_note(account, player.is_computer) {
                        let lap = self.world.track.info().length;
                        self.notes.push(Note::OffRoad { name: player.name.clone(), account: *account, lap });
                    }
                }
            }
            if !runner.is_on_road() {
                continue;
            }
            let has_jumped = runner.snapshot().epoch != player.snapshot.epoch;
            player.snapshot = *runner.snapshot();
            player.on_road = player.snapshot.place;
            if has_jumped {
                // The race takes the shifts so far as seen, so the counts go on from there.
                let last = orders[place].input;
                player.inbox.restart(&last, self.tick);
                player.epoch = player.epoch.wrapping_add(1);
                player.wants_exact = true;
            }
            if let Some(lap) = player.time(self.tick).filter(|_| !player.is_computer) {
                self.notes.push(Note::Lap { name: player.name.clone(), ticks: lap.ticks, is_valid: lap.is_valid });
            }
        }
    }

    /// Whoever is on the road drives on.
    fn end_race(&mut self) {
        let Some(running) = &self.running else { return };
        for (i, &place) in running.field().order().iter().enumerate() {
            if running.names[place].is_empty() {
                continue;
            }
            let runner = &running.field().runners()[place];
            let (laps, ticks) = match runner.fate() {
                race::Fate::Finished(finish) => (finish.laps, Some(finish.ticks)),
                _ => (runner.progress().laps(), None),
            };
            // Who has left after all counts too.
            self.notes.push(Note::Result {
                position: i + 1,
                name: running.names[place].clone(),
                laps,
                ticks,
                penalty: runner.penalty(),
                points: running.field().points().map_or(0, |points| points.of(place)),
                is_disqualified: matches!(runner.fate(), race::Fate::Disqualified { .. }),
            });
            let Some(player) = self.players[place].as_mut().filter(|player| player.is_racing) else { continue };
            // Nobody drives the computer's cars any more.
            player.has_car = runner.is_on_road() && !player.is_computer;
            // Somebody may be inside it. `drive_freely` makes it solid once there is room.
            player.is_apart = running.field().is_see_through(place);
            player.recent_faults = [None; 2];
            player.observer.change_car(&self.cars[place]);
            self.states[place] = running.field().states()[place];
        }
        self.enter(Phase::Results);
    }

    /// Who hasn't been heard of. In a race the place is kept for a while.
    pub(super) fn look_for_silent(&mut self) {
        self.dismiss_silent();
        let is_race = matches!(self.phase, Phase::Race);
        for place in 0..self.players.len() {
            let Some(player) = &mut self.players[place] else { continue };
            if player.is_computer {
                continue;
            }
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
        if self.phase != Phase::Empty && self.player_count() + self.missing() == 0 {
            self.enter(Phase::Empty);
        }
    }

    /// The place is free. A car of a race is out. Who has only lost the connection still has their lap of qualifying.
    pub(super) fn remove(&mut self, place: usize, why: Leaving) {
        if let Some(player) = self.players[place].take() {
            let has_been_here = player.stage == Stage::Present || player.came_with != 0;
            if self.has_grid() && why == Leaving::Silent && has_been_here {
                if self.kept.len() == MOST_KEPT {
                    // Rather one who has no lap to lose.
                    let i = self.kept.iter().position(|kept| kept.best.is_none()).unwrap_or(0);
                    self.kept.remove(i);
                }
                self.kept.push(KeptLap {
                    connections: [player.connection, player.came_with],
                    lost_at: self.now,
                    setup: player.setup,
                    best: player.best,
                    sectors: player.best_sectors,
                });
            }
            self.notes.push(Note::Left { place, name: player.name, why });
        }
    }
}

/// Of a stretch off the road that is too short to be told, only a ruling is, and so it is for the computer's drivers.
pub(super) fn is_worth_a_note(account: &race::Account, is_computer: bool) -> bool {
    (account.is_long && !is_computer) || account.ruled.is_some()
}
