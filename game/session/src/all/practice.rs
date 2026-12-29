//! An exercise within a drive: the same piece of the track again and again. `exercise` has its rules, and this has what they
//! need of the car: what was driven just before the start, and who drives in each tick.
//!
//! In a normal drive it keeps the last seconds of inputs, and the car's state from time to time. The same state with the
//! same inputs leads to the same place, to the last bit, so a lead-in needs no driver of its own.

use exercise::{Drill, Forgotten, Mark, Maker, Next, Outcome, Press, Refusal, Stage, LEAD, NO_FORCE_YET};
use math::blend;
use sim::State;
use tb_types::{Aids, ControlInput, Lap, RawInput, Snapshot, Source, TrackInfo, TrackPoint};
use trace::{Sample, Sampler};
use tyre::{Rubber, Tread};

use super::hands::{Hands, Held};
use super::notes::Note;

/// Ticks between two states that are kept.
const EVERY: usize = 100;
/// A lead-in has at least so many ticks, and at most `LEAD`.
const LEAST_LEAD: usize = LEAD as usize - EVERY;
/// With a steering wheel, the car goes over to the driver's hands and feet in so many ticks. Nothing else would hold a jump
/// back, since the filter does nothing to a wheel. The force comes back after that.
const GOES_OVER: u64 = NO_FORCE_YET;
/// So many ticks the driver has had the car when an exercise that only leads into a drive lets go of it.
const LETS_GO: u64 = 600;

/// About an exercise, each once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PracticeNote {
    /// The piece begins here.
    Started,
    /// It can't begin or end here.
    Refused(Refusal),
    /// There is no start any more.
    Forgotten(Forgotten),
    /// It ends here, and this is how the first drive through it went. Its number is 0.
    Made(Outcome, Beginning),
    /// One is over.
    Attempt(Outcome),
    /// The button does nothing during an exercise.
    IsOn,
    /// The exercise ends because somebody wants that, or another car or a new drive.
    Ended,
    /// It ends because the simulation fails in the lead-in, and would do so each time.
    Broke,
    /// The exercise of this number waited for its turn and won't begin, nor any that was to wait before it. One that waits
    /// as another ends goes without this.
    Dropped(u32),
}

/// Which exercise it is. A note can be ahead of `PracticeNow`, so it says this itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beginning {
    /// What `Lesson::numbered` said, or 0.
    pub lesson: u32,
    pub start: Start,
    /// It is the present exercise with another start, so its attempts go on. See `Follows::Varies`.
    pub is_variant: bool,
}

/// How an exercise that waited for the end of an attempt follows the one before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Follows {
    /// Its attempts are counted from 1.
    Anew,
    /// They go on from the numbers of that one.
    CountsOn,
    /// The same, and it is only another start of the same exercise. The last result stays on the display.
    Varies,
}

/// How practice stands, for the display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PracticeNow {
    Off,
    /// The piece has begun, and the car is so far from there along the track, in m.
    Started { progress: f64 },
    On(ExerciseNow),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExerciseNow {
    pub stage: Stage,
    /// Of the present attempt, from 1 on, or of the last one until the next begins.
    pub number: u32,
    /// Of the lead-in, in ticks.
    pub lead: u32,
    /// Of the piece and how far the car is in it, in m along the track.
    pub length: f64,
    pub progress: f64,
    /// What the next attempt is compared with.
    pub best: Option<Mark>,
    pub last: Outcome,
    /// In the lead-in, what the car would get if the driver had it already. Shifts mean nothing in it.
    pub own: Option<ControlInput>,
    /// The driver hasn't got the car alone: in the lead-in, and with a wheel for a moment after it.
    pub has_other_hands: bool,
    /// For so many ticks the driver has had the car, also after the attempt. It means nothing in a lead-in.
    pub held: u64,
    /// They stay as they were at the start of the piece.
    pub aids: Aids,
    pub is_automatic: bool,
    pub start: Start,
    /// What `Lesson::numbered` said, or 0.
    pub lesson: u32,
}

/// How the car is as the driver gets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    pub place: TrackPoint,
    /// In m/s.
    pub speed: f64,
    pub gear: i32,
    /// As the lead-in begins.
    pub treads: [Tread; 4],
}

impl Start {
    pub const NONE: Start =
        Start { place: TrackPoint { distance: 0.0, offset: 0.0 }, speed: 0.0, gear: 0, treads: [Rubber::COLD; 4] };
}

