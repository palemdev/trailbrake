//! An exercise: the present attempt against the best one, or before there is one against the drive that the exercise was
//! made from.

use exercise::{End, Outcome, Reason, Stage};
use session::{ExerciseNow, PracticeNote};
use std::sync::Arc;
use tb_types::Snapshot;
use timing::Pace;
use trace::{Path, Recorder, Sample, View};

use super::race::{gap, ghost_at};

/// A drive through the piece, and its path from the start on.
struct Best {
    number: u32,
    ticks: u64,
    path: Path,
    pace: Pace,
}

/// How long a drive took from one place of the piece to another, in ticks, and how slow it was in between, in m/s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub ticks: f64,
    pub slowest: f64,
}

/// A drive through the piece, to compare it place by place.
struct Passage {
    pace: Pace,
    /// The place in m after the start, and the speed there.
    speeds: Vec<(f64, f64)>,
}

impl Passage {
    fn of(places: &[(f64, u64, f64)], length: f64) -> Option<Passage> {
        let start = places.first()?.0;
        let pace = Pace::of_piece(length, places.iter().map(|place| (place.0, place.1)))?;
        // The start line may be in the piece, and the car may begin a little before it.
        let after = |place: f64| place - start - length * ((place - start) / length - 0.25).round();
        Some(Passage { pace, speeds: places.iter().map(|place| (after(place.0), place.2)).collect() })
    }

    fn stretches(&self, borders: &[f64]) -> Vec<Stretch> {
        borders.windows(2).map(|ends| {
            let speeds = self.speeds.iter().filter(|(place, _)| *place >= ends[0] && *place <= ends[1]);
            let slowest = speeds.map(|(_, speed)| *speed).fold(f64::INFINITY, f64::min);
            Stretch { ticks: self.pace.ticks_at(ends[1]) - self.pace.ticks_at(ends[0]), slowest }
        }).collect()
    }
}

/// The attempt that the last reading was in.
struct Present {
    number: u32,
    best: Option<Arc<Best>>,
    view: Option<View>,
    gap: Option<(u64, f64)>,
}

pub(super) struct Piece {
    /// The drive through it that isn't over yet, or that nobody finished.
    recorder: Recorder,
    /// Where the car was in it: the place along the track in m, the ticks since it began, and the speed in m/s.
    places: Vec<(f64, u64, f64)>,
    best: Option<Arc<Best>>,
    /// The first drive from the present start, and the last attempt with its number.
    first: Option<Passage>,
    last: Option<(u32, Passage)>,
    present: Option<Present>,
    /// Which exercise it is, see `Beginning`.
    lesson: u32,
    /// Those that ended since somebody last took them.
    ended: Vec<Ended>,
}

/// An attempt that is over: of which exercise, its number there, and its path.
pub(super) type Ended = (u32, u32, Path);

/// So many wait for whoever takes them.
const MOST_ENDED: usize = 4;

/// What a frame shows of it.
pub(super) struct Compared {
    pub(super) gap: Option<f64>,
    /// The number of the drive that this one goes against, and its time.
    pub(super) against: Option<(u32, u64)>,
    pub(super) ghost: Option<(Snapshot, f64)>,
}

impl Piece {
    pub(super) fn new() -> Piece {
        Piece { recorder: Recorder::new(), places: Vec::new(), best: None, first: None, last: None, present: None, lesson: 0, ended: Vec::new() }
    }

    /// A sample of a drive through the piece, which begins at 0. After a break it is of no use any more, and mustn't be joined
    /// to one that was given up before.
    pub(super) fn see(&mut self, sample: &Sample, is_break: bool) {
        if sample.time == 0 || is_break {
            self.recorder = Recorder::new();
            self.places.clear();
        }
        self.recorder.push(sample, is_break);
        if let Some(place) = sample.snapshot.place {
            self.places.push((place.distance, sample.time, sample.snapshot.body.velocity.length()));
        }
    }

