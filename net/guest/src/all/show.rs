//! What the picture and the sound get: smooth, although news now and then move a car a little.

use math::{Quat, Vec3, ZERO};
use sim::{Car, Observer, State};
use tb_types::Snapshot;
use track::Track;
use wire::MOST_PLAYERS;

use super::scene::Scene;

/// Of an error, so much is left after a tick: 5% after 200 ms.
const FADE: f64 = 0.985;
/// A car that is further off than this in m jumps.
const FAR: f64 = 3.0;

/// From full to nothing between these times without news, in microseconds.
const FADES_FROM: f64 = 300_000.0;
const FADES_TO: f64 = 500_000.0;
/// Cars that drive through each other are see-through while their middles are nearer than this, in m.
const NEAR: f64 = 3.0;
const CLEAR: f64 = 8.0;
const THINNEST: f64 = 0.25;

pub(super) fn freshness(silent: u64) -> f64 {
    ((FADES_TO - silent as f64) / (FADES_TO - FADES_FROM)).clamp(0.0, 1.0)
}

pub(super) fn nearness(distance: f64) -> f64 {
    (THINNEST + (1.0 - THINNEST) * (distance - NEAR) / (CLEAR - NEAR)).clamp(THINNEST, 1.0)
}

pub(super) struct Seen {
    observer: Observer,
    pub(super) snapshot: Snapshot,
    /// From where the car is to where it is shown: in m, and as the vector part of a small turn.
    offset: Vec3,
    turn: Vec3,
    /// The epoch that is shown, or `None` if the car isn't there.
    epoch: Option<u32>,
}

/// One for each place.
pub(super) struct Shown {
    seen: Vec<Seen>,
}

impl Shown {
    pub(super) fn new(car: &Car) -> Shown {
        let seen = || {
            let mut observer = Observer::new(car);
            let snapshot = observer.begin(car, &tb_types::Plane::FLAT, &sim::initial(car));
            Seen { observer, snapshot, offset: ZERO, turn: ZERO, epoch: None }
        };
        Shown { seen: (0..MOST_PLAYERS).map(|_| seen()).collect() }
    }

    pub(super) fn of(&self, place: usize) -> &Seen {
        &self.seen[place.min(MOST_PLAYERS - 1)]
    }

    pub(super) fn change_car(&mut self, place: usize, car: &Car) {
        self.seen[place].observer.change_car(car);
        self.seen[place].epoch = None;
    }

    /// The scene has gone on by a tick.
    pub(super) fn after(&mut self, scene: &Scene, cars: &[Car], track: &Track) {
        for (place, seen) in self.seen.iter_mut().enumerate() {
            if !scene.is_there(place) || seen.epoch.is_none() {
                continue;
            }
            if let Some(Ok(feedback)) = scene.together.results().get(place) {
                let snapshot = seen.observer.after(&cars[place], track, &scene.states[place], scene.input(place), feedback);
                (seen.offset, seen.turn) = (seen.offset * FADE, seen.turn * FADE);
                seen.show(snapshot);
            }
        }
    }

    /// Another scene takes the place of the one so far. What it has elsewhere is still shown where it was at first.
    pub(super) fn jump_to(&mut self, scene: &Scene, own: usize, own_epoch: u32, cars: &[Car], track: &Track) {
        for (place, seen) in self.seen.iter_mut().enumerate() {
            if !scene.is_there(place) {
                seen.epoch = None;
                continue;
            }
            let state = &scene.states[place];
            let epoch = if place == own { own_epoch } else { scene.epochs[place] as u32 };
            let offset = seen.snapshot.body.position - state.chassis.position;
            if seen.epoch != Some(epoch) || !(offset.length() < FAR) {
                seen.epoch = Some(epoch);
                (seen.offset, seen.turn) = (ZERO, ZERO);
                seen.snapshot = seen.observer.begin(&cars[place], track, state);
                continue;
            }
            seen.offset = offset;
            seen.turn = turn_between(state, &seen.snapshot);
        }
    }
}

/// From the car's turn to the one that is shown, as the vector part of it. One that is too large isn't smoothed.
fn turn_between(state: &State, snapshot: &Snapshot) -> Vec3 {
    let Quat { w, x, y, z } = snapshot.body.orientation.times(state.chassis.orientation.inverse());
    let turn = math::vec3(x, y, z) * if w < 0.0 { -1.0 } else { 1.0 };
    if turn.length() < 0.3 { turn } else { ZERO }
}

impl Seen {
    fn show(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
        let body = &mut self.snapshot.body;
        body.position = body.position + self.offset;
        let Vec3 { x, y, z } = self.turn;
        let w = (1.0 - self.turn.dot(self.turn)).max(0.0).sqrt();
        body.orientation = Quat { w, x, y, z }.times(body.orientation).normalized();
    }
}