/// The last seconds of a drive. It takes all its memory at once, since the car's thread mustn't wait for any.
#[derive(Clone)]
struct History {
    /// Rings. The input of tick `n` since the car was put somewhere is at `n` modulo the length, and the state before each
    /// tick that is a multiple of `EVERY` too.
    inputs: Vec<ControlInput>,
    states: Vec<State>,
    ticks: usize,
}

impl History {
    fn new(state: &State) -> History {
        let most = LEAD as usize;
        History { inputs: vec![ControlInput::NONE; most], states: vec![*state; most / EVERY], ticks: 0 }
    }

    /// Before each tick, with what it gets.
    fn keep(&mut self, state: &State, input: &ControlInput) {
        if self.ticks % EVERY == 0 {
            let at = self.ticks / EVERY % self.states.len();
            self.states[at] = *state;
        }
        let at = self.ticks % self.inputs.len();
        self.inputs[at] = *input;
        self.ticks += 1;
    }

    /// Puts what led to the present state into `lead`. False if that is too short.
    fn give(&self, lead: &mut Lead) -> bool {
        if self.ticks < LEAST_LEAD {
            return false;
        }
        let from = (self.ticks - LEAST_LEAD) / EVERY;
        lead.state = self.states[from % self.states.len()];
        lead.inputs.clear();
        for tick in from * EVERY..self.ticks {
            lead.inputs.push(self.inputs[tick % self.inputs.len()]);
        }
        true
    }
}

/// How the car gets to the start of the piece, and what the driver's hands were doing there.
#[derive(Clone)]
struct Lead {
    state: State,
    inputs: Vec<ControlInput>,
    held: Option<Held>,
    aids: Aids,
    is_automatic: bool,
    /// Of its end.
    place: TrackPoint,
    speed: f64,
    gear: i32,
}

impl Lead {
    fn start(&self) -> Start {
        Start { place: self.place, speed: self.speed, gear: self.gear, treads: self.state.treads }
    }
}

#[derive(Clone)]
pub(super) struct Practice {
    history: History,
    /// `None` on a road without laps.
    maker: Option<Maker>,
    lead: Lead,
    drill: Option<Drill>,
    own: Option<ControlInput>,
    /// The computer's driver drives now, and not whoever will do the attempts.
    is_shown: bool,
    lesson: u32,
    follows: Follows,
    /// It is only the way into a drive, which goes on from there.
    is_way_in: bool,
    /// Of the present drive through the piece.
    sampler: Sampler,
    /// Of all exercises so far, in which the drive stood still.
    ticks: u64,
}

impl Practice {
    pub(super) fn new(track: Option<&TrackInfo>, state: &State) -> Practice {
        let inputs = Vec::with_capacity(LEAD as usize);
        Practice {
            history: History::new(state),
            maker: track.and_then(|track| Maker::new(track.length)),
            lead: Lead {
                state: *state,
                inputs,
                held: None,
                aids: Aids::NONE,
                is_automatic: false,
                place: TrackPoint { distance: 0.0, offset: 0.0 },
                speed: 0.0,
                gear: 0,
            },
            drill: None,
            own: None,
            is_shown: false,
            lesson: 0,
            follows: Follows::Anew,
            is_way_in: false,
            sampler: Sampler::new(trace::EVERY),
            ticks: 0,
        }
    }

    /// For a drive of the computer's driver, whose time is there to be beaten.
    pub(super) fn of_a_show(track: Option<&TrackInfo>, state: &State) -> Practice {
        Practice { is_shown: true, ..Practice::new(track, state) }
    }

    // In a normal drive.

    /// Before each tick.
    pub(super) fn keep(&mut self, state: &State, input: &ControlInput) {
        self.history.keep(state, input);
    }

    /// After each tick.
    pub(super) fn see(&mut self, seen: &Snapshot, raw: &RawInput, notes: &mut Vec<Note>) {
        let has_changed = raw.aids != self.lead.aids || raw.is_automatic != self.lead.is_automatic;
        let forget = |maker: &mut Maker| maker.after(seen).or_else(|| if has_changed { maker.change() } else { None });
        if let Some(forgotten) = self.maker.as_mut().and_then(forget) {
            notes.push(Note::Practice(PracticeNote::Forgotten(forgotten)));
        } else if let Some(ticks) = self.maker.as_ref().and_then(|maker| maker.ticks()) {
            self.sampler.tick(&sample(ticks, seen), &mut |sample, is_break| notes.push(Note::Piece { sample: *sample, is_break }));
        }
    }

    /// A drive through the piece begins here, with whoever drives in the next tick.
    fn begin_piece(&mut self, seen: &Snapshot, notes: &mut Vec<Note>) {
        self.sampler = Sampler::new(trace::EVERY);
        self.sampler.jump(&sample(0, seen), &mut |sample, is_break| notes.push(Note::Piece { sample: *sample, is_break }));
    }

