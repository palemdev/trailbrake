//! Starts on their way, each on a thread of its own.

use coach::{Exercise, Start};
use content::files::{making, Making};
use content::starts::Unmade;
use laps::{Film, Opening, Playing};
use session::{Lesson, NoLesson, Spot};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tb_types::DT;
use telling::practice;

use super::{ExerciseNow, Host, Present};

/// Holds as long as somebody has it.
pub struct Wished(Arc<AtomicBool>);

impl Drop for Wished {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

/// `make` is asked to end early once nobody has the `Wished` any more.
fn wished<T: Send + 'static>(make: impl FnOnce(&dyn Fn() -> bool) -> T + Send + 'static) -> (Making<T>, Wished) {
    let is_wanted = Arc::new(AtomicBool::new(true));
    let wish = Wished(is_wanted.clone());
    (making(move || make(&|| is_wanted.load(Ordering::Relaxed))), wish)
}

/// Looks for an exercise in a recording, and ends early if this is dropped.
pub struct Search {
    making: Making<Result<Lesson, NoLesson>>,
    /// The number of the car that it is for.
    pub car: u64,
    _wish: Wished,
}

impl Search {
    pub fn new(car: u64, find: impl FnOnce(&dyn Fn() -> bool) -> Result<Lesson, NoLesson> + Send + 'static) -> Search {
        let (making, _wish) = wished(find);
        Search { making, car, _wish }
    }

    pub fn is_done(&self) -> bool {
        self.making.is_done()
    }

    /// Waits for it. The outer result fails if the thread did.
    pub fn take(self) -> Result<Result<Lesson, NoLesson>, String> {
        self.making.take()
    }
}

pub(super) const BUSY: &str = "The disk is busy.";

/// Why there are no starts.
pub(super) enum WhyNot {
    /// In words for the agent.
    Told(String),
    /// The disk has too much to do for now.
    Busy,
    /// By so much faster, in m/s, it can't be driven.
    Faster(Unmade, f64),
}

pub(super) enum Task {
    /// The lap is on its way from the disk, and the times are those of the piece in s.
    Opening { opening: Opening, lap: String, from: f64, to: f64 },
    Recorded(Search),
    Driven { making: Making<Result<Vec<Lesson>, String>>, _wish: Wished },
    Faster { making: Making<Result<Vec<Lesson>, Unmade>>, by: f64, _wish: Wished },
}

/// What came of looking at a task.
pub(super) enum Passed {
    Still(Task),
    Done(Result<Vec<Lesson>, WhyNot>),
}

fn told<T>(why: &str) -> Result<T, String> {
    Err(String::from(why))
}

impl Task {
    /// The starts of an exercise of the agent's.
    pub(super) fn of(host: &mut impl Host, exercise: &Exercise) -> Result<Task, String> {
        if let Start::Piece { lap, from, to } = &exercise.start {
            let (laps, store) = host.laps();
            match laps.list().lines.iter().find(|line| line.name == *lap) {
                None => return Err(format!("There is no lap {lap} of this track and car.")),
                Some(line) if !line.is_current => {
                    return told("The driving, the car or the track has changed since that lap. Set a start by its place.");
                }
                Some(_) => {}
            }
            return match laps.film(store, lap) {
                Ok(film) => Task::of_film(host, film, lap, *from, *to),
                Err(opening) => Ok(Task::Opening { opening, lap: lap.clone(), from: *from, to: *to }),
            };
        }
        let Some(ground) = host.ground() else { return told("There is no track.") };
        let (usual, exercise) = (host.usual(), exercise.clone());
        let (making, _wish) = wished(move |is_wanted| ground.of_plan(&exercise, &usual, is_wanted));
        Ok(Task::Driven { making, _wish })
    }

    fn of_film(host: &impl Host, film: Film, lap: &str, from: f64, to: f64) -> Result<Task, String> {
        let mut playing = Playing::new(film);
        let length = playing.length() * DT;
        if to > length {
            return Err(format!("That lap is only {length:.3} s long."));
        }
        let mut spot = |seconds: f64| {
            playing.leap((seconds / DT).round());
            let seen = playing.around().1;
            Spot { snapshot: seen.snapshot, is_automatic: seen.is_automatic }
        };
        let (from, to) = (spot(from), spot(to));
        host.search_for(lap, from, to).map(Task::Recorded).ok_or_else(|| String::from("There is no track."))
    }

    /// The same starts as these, by so much faster in m/s. `None` without a track.
    pub(super) fn faster(host: &impl Host, present: &Present, by: f64) -> Option<Task> {
        let mut ground = host.ground()?;
        if let Some(file) = &present.car {
            ground.car = String::from(file.text());
        }
        let before: Vec<ExerciseNow> = present.slowest.clone();
        let (making, _wish) = wished(move |is_wanted| ground.faster(&before, by, is_wanted));
        Some(Task::Faster { making, by, _wish })
    }

    fn is_done(&self) -> bool {
        match self {
            // The disk is asked anew each time.
            Task::Opening { .. } => true,
            Task::Recorded(search) => search.is_done(),
            Task::Driven { making, .. } => making.is_done(),
            Task::Faster { making, .. } => making.is_done(),
        }
    }

    /// Goes on with it. It waits for its end if `is_hurried`.
    pub(super) fn pass(self, host: &mut impl Host, is_hurried: bool) -> Passed {
        if !is_hurried && !self.is_done() {
            return Passed::Still(self);
        }
        let made = match self {
            Task::Opening { mut opening, lap, from, to } => match opening.take() {
                None if opening.put_off().is_some() => return Passed::Done(Err(WhyNot::Busy)),
                None => return Passed::Still(Task::Opening { opening, lap, from, to }),
                Some(Err(why)) => Err(format!("That lap can't be read: {why}")),
                Some(Ok(film)) => match Task::of_film(host, film, &lap, from, to) {
                    Ok(task) => return Passed::Still(task),
                    Err(why) => Err(why),
                },
            },
            Task::Recorded(search) => search.take().and_then(|found| match found {
                Ok(lesson) => Ok(vec![lesson]),
                Err(NoLesson::NotThere) => told("The recording of that lap is gone. Set a start by its place."),
                Err(why) => Err(format!("{} ({why:?})", practice::why_not(why))),
            }),
            // The wish has to live until the end, or the driver gives up.
            Task::Driven { making, _wish } => making.take().and_then(|made| made),
            Task::Faster { making, by, _wish } => {
                return Passed::Done(match making.take() {
                    Ok(made) => made.map_err(|why| WhyNot::Faster(why, by)),
                    Err(why) => Err(WhyNot::Told(why)),
                });
            }
        };
        Passed::Done(made.map_err(WhyNot::Told))
    }
}