    /// `length` is that of the track once round.
    pub(super) fn hear(&mut self, note: &PracticeNote, length: f64) {
        match note {
            PracticeNote::Made(outcome, now) => {
                self.best = None;
                self.present = None;
                self.lesson = now.lesson;
                self.last = None;
                self.first = Passage::of(&self.places, length);
                self.end(outcome, length);
            }
            PracticeNote::Attempt(outcome) => {
                self.last = Passage::of(&self.places, length).map(|passage| (outcome.number, passage));
                self.end(outcome, length);
            }
            // The last attempt may have ended just before it.
            PracticeNote::Ended | PracticeNote::Broke => *self = Piece { ended: std::mem::take(&mut self.ended), ..Piece::new() },
            _ => {}
        }
    }

    fn end(&mut self, outcome: &Outcome, length: f64) {
        let recorder = std::mem::replace(&mut self.recorder, Recorder::new());
        let places = std::mem::take(&mut self.places);
        let whole = recorder.path().filter(|path| path.start() == 0);
        if let Some(path) = whole.clone().filter(|_| self.ended.len() < MOST_ENDED) {
            self.ended.push((self.lesson, outcome.number, path));
        }
        if !outcome.is_best {
            return;
        }
        // A path without its beginning can't be driven against, and the best one before it isn't the best any more.
        let ticks = outcome.mark.ticks;
        let path = whole.filter(|path| path.end() >= ticks);
        let pace = Pace::of_piece(length, places.into_iter().map(|place| (place.0, place.1)));
        self.best = path.zip(pace).map(|(path, pace)| Arc::new(Best { number: outcome.number, ticks, path, pace }));
    }

    pub(super) fn take_ended(&mut self) -> Vec<Ended> {
        std::mem::take(&mut self.ended)
    }

    /// How the attempt of this number, if it was the last one, and the first drive from its start got from each of these places
    /// to the next. They are in m after the start, and rise.
    pub(super) fn stretches(&self, number: u32, borders: &[f64]) -> Option<(Vec<Stretch>, Vec<Stretch>)> {
        let (_, last) = self.last.as_ref().filter(|(last, _)| *last == number)?;
        Some((last.stretches(borders), self.first.as_ref()?.stretches(borders)))
    }

    /// The ghost sets off so many ticks before the driver, waits at the start until then, and loses that again until the end.
    pub(super) fn follow(&mut self, now: &ExerciseNow, share: f64, head_start: f64) -> Compared {
        let left = if let Stage::LeadIn { left } = now.stage { Some(left as f64) } else { None };
        let shows_early = left.is_some() && head_start > 0.0;
        // The last result stays in the lead-in, but the ghost to come is chosen already.
        if !shows_early && (left.is_some() || now.number == 0) {
            self.present = None;
            return Compared { gap: None, against: self.best.as_ref().map(|best| (best.number, best.ticks)), ghost: None };
        }
        let number = now.number + u32::from(shows_early);
        if self.present.as_ref().is_none_or(|present| present.number != number) {
            // The notes can be ahead of the reading.
            let best = self.best.clone().filter(|best| best.number < number);
            let view = best.as_ref().map(|best| View::new(best.path.clone()));
            self.present = Some(Present { number, best, view, gap: None });
        }
        let nothing = Compared { gap: None, against: None, ghost: None };
        let Some(present) = &mut self.present else { return nothing };
        let (Some(best), Some(view)) = (&present.best, &mut present.view) else { return nothing };
        let ahead = head_start * (1.0 - now.progress / now.length.max(1.0)).clamp(0.0, 1.0);
        present.gap = match now.stage {
            Stage::Driving { ticks } => match (present.gap, gap(&present.gap, &best.pace, ticks, now.progress)) {
                (Some(before), Some(new)) if before.0 == new.0 => Some(before),
                (_, new) => new.map(|(turn, gap)| (turn, gap + ahead)),
            },
            // The result says it then.
            _ => None,
        };
        // The picture is between the last two ticks, and so is the ghost. After a fault there are no more ticks.
        let is_stuck = matches!(now.stage, Stage::Over { .. }) && now.last.end == End::Failed(Reason::Fault);
        let share = if is_stuck { 1.0 } else { share };
        let time = left.map_or(now.held as f64 + ahead, |left| head_start - left);
        let time = (time - 1.0 + share).max(0.0);
        Compared {
            gap: present.gap.map(|gap| gap.1),
            against: Some((best.number, best.ticks)),
            ghost: ghost_at(view, best.ticks, time),
        }
    }
}