    /// It ends with the last tick.
    fn end_piece(&mut self, notes: &mut Vec<Note>) {
        self.sampler.finish(&mut |sample, is_break| notes.push(Note::Piece { sample: *sample, is_break }));
    }

    pub(super) fn beginning(&self) -> Beginning {
        Beginning { lesson: self.lesson, start: self.lead.start(), is_variant: self.follows == Follows::Varies }
    }

    /// The lesson's.
    pub(super) fn number(&self) -> u32 {
        self.lesson
    }

    pub(super) fn set_lesson(&mut self, number: u32) {
        self.lesson = number;
    }

    pub(super) fn set_follows(&mut self, follows: Follows) {
        self.follows = follows;
    }

    pub(super) fn set_way_in(&mut self) {
        self.is_way_in = true;
    }

    pub(super) fn rest_for(&mut self, ticks: u32) {
        self.drill = self.drill.map(|drill| drill.resting(ticks));
    }

    /// The exercise has done what it was for, and the drive goes on without it.
    pub(super) fn lets_go(&self) -> bool {
        let is_driven = |drill: &Drill| matches!(drill.stage(), Stage::Driving { .. }) && drill.held() >= LETS_GO;
        self.is_way_in && self.drill.as_ref().is_some_and(is_driven)
    }

    /// The car stands somewhere else, at rest.
    pub(super) fn put(&mut self, notes: &mut Vec<Note>) {
        self.history.ticks = 0;
        if let Some(forgotten) = self.maker.as_mut().and_then(|maker| maker.put()) {
            notes.push(Note::Practice(PracticeNote::Forgotten(forgotten)));
        }
    }

    /// The driver says where the piece begins, and then where it ends. True if that begins an exercise.
    pub(super) fn press(&mut self, latest: &Snapshot, raw: &RawInput, hands: &Hands, notes: &mut Vec<Note>) -> bool {
        let note = if self.is_on() {
            PracticeNote::IsOn
        } else {
            match self.maker.as_mut().map_or(Press::Refused(Refusal::NoTrack), |maker| maker.press(latest)) {
                Press::Started => {
                    if self.history.give(&mut self.lead) {
                        self.lead.held = Some(hands.held());
                        self.lead.aids = raw.aids;
                        self.lead.is_automatic = raw.is_automatic;
                        self.lead.place = latest.place.unwrap_or(self.lead.place);
                        self.lead.speed = latest.body.velocity.length();
                        self.lead.gear = latest.gear;
                    }
                    self.begin_piece(latest, notes);
                    PracticeNote::Started
                }
                Press::Made(made) => {
                    self.end_piece(notes);
                    let drill = Drill::new(made, self.lead.inputs.len() as u32);
                    (self.lesson, self.follows) = (0, Follows::Anew);
                    self.drill = Some(if self.is_shown { drill.with_first_to_beat() } else { drill });
                    PracticeNote::Made(*drill.last(), self.beginning())
                }
                Press::Refused(why) => PracticeNote::Refused(why),
                Press::Ignored => return false,
            }
        };
        notes.push(Note::Practice(note));
        matches!(note, PracticeNote::Made(..))
    }

    // In an exercise.

    pub(super) fn is_on(&self) -> bool {
        self.drill.is_some()
    }

    /// Aids and automatic shifting stay as they were, or the attempts couldn't be compared.
    pub(super) fn as_at_the_start(&self, raw: &RawInput) -> RawInput {
        RawInput { aids: self.lead.aids, is_automatic: self.lead.is_automatic, ..*raw }
    }

    /// What the car gets in this tick.
    pub(super) fn control(&mut self, raw: &RawInput, hands: &mut Hands, latest: &Snapshot) -> ControlInput {
        self.ticks += 1;
        self.own = None;
        let held = self.drill.as_ref().map_or(GOES_OVER, |drill| drill.held());
        match self.drill.as_ref().map(|drill| drill.stage()) {
            Some(Stage::LeadIn { left }) => {
                self.own = Some(hands.follow(raw, latest));
                let at = self.lead.inputs.len().saturating_sub(left as usize);
                self.lead.inputs.get(at).copied().unwrap_or(ControlInput::NONE)
            }
            // Also if the attempt is over by then.
            Some(_) if raw.source == Source::Wheel && held < GOES_OVER => {
                let to = hands.control(raw, latest);
                let from = self.lead.inputs.last().copied().unwrap_or(to);
                let share = (held + 1) as f64 / GOES_OVER as f64;
                ControlInput {
                    steering: blend(from.steering, to.steering, share),
                    throttle: blend(from.throttle, to.throttle, share),
                    brake: blend(from.brake, to.brake, share),
                    ..to
                }
            }
            _ => hands.control(raw, latest),
        }
    }

