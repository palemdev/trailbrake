//! Driving without a race: in practice, in qualifying, in the countdown and after a race.

use sim::{Presence, State};
use tb_types::{ControlInput, Snapshot, SurfaceKind};
use tyre::Tread;
use wire::{Phase, Stage, Wish};

use super::{Host, Leaving, Note};

/// A third fault within so many ticks puts the car back at the start.
const FAULT_WINDOW: u64 = 10_000;
/// Cars whose middles are further apart than this in m can't touch, however they stand.
const CLEAR: f64 = 8.0;
/// The middle of a car that is put back is at least this far from the asphalt's edge in m, as alone.
const MARGIN: f64 = 1.5;

/// All wheels on it. Run-off beside the track isn't the road.
fn is_on_asphalt(snapshot: &Snapshot) -> bool {
    let is_paved = |kind| matches!(kind, SurfaceKind::Asphalt | SurfaceKind::Kerb);
    snapshot.wheels.iter().all(|wheel| is_paved(wheel.surface) && wheel.is_touching())
}

impl Host {
    /// Who leaves, who gets a car, setups and putting back, each by the number of the place. A race hears the last ones
    /// itself, and puts off setups until it is over.
    pub(super) fn hear_wishes(&mut self) {
        for place in 0..self.players.len() {
            if self.players[place].as_ref().is_some_and(|player| player.wants_to_leave) {
                self.remove(place, Leaving::Goodbye);
            }
        }
        for place in 0..self.players.len() {
            let Some(player) = &mut self.players[place] else { continue };
            if player.stage != Stage::Accepted || !player.has_driven {
                continue;
            }
            if matches!(self.phase, Phase::Race | Phase::Results) {
                player.stage = Stage::Watching;
            } else {
                player.stage = Stage::Present;
                self.stand_at_the_start(place);
            }
        }
        if self.phase == Phase::Race {
            return;
        }
        for place in 0..self.players.len() {
            // Outside of practice it isn't dealt with, and the game asks again later.
            let Some(player) = self.players[place].as_mut().filter(|_| self.phase == Phase::Practice) else { continue };
            let Wish::Setup { number, values } = player.wish else { continue };
            player.wish = Wish::None;
            player.setup_number = number;
            let setup = self.fitted(&values);
            self.cars[place] = self.world.garage.car_with(&setup);
            if let Some(player) = &mut self.players[place] {
                player.setup = setup.values;
                player.observer.change_car(&self.cars[place]);
                if player.has_car {
                    self.stand_at_the_start(place);
                }
            }
        }
        for place in 0..self.players.len() {
            let Some(player) = &mut self.players[place] else { continue };
            let wish = std::mem::replace(&mut player.wish, Wish::None);
            match wish {
                Wish::PutBack if player.has_car => self.put_back(place),
                Wish::Restart if player.has_car => self.stand_at_the_start(place),
                _ => {}
            }
        }
    }

    pub(super) fn stand_at_the_start(&mut self, place: usize) {
        let (car, track) = (&self.cars[place], &*self.world.track);
        let info = track.info();
        let state = sim::standing(car, track, info.start, info.start_facing);
        if let Some(player) = &mut self.players[place] {
            player.on_road = None;
            player.recent_faults = [None; 2];
        }
        self.put(place, state);
    }

    /// To where it last was on the road, along the track and with the same tyres.
    fn put_back(&mut self, place: usize) {
        let Some(at) = self.players[place].as_ref().and_then(|player| player.on_road) else {
            return self.stand_at_the_start(place);
        };
        let (car, track) = (&self.cars[place], &*self.world.track);
        let centre = track.centre(at.distance);
        let (least, most) = (MARGIN - centre.width_right, centre.width_left - MARGIN);
        let middle = 0.5 * (centre.width_left - centre.width_right);
        let offset = if least < most { math::clamp(at.offset, least, most) } else { middle };
        let old = self.states[place].treads;
        let treads: [Tread; 4] = if old.iter().all(|tread| tread.is_valid()) { old } else { car.new_tyres() };
        let state = sim::standing(car, track, centre.position + centre.left * offset, centre.forward);
        self.put(place, State { treads, ..state });
    }

