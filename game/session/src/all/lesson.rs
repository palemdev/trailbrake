//! An exercise out of a recording: a piece of a lap or a drive that somebody watches.
//!
//! The recording is driven again without a picture, and `Practice` hears of it as if it were driven now. Where the watched
//! moments come by, its button is pressed. So the rules are those of a drive, and the state at the start is that of the
//! recorded drive, to the last bit.
//!
//! It can also come out of a drive that the computer's driver did just for it, which `approach` makes.

use exercise::{Forgotten, Refusal};
use replay::{CarFile, FileHash, Jump, Played, Player, Recording};
use sim::{Car, Observer, State};
use tb_types::{ControlInput, RawInput, Road, Snapshot};

use super::course::Course;
use super::hands::Hands;
use super::notes::Note;
use super::practice::{ExerciseNow, Follows, Practice, PracticeNote, PracticeNow};
use super::runner::Prepared;

/// A moment of a recorded drive, as a path shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// `Sample::snapshot` at a whole tick.
    pub snapshot: Snapshot,
    /// Recordings don't say it.
    pub is_automatic: bool,
}

/// A path is good to a millimetre. In m.
const SAME_PLACE: f64 = 0.05;
/// How often `is_wanted` is asked, in ticks.
const ASKS_EVERY: u64 = 1000;

impl Spot {
    /// The count of ticks begins anew with each reset, so the place counts too.
    fn is_at(&self, seen: &Snapshot) -> bool {
        seen.tick == self.snapshot.tick && (seen.body.position - self.snapshot.body.position).length() < SAME_PLACE
    }
}

/// Why a piece of a recording can't be practised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoLesson {
    /// This recording doesn't have that moment.
    NotThere,
    OtherTrack,
    /// It was driven with another car than the present one.
    OtherCar,
    Refused(Refusal),
    Forgotten(Forgotten),
    /// Nobody wants it any more.
    GivenUp,
}

/// An exercise that is ready to begin, with the car and the setup of that drive.
#[derive(Clone)]
pub struct Lesson {
    pub(super) car: Prepared,
    pub(super) practice: Practice,
    /// The samples of the first drive.
    pub(super) first: Vec<Note>,
}

/// A drive of the computer's driver through a piece.
pub struct Shown<'a> {
    pub state: State,
    /// One for each tick from that state on.
    pub inputs: &'a [ControlInput],
    /// The piece begins after so many ticks, and is so long, in m along the track.
    pub start: usize,
    pub length: f64,
    /// For the attempts.
    pub is_automatic: bool,
}

impl Lesson {
    /// Out of a drive that was made for it, with a car that has to be valid. Its time stays the one to beat until an attempt
    /// is quicker.
    pub fn of_a_show<C: Course>(car: Car, file: Option<CarFile>, course: &C, shown: &Shown) -> Result<Lesson, NoLesson> {
        let Some(prepared) = Prepared::of(car, file, course.weather()) else { return Err(NoLesson::OtherCar) };
        let car = &prepared.car;
        let mut state = shown.state;
        let mut practice = Practice::of_a_show(course.laps(), &state);
        let mut hands = Hands::new(&sim::info_in(car, course.weather()));
        let mut observer = Observer::new(car);
        let mut seen = observer.begin(car, course, &state);
        let mut notes = Vec::new();
        for (tick, input) in shown.inputs.iter().enumerate() {
            let before = seen;
            practice.keep(&state, input);
            let Ok(feedback) = sim::step(car, course, &mut state, input) else { return Err(NoLesson::NotThere) };
            seen = observer.after(car, course, &state, input, &feedback);
            hands.copy(input, &before);
            let raw = RawInput { aids: input.aids, is_automatic: shown.is_automatic, ..RawInput::NONE };
            practice.see(&seen, &raw, &mut notes);
            let is_end = matches!(practice.now(), PracticeNow::Started { progress } if progress >= shown.length);
            if tick + 1 != shown.start && !is_end {
                continue;
            }
            let is_made = practice.press(&seen, &raw, &hands, &mut notes);
            if let Some(Note::Practice(PracticeNote::Refused(why))) = notes.last() {
                return Err(NoLesson::Refused(*why));
            }
            if is_made {
                notes.retain(|note| matches!(note, Note::Piece { .. }));
                return Ok(Lesson { car: prepared, practice, first: notes });
            }
        }
        Err(NoLesson::NotThere)
    }

    /// `ExerciseNow` shows this number, so that whoever gave several lessons knows which one has begun.
    pub fn numbered(mut self, number: u32) -> Lesson {
        self.practice.set_lesson(number);
        self
    }