    pub(super) fn after(&mut self, seen: &Snapshot, notes: &mut Vec<Note>) -> Next {
        let Some(drill) = &mut self.drill else { return Next::Nothing };
        let was_driving = matches!(drill.stage(), Stage::Driving { .. });
        let (next, ticks) = (drill.after(seen), drill.held());
        if was_driving {
            self.sampler.tick(&sample(ticks, seen), &mut |sample, is_break| notes.push(Note::Piece { sample: *sample, is_break }));
        }
        match next {
            Next::HandOver => self.begin_piece(seen, notes),
            Next::Over(_) => self.end_piece(notes),
            _ => {}
        }
        next
    }

    pub(super) fn fault(&mut self) -> Next {
        self.drill.as_mut().map_or(Next::Nothing, |drill| drill.fault())
    }

    /// After a fault the car stays where it is, and time goes on in place of its ticks.
    pub(super) fn is_stuck(&self) -> bool {
        self.drill.as_ref().is_some_and(|drill| drill.is_stuck())
    }

    pub(super) fn wait(&mut self) -> Next {
        self.drill.as_mut().map_or(Next::Nothing, |drill| drill.wait())
    }

    /// From the next tick on the driver has the car, with hands that remember what they did in the first drive.
    pub(super) fn hand_over(&mut self, hands: &mut Hands, raw: &RawInput) {
        self.own = None;
        if let Some(held) = &self.lead.held {
            hands.go_back_to(held, raw);
        }
    }

    /// The state in which the lead-in begins, and its first input.
    pub(super) fn begin_attempt(&mut self, notes: &mut Vec<Note>) -> Option<(State, ControlInput)> {
        if let Some(outcome) = self.drill.as_mut()?.again() {
            notes.push(Note::Practice(PracticeNote::Attempt(outcome)));
        }
        self.own = None;
        Some((self.lead.state, self.lead.inputs.first().copied().unwrap_or(ControlInput::NONE)))
    }

    pub(super) fn begins_again_after_a_pause(&self) -> bool {
        self.drill.as_ref().is_some_and(|drill| drill.begins_again_after_a_pause())
    }

    pub(super) fn end(&mut self) {
        self.drill = None;
        self.own = None;
    }

    /// Goes on with an exercise that is ready to begin, and says how the first drive through it went. Its history counts as
    /// little as that of this drive, since the car is put somewhere else after an exercise.
    pub(super) fn take_over(&mut self, ready: Practice) -> Option<Outcome> {
        let before = self.drill;
        *self = Practice { ticks: self.ticks, is_shown: false, ..ready };
        let first = self.drill.as_ref().map(|drill| *drill.last());
        match (before, self.follows) {
            (Some(before), Follows::CountsOn | Follows::Varies) => {
                self.drill = self.drill.map(|drill| drill.going_on(&before, self.follows == Follows::Varies));
            }
            // There is nothing that it could be a variant of.
            _ => self.follows = Follows::Anew,
        }
        first
    }

    // In both.

    /// Whether a steering wheel may have a force.
    pub(super) fn has_force(&self) -> bool {
        self.drill.as_ref().is_none_or(|drill| drill.has_force())
    }

    pub(super) fn ticks(&self) -> u64 {
        self.ticks
    }

    pub(super) fn now(&self) -> PracticeNow {
        let Some(drill) = &self.drill else {
            let progress = self.maker.as_ref().and_then(|maker| maker.progress());
            return progress.map_or(PracticeNow::Off, |progress| PracticeNow::Started { progress });
        };
        PracticeNow::On(ExerciseNow {
            stage: drill.stage(),
            number: drill.count(),
            lead: self.lead.inputs.len() as u32,
            length: drill.length(),
            progress: drill.progress(),
            best: drill.best(),
            last: *drill.last(),
            own: self.own,
            has_other_hands: matches!(drill.stage(), Stage::LeadIn { .. }) || drill.held() < GOES_OVER,
            held: drill.held(),
            aids: self.lead.aids,
            is_automatic: self.lead.is_automatic,
            start: self.lead.start(),
            lesson: self.lesson,
        })
    }
}

/// Of a drive through the piece, so many ticks after its start. Laps mean nothing in it, and nobody asks who shifted.
fn sample(ticks: u64, seen: &Snapshot) -> Sample {
    Sample { time: ticks, snapshot: *seen, lap: Lap::None, is_automatic: false }
}
