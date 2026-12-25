//! All cars at a tick, and how they go on.

use sim::{Car, Presence, State, Together};
use tb_types::ControlInput;
use track::Track;
use wire::{car_of, News, MOST_PLAYERS};

use super::ROOM;

/// An own state with its tick and hash.
type Kept = Option<(u64, u64, State)>;

pub(super) struct Scene {
    /// So many ticks have been driven.
    pub(super) tick: u64,
    pub(super) states: Vec<State>,
    /// What the others were last driven with. The own ones come from outside.
    inputs: Vec<ControlInput>,
    presences: Vec<Presence>,
    /// Whether nobody can touch it, also where there is no contact at all.
    apart: [bool; MOST_PLAYERS],
    /// The lowest bits of the others' epochs.
    pub(super) epochs: [u8; MOST_PLAYERS],
    /// How the own car takes part, once it is known where it is.
    own_presence: Presence,
    /// Whether it says where the own car is, or that there is none.
    pub(super) has_known_own: bool,
    pub(super) together: Together,
    /// The own car after each tick. Only the present scene has it.
    kept: Vec<Kept>,
}

impl Clone for Scene {
    fn clone(&self) -> Scene {
        Scene {
            states: self.states.clone(),
            inputs: self.inputs.clone(),
            presences: self.presences.clone(),
            together: Together::new(MOST_PLAYERS),
            kept: self.kept.clone(),
            ..*self
        }
    }
}

/// On the brakes until the lights go out, and then no shift from before counts.
fn held(state: &mut State, input: &ControlInput) -> ControlInput {
    (state.powertrain.seen_up, state.powertrain.seen_down) = (input.shift_up, input.shift_down);
    ControlInput { throttle: 0.0, brake: 1.0, ..*input }
}

impl Scene {
    pub(super) fn new(car: &Car) -> Scene {
        Scene {
            tick: 0,
            states: vec![sim::initial(car); MOST_PLAYERS],
            inputs: vec![ControlInput::NONE; MOST_PLAYERS],
            presences: vec![Presence::Absent; MOST_PLAYERS],
            apart: [false; MOST_PLAYERS],
            epochs: [0; MOST_PLAYERS],
            own_presence: Presence::Apart,
            has_known_own: false,
            together: Together::new(MOST_PLAYERS),
            kept: vec![None; ROOM],
        }
    }

    pub(super) fn is_there(&self, place: usize) -> bool {
        place < MOST_PLAYERS && self.presences[place] != Presence::Absent && self.states[place].fault.is_none()
    }

    pub(super) fn is_apart(&self, place: usize) -> bool {
        place < MOST_PLAYERS && self.apart[place]
    }

    /// Without any cars, and without knowing where the own one was.
    pub(super) fn clear(&mut self) {
        self.presences.fill(Presence::Absent);
        self.kept.fill(None);
    }

    pub(super) fn remove(&mut self, place: usize) {
        self.presences[place] = Presence::Absent;
        self.kept.fill(None);
    }

    /// All others as the news have them. The own car isn't there yet.
    pub(super) fn set(&mut self, news: &News, cars: &[Car], own: usize, has_contact: bool) {
        self.tick = news.tick;
        self.presences.fill(Presence::Absent);
        self.has_known_own = news.own.is_none();
        self.apart[own] = news.own.is_some_and(|own| own.is_apart);
        for other in &news.others {
            let place = other.place as usize;
            if place == own || place >= MOST_PLAYERS {
                continue;
            }
            (self.states[place], self.inputs[place]) = car_of(&other.car, &cars[place], news.tick);
            self.epochs[place] = other.epoch;
            self.apart[place] = other.is_apart;
        }
        for other in news.others.iter().filter(|other| (other.place as usize) < MOST_PLAYERS && other.place as usize != own) {
            if !self.states[other.place as usize].is_in_range() {
                continue;
            }
            let is_apart = other.is_apart || !has_contact;
            self.presences[other.place as usize] = if is_apart { Presence::Apart } else { Presence::Full };
        }
        self.own_presence = if self.apart[own] || !has_contact { Presence::Apart } else { Presence::Full };
    }

    pub(super) fn set_own(&mut self, place: usize, state: &State) {
        self.states[place] = *state;
        self.presences[place] = self.own_presence;
        self.has_known_own = true;
    }

    /// One tick, with the own input of it.
    pub(super) fn step(&mut self, cars: &[Car], track: &Track, own: usize, input: &ControlInput, go_at: u64) {
        self.inputs[own] = *input;
        if self.tick < go_at {
            self.inputs[own] = held(&mut self.states[own], input);
        }
        self.together.step_with(cars, track, &mut self.states, &self.inputs, &self.presences);
        self.tick += 1;
    }

    pub(super) fn input(&self, place: usize) -> &ControlInput {
        &self.inputs[place]
    }

    pub(super) fn keep_own(&mut self, place: usize) {
        let kept = if self.is_there(place) {
            Some((self.tick, sim::hash(&self.states[place]), self.states[place]))
        } else {
            None
        };
        self.kept[self.tick as usize % ROOM] = kept;
    }

    /// The own car as another scene has it now.
    pub(super) fn keep_own_of(&mut self, other: &Scene, place: usize) {
        if other.is_there(place) {
            let state = other.states[place];
            self.kept[other.tick as usize % ROOM] = Some((other.tick, sim::hash(&state), state));
        }
    }

    /// The old scene's memory of the own car goes on in this one.
    pub(super) fn take_kept(&mut self, old: &mut Scene) {
        std::mem::swap(&mut self.kept, &mut old.kept);
    }

    pub(super) fn own(&self, tick: u64) -> Option<&State> {
        self.kept[tick as usize % ROOM].as_ref().filter(|(of, ..)| *of == tick).map(|(_, _, state)| state)
    }

    pub(super) fn own_hash(&self, tick: u64) -> Option<u64> {
        self.kept[tick as usize % ROOM].as_ref().filter(|(of, ..)| *of == tick).map(|(_, hash, _)| *hash)
    }
}
