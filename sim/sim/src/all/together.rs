//! Several cars in one step. They tow each other, and stop at each other.
//!
//! Each car goes as far as `step` does before it looks for walls. Then those that touch each other are solved as a group,
//! with the walls and the ground that they touch: one car may push another into a wall, which pushes back. A car that
//! touches no other goes on exactly as in `step`.

use tb_types::{ControlInput, Fault, Road, DT};

use super::compose::{checked, cleaned, finish, free, is_usable, keep, Free};
use super::crash::{are_close, meet, settle, tow, Meeting, Member};
use super::impulse::Contact;
use super::shell::POINTS;
use super::touch::{find, note, push, touch, Stance};
use super::{Car, Feedback, State};

/// Two cars that hit each other in the last tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// Their places among all cars, the lower one first.
    pub cars: [usize; 2],
    /// How fast they closed in m/s, positive. What closes at less than half a metre a second is no blow.
    pub speed: f64,
}

/// How a place takes part in a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// It touches the others and tows them.
    Full,
    /// It drives, but as if it were alone on the road, and the others don't notice it.
    Apart,
    /// Nobody is there. Its state stays as it is, and its feedback is `Feedback::NONE`.
    Absent,
}

/// The first part of a car's step.
#[derive(Clone, Copy)]
struct Begun {
    next: State,
    free: Free,
    stance: Stance,
}

/// Moves a field of cars. It keeps its room from tick to tick, and nothing in it changes the next tick.
pub struct Together {
    results: Vec<Result<Feedback, Fault>>,
    airs: Vec<f64>,
    begun: Vec<Option<Begun>>,
    /// Of each car, the lowest place of any that it hangs together with.
    groups: Vec<usize>,
    touches: Vec<Touch>,
    // Of all pairs that touch, and then of one group.
    pairs: Vec<[usize; 2]>,
    all_meetings: Vec<Meeting>,
    meetings: Vec<Meeting>,
    members: Vec<Member>,
    places: Vec<usize>,
    contacts: Vec<Contact>,
}

/// Two cars meet at no more than all eight corners.
const MOST_MEETINGS: usize = 8;

impl Together {
    /// With room for so many cars, so that no tick allocates.
    pub fn new(count: usize) -> Together {
        let pairs = count * count.saturating_sub(1) / 2;
        Together {
            results: Vec::with_capacity(count),
            airs: Vec::with_capacity(count),
            begun: Vec::with_capacity(count),
            groups: Vec::with_capacity(count),
            touches: Vec::with_capacity(pairs),
            pairs: Vec::with_capacity(pairs),
            all_meetings: Vec::with_capacity(pairs * MOST_MEETINGS),
            meetings: Vec::with_capacity(pairs * MOST_MEETINGS),
            members: Vec::with_capacity(count),
            places: Vec::with_capacity(count),
            contacts: Vec::with_capacity(count * 2 * POINTS),
        }
    }

    /// What `step` gives for each car, from the last tick.
    pub fn results(&self) -> &[Result<Feedback, Fault>] {
        &self.results
    }

    /// The share of its drag that each car felt in the last tick, which is 1 without a tow.
    pub fn airs(&self) -> &[f64] {
        &self.airs
    }

    /// Who hit whom in the last tick.
    pub fn touches(&self) -> &[Touch] {
        &self.touches
    }

    /// Advances all cars by `DT`, as `step` does with one. There are as many `states` and `inputs` as `cars`; what is
    /// left over stays as it is. A car with a fault stays where it is, and the others go through it.
    pub fn step<R: Road>(&mut self, cars: &[Car], road: &R, states: &mut [State], inputs: &[ControlInput]) {
        self.step_with(cars, road, states, inputs, &[]);
    }

    /// The same with places that are empty, and cars that nobody touches. One without a presence is `Full`.
    pub fn step_with<R: Road>(
        &mut self,
        cars: &[Car],
        road: &R,
        states: &mut [State],
        inputs: &[ControlInput],
        presences: &[Presence],
    ) {
        let count = cars.len().min(states.len()).min(inputs.len());
        self.results.clear();
        self.touches.clear();
        self.begin(&cars[..count], road, states, inputs, presences);
        self.look(cars, presences);
        for i in 0..count {
            if self.groups[i] == i && self.is_alone(i) {
                self.touch_alone(&cars[i], road, i);
            } else if self.groups[i] == i {
                self.touch_together(cars, road, i);
            }
        }
        for i in 0..count {
            let result = match &mut self.begun[i] {
                Some(begun) => {
                    let feedback = finish(&begun.free, &mut begun.next, DT);
                    let result = checked(feedback, &begun.next);
                    keep(&mut states[i], &begun.next, &result);
                    result
                }
                None if presence(presences, i) == Presence::Absent => Ok(Feedback::NONE),
                None => {
                    // Either it had a fault before, or the road gave numbers that aren't finite.
                    let fault = states[i].fault.unwrap_or(Fault::NotFinite);
                    states[i].fault = Some(fault);
                    Err(fault)
                }
            };
            self.results.push(result);
        }
    }