    /// For one that waits for the end of an attempt. Without this, its attempts are counted from 1.
    pub fn following(mut self, follows: Follows) -> Lesson {
        self.practice.set_follows(follows);
        self
    }

    /// Only its rolling start: soon after the driver has got the car, the exercise ends, and the drive goes on from there with
    /// the same car.
    pub fn letting_go(mut self) -> Lesson {
        self.practice.set_way_in();
        self
    }

    /// The driver keeps the car for so many ticks more after each attempt.
    pub fn resting(mut self, ticks: u32) -> Lesson {
        self.practice.rest_for(ticks);
        self
    }

    /// How it stands before its first attempt.
    pub fn now(&self) -> Option<ExerciseNow> {
        if let PracticeNow::On(now) = self.practice.now() { Some(now) } else { None }
    }

    /// The car's file with its setup. `None` if it is too long for a recording.
    pub fn file(&self) -> Option<&CarFile> {
        self.car.file.as_ref()
    }

    /// The piece goes `from` one moment `to` a later one. `suits` says whether a car's file is one of the present car. This
    /// takes about 15 s for an hour of driving.
    pub fn find<C: Course>(
        recording: Recording,
        track: FileHash,
        course: C,
        (from, to): (&Spot, &Spot),
        suits: impl Fn(&CarFile) -> bool,
        is_wanted: impl Fn() -> bool,
    ) -> Result<Lesson, NoLesson> {
        let mut file = recording.header().car.clone();
        let (laps, weather) = (course.laps().cloned(), course.weather());
        let Ok(mut player) = Player::new(recording, track, course) else { return Err(NoLesson::OtherTrack) };
        let mut practice = Practice::new(laps.as_ref(), player.state());
        let mut hands = Hands::new(&sim::info_in(player.car(), weather));
        let mut notes = Vec::new();
        let mut is_begun = false;
        // The first reason counts, but the search goes on: two runs from the start can be the same for a while, and attempts of
        // an exercise come by there again.
        let mut why = NoLesson::NotThere;
        let mut blame = |reason| if why == NoLesson::NotThere { why = reason };
        loop {
            let (state, before) = (*player.state(), *player.latest());
            let Some(played) = player.advance() else { break };
            if player.ticks() % ASKS_EVERY == 0 && !is_wanted() {
                return Err(NoLesson::GivenUp);
            }
            if played != Played::Tick(Ok(())) {
                if let Played::Jump(Jump::Reload(next)) = played {
                    file = next;
                }
                hands = Hands::new(&sim::info_in(player.car(), weather));
                practice.put(&mut notes);
                notes.clear();
                if is_begun {
                    blame(NoLesson::Forgotten(Forgotten::Put));
                }
                is_begun = false;
                continue;
            }
            let seen = *player.latest();
            practice.keep(&state, &seen.control);
            hands.copy(&seen.control, &before);
            // Changes of the automatic aren't in the recording, so they are looked for at the end.
            let raw = RawInput { aids: seen.control.aids, is_automatic: from.is_automatic, ..RawInput::NONE };
            practice.see(&seen, &raw, &mut notes);
            if is_begun {
                if let Some(Note::Practice(PracticeNote::Forgotten(reason))) = notes.last() {
                    blame(NoLesson::Forgotten(*reason));
                    is_begun = false;
                    continue;
                }
                if !to.is_at(&seen) {
                    continue;
                }
                if to.is_automatic != from.is_automatic {
                    return Err(NoLesson::Forgotten(Forgotten::Changed));
                }
                if !practice.press(&seen, &raw, &hands, &mut notes) {
                    // Also if it is so soon that a press would be ignored.
                    return Err(NoLesson::Refused(Refusal::TooClose));
                }
                notes.retain(|note| matches!(note, Note::Piece { .. }));
                let Some(car) = Prepared::of(player.car().clone(), Some(file), weather) else { return Err(NoLesson::OtherCar) };
                return Ok(Lesson { car, practice, first: notes });
            }
            if from.is_at(&seen) {
                if !suits(&file) {
                    blame(NoLesson::OtherCar);
                    continue;
                }
                notes.clear();
                practice.press(&seen, &raw, &hands, &mut notes);
                match notes.last() {
                    Some(Note::Practice(PracticeNote::Refused(reason))) => blame(NoLesson::Refused(*reason)),
                    _ => is_begun = true,
                }
            }
        }
        Err(why)
    }
}