    /// A new epoch, which begins at rest and hands off. Nobody touches the car until it is clear of all others.
    fn put(&mut self, place: usize, state: State) {
        self.states[place] = State { tick: self.tick, ..state };
        let Some(player) = &mut self.players[place] else { return };
        let aids = player.inbox.last().aids;
        // A car that is put somewhere has counted no shifts yet, and neither has the game.
        player.inbox.restart(&ControlInput { aids, ..ControlInput::NONE }, self.tick);
        player.epoch = player.epoch.wrapping_add(1);
        player.has_car = true;
        player.is_apart = true;
        player.wants_exact = true;
        player.snapshot = player.observer.begin(&self.cars[place], &*self.world.track, &self.states[place]);
        player.time(self.tick);
    }

    /// The step of all cars, each as if alone unless there is contact.
    pub(super) fn drive_freely(&mut self) {
        let (is_qualifying, last_begin) = (self.phase == Phase::Qualifying, self.last_begin());
        for place in 0..self.players.len() {
            self.presences[place] = Presence::Absent;
            let Some(player) = &mut self.players[place] else { continue };
            if !player.has_car {
                continue;
            }
            let is_apart = player.is_apart || is_qualifying || !self.settings.has_contact;
            self.presences[place] = if is_apart { Presence::Apart } else { Presence::Full };
            let taken = player.inbox.take(self.tick);
            self.inputs[place] = taken.input;
            self.counts.late += taken.is_late as u64;
            player.wants_exact |= taken.is_late;
        }
        let Host { together, cars, states, inputs, presences, world, .. } = self;
        together.step_with(cars, &*world.track, states, inputs, presences);
        for place in 0..self.players.len() {
            let Some(player) = &mut self.players[place] else { continue };
            if !player.has_car {
                continue;
            }
            match &self.together.results()[place] {
                Ok(feedback) => {
                    let (car, state) = (&self.cars[place], &self.states[place]);
                    player.snapshot = player.observer.after(car, &*self.world.track, state, &self.inputs[place], feedback);
                    if is_on_asphalt(&player.snapshot) {
                        player.on_road = player.snapshot.place;
                    }
                    if self.phase != Phase::Results {
                        let counts = player.lap_since <= last_begin;
                        if let Some(lap) = player.time_if(self.tick, counts) {
                            self.notes.push(Note::Lap { name: player.name.clone(), ticks: lap.ticks, is_valid: lap.is_valid && counts });
                        }
                    }
                }
                Err(_) => {
                    self.notes.push(Note::Fault { name: player.name.clone(), tick: self.tick });
                    let is_third = player.recent_faults[0].is_some_and(|first| self.tick - first <= FAULT_WINDOW);
                    player.recent_faults = [player.recent_faults[1], Some(self.tick)];
                    // The next tick begins with it, as with a wish.
                    player.wish = if is_third { Wish::Restart } else { Wish::PutBack };
                }
            }
        }
        if is_qualifying {
            // Nobody may be in another one's way, so all stay as they were put.
            return;
        }
        for place in 0..self.players.len() {
            let is_apart = self.players[place].as_ref().is_some_and(|player| player.has_car && player.is_apart);
            if is_apart && self.is_clear(place) {
                if let Some(player) = &mut self.players[place] {
                    player.is_apart = false;
                }
            }
        }
    }

    fn is_clear(&self, place: usize) -> bool {
        let own = self.states[place].chassis.position;
        (0..self.players.len())
            .filter(|other| *other != place && self.players[*other].as_ref().is_some_and(|player| player.has_car))
            .all(|other| (self.states[other].chassis.position - own).length() > CLEAR)
    }
}