    /// Where all cars were after the last tick says who tows whom, so their order makes no difference.
    fn begin<R: Road>(
        &mut self,
        cars: &[Car],
        road: &R,
        states: &mut [State],
        inputs: &[ControlInput],
        presences: &[Presence],
    ) {
        let is_full = |i: usize| presence(presences, i) == Presence::Full;
        self.airs.clear();
        self.begun.clear();
        for i in 0..cars.len() {
            let mut most = 0.0_f64;
            for other in 0..cars.len() {
                if other != i && is_full(i) && is_full(other) && states[other].fault.is_none() {
                    let (own, its) = (&states[i].chassis, &states[other].chassis);
                    most = most.max(tow(own, &cars[i].body, its, &cars[other].body));
                }
            }
            self.airs.push(1.0 - most);
        }
        for i in 0..cars.len() {
            let car = &cars[i];
            let mut begun = None;
            if presence(presences, i) != Presence::Absent && is_usable(&mut states[i]).is_ok() {
                let mut next = states[i];
                let parts = super::parts_of(car);
                if let Some(free) = free(&parts, road, &mut next, &cleaned(&inputs[i]), self.airs[i], DT) {
                    let stance = Stance::of(&car.chassis, &free.before, &next);
                    begun = Some(Begun { next, free, stance });
                }
            }
            self.begun.push(begun);
        }
    }

    /// Finds the cars that touch each other, and which hang together by that.
    fn look(&mut self, cars: &[Car], presences: &[Presence]) {
        let count = self.begun.len();
        self.groups.clear();
        self.groups.extend(0..count);
        self.pairs.clear();
        self.all_meetings.clear();
        for b in 1..count {
            for a in 0..b {
                if presence(presences, a) != Presence::Full || presence(presences, b) != Presence::Full {
                    continue;
                }
                let (Some(one), Some(other)) = (&self.begun[a], &self.begun[b]) else { continue };
                let bodies = [&one.free.before, &other.free.before];
                let speeds = one.next.chassis.velocity.length() + other.next.chassis.velocity.length();
                let turning = one.next.chassis.angular_velocity.length() + other.next.chassis.angular_velocity.length();
                let shape = |i: usize| (&cars[i].body, cars[i].chassis.mass_height);
                let reach = |i: usize| cars[i].body.reach(cars[i].chassis.mass_height);
                // One whose numbers have gone wrong faults at the end of the tick, and may not take others with it.
                if !speeds.is_finite() || !turning.is_finite()
                    || !are_close(bodies, [reach(a), reach(b)], (speeds + 5.0 * turning) * DT)
                {
                    continue;
                }
                let before = self.all_meetings.len();
                let stances = [&one.stance, &other.stance];
                meet([a, b], [shape(a), shape(b)], bodies, stances, &mut self.all_meetings, DT);
                if self.all_meetings.len() > before {
                    self.pairs.push([a, b]);
                    self.join(a, b);
                }
            }
        }
    }

    fn join(&mut self, a: usize, b: usize) {
        let (low, high) = (self.groups[a].min(self.groups[b]), self.groups[a].max(self.groups[b]));
        for group in &mut self.groups {
            if *group == high {
                *group = low;
            }
        }
    }

    fn is_alone(&self, i: usize) -> bool {
        !self.pairs.iter().any(|pair| pair[0] == i || pair[1] == i)
    }

    /// As in `step`.
    fn touch_alone<R: Road>(&mut self, car: &Car, road: &R, i: usize) {
        let Some(begun) = &mut self.begun[i] else { return };
        let Free { before, near, .. } = begun.free;
        if near.is_any() && touch(&car.chassis, &car.body, road, near, &before, &mut begun.next, DT).is_none() {
            self.begun[i] = None;
        }
    }

    fn touch_together<R: Road>(&mut self, cars: &[Car], road: &R, group: usize) {
        self.members.clear();
        self.places.clear();
        self.contacts.clear();
        self.meetings.clear();
        for i in group..self.begun.len() {
            if self.groups[i] != group {
                continue;
            }
            let Some(begun) = &self.begun[i] else { continue };
            let Begun { next, free: Free { before, near, .. }, stance } = begun;
            let first = self.contacts.len();
            let car = &cars[i];
            match find(&car.chassis, &car.body, road, *near, before, next, stance, DT) {
                Some(found) => self.contacts.extend_from_slice(found.contacts()),
                // The road gave numbers that aren't finite, so it faults and the others go through it.
                None => self.begun[i] = None,
            }
            let Some(stance) = self.begun[i].as_ref().map(|begun| begun.stance) else { continue };
            self.places.push(i);
            self.members.push(Member {
                stance,
                motion: stance.free,
                shift: math::ZERO,
                blow: 0.0,
                first,
                end: self.contacts.len(),
            });
        }
        for meeting in &self.all_meetings {
            let place = |i: usize| self.places.iter().position(|place| *place == i);
            if let (Some(a), Some(b)) = (place(meeting.cars[0]), place(meeting.cars[1])) {
                let mut own = *meeting;
                own.cars = [a, b];
                self.meetings.push(own);
            }
        }
        let (places, touches) = (&self.places, &mut self.touches);
        let mut tell = |pair: [usize; 2], speed: f64| touches.push(Touch { cars: [places[pair[0]], places[pair[1]]], speed });
        settle(&mut self.members, &mut self.meetings, &mut self.contacts, &mut tell, DT);
        for (member, i) in self.members.iter().zip(&self.places) {
            let Some(begun) = &mut self.begun[*i] else { continue };
            push(&member.stance, &member.motion, member.shift, &begun.free.before, &mut begun.next, DT);
            if member.blow > 0.0 {
                note(&mut begun.next, member.blow);
            }
        }
    }
}

fn presence(presences: &[Presence], i: usize) -> Presence {
    presences.get(i).copied().unwrap_or(Presence::Full)
}
