//! What happened, for whoever keeps paths and laps: every sample, jump and finished lap, in order. The car's thread
//! writes it down, and the main thread fetches it once a frame. `Session::read` only says how things are now, so two
//! laps with the same time look like one there.

use tb_types::{Aids, Lap, LapTimes, RawInput, Snapshot};
use timing::{Details, Splits};
use trace::{Sample, Sampler, EVERY};

use super::practice::PracticeNote;
use super::tape::Jump;

/// For 10 s without anybody fetching them, with some room for walls.
const MOST_SAMPLES: usize = 700;
/// For what isn't a sample.
const ROOM: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Note {
    /// The car is somewhere else, and its next sample says where. After `Jump::Start` a new drive begins, and after
    /// `Jump::Reload` it is another car.
    Jump(Jump),
    /// For `trace::Recorder::push`. There is a break before it after each jump, and where samples were lost because
    /// nobody fetched them.
    Sample { sample: Sample, is_break: bool },
    /// It ended with the sample before this note.
    Lap(Lapped),
    /// The car hit a wall, however lightly.
    Hit(Hit),
    /// About an exercise. While one runs there are no other notes, so its attempts are neither in the drive nor laps.
    Practice(PracticeNote),
}

/// What came within a tenth of a second is one hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// The fastest that the body closed on the wall in m/s.
    pub speed: f64,
    /// Along the track in m, where the car was then.
    pub distance: Option<f64>,
}

/// In m/s. Below it the car leans on a wall.
const LEAST_HIT: f64 = 0.5;
/// In ticks.
const HIT_LASTS: u64 = 100;

/// A lap that got a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lapped {
    /// `Sample::time` as it ended. It began `ticks` earlier.
    pub end: u64,
    pub ticks: u64,
    pub splits: Splits,
    pub is_valid: bool,
    /// Those that were on in any of its ticks.
    pub aids: Aids,
    /// Gears changed by themselves in any of its ticks.
    pub is_automatic: bool,
}

/// How the car is after a tick or a jump.
#[derive(Clone, Copy)]
pub(super) struct Moment<'a> {
    /// In ticks of the drive, without those of exercises.
    pub(super) time: u64,
    pub(super) snapshot: &'a Snapshot,
    pub(super) laps: Option<LapTimes>,
    pub(super) details: Details,
    pub(super) raw: &'a RawInput,
}

impl Moment<'_> {
    fn sample(&self) -> Sample {
        Sample {
            time: self.time,
            snapshot: *self.snapshot,
            lap: self.laps.map_or(Lap::None, |laps| laps.lap),
            is_automatic: self.raw.is_automatic,
        }
    }
}

/// On the car's thread.
pub(super) struct Notebook {
    sampler: Sampler,
    /// Not published yet: a few at most.
    pub(super) fresh: Vec<Note>,
    /// What the present lap was driven with so far.
    aids: Aids,
    is_automatic: bool,
    /// How many laps had a time by the last tick.
    laps: u64,
    /// One that isn't over yet, and when it began.
    hit: Option<(u64, Hit)>,
}

impl Notebook {
    pub(super) fn new() -> Notebook {
        Notebook {
            sampler: Sampler::new(EVERY),
            fresh: Vec::with_capacity(16),
            aids: Aids::NONE,
            is_automatic: false,
            laps: 0,
            hit: None,
        }
    }

    pub(super) fn jump(&mut self, why: Jump, now: &Moment<'_>) {
        // The last tick before the jump belongs before the note of it.
        let fresh = &mut self.fresh;
        self.sampler.finish(&mut |sample, is_break| fresh.push(Note::Sample { sample: *sample, is_break }));
        fresh.push(Note::Jump(why));
        self.sampler.jump(&now.sample(), &mut |sample, is_break| fresh.push(Note::Sample { sample: *sample, is_break }));
        self.laps = now.details.laps;
        self.forget_the_lap();
    }

    pub(super) fn tick(&mut self, now: &Moment<'_>) {
        let fresh = &mut self.fresh;
        self.sampler.tick(&now.sample(), &mut |sample, is_break| fresh.push(Note::Sample { sample: *sample, is_break }));
        let aids = now.snapshot.control.aids;
        self.aids.has_abs |= aids.has_abs;
        self.aids.has_traction_control |= aids.has_traction_control;
        self.is_automatic |= now.raw.is_automatic;
        self.feel_walls(now);
        let Some(laps) = now.laps else { return };
        if now.details.laps != self.laps {
            self.laps = now.details.laps;
            if let Some(last) = laps.last {
                self.fresh.push(Note::Lap(Lapped {
                    end: now.time,
                    ticks: last.ticks,
                    splits: now.details.last,
                    is_valid: last.is_valid,
                    aids: self.aids,
                    is_automatic: self.is_automatic,
                }));
            }
        }
        if matches!(laps.lap, Lap::Timed { ticks: 0, .. }) {
            self.forget_the_lap();
        }
    }

    fn feel_walls(&mut self, now: &Moment<'_>) {
        if let Some((since, hit)) = self.hit {
            if now.time >= since + HIT_LASTS {
                self.fresh.push(Note::Hit(hit));
                self.hit = None;
            }
        }
        let speed = now.snapshot.wall_speed;
        if speed > self.hit.map_or(LEAST_HIT, |(_, hit)| hit.speed) {
            let since = self.hit.map_or(now.time, |(since, _)| since);
            self.hit = Some((since, Hit { speed, distance: now.snapshot.place.map(|place| place.distance) }));
        }
    }

    /// The drive is over, so the last tick counts too, and a hit just before it.
    pub(super) fn finish(&mut self) {
        if let Some((_, hit)) = self.hit.take() {
            self.fresh.push(Note::Hit(hit));
        }
        let fresh = &mut self.fresh;
        self.sampler.finish(&mut |sample, is_break| fresh.push(Note::Sample { sample: *sample, is_break }));
    }

    fn forget_the_lap(&mut self) {
        self.aids = Aids::NONE;
        self.is_automatic = false;
    }
}

/// Between the threads. It takes its memory at once, so that the car's thread never waits for any.
pub(super) struct Mailbox {
    notes: Vec<Note>,
    samples: usize,
    /// A sample was thrown away, and none came after it.
    has_gap: bool,
}

impl Mailbox {
    pub(super) fn new() -> Mailbox {
        Mailbox { notes: Vec::with_capacity(MOST_SAMPLES + ROOM), samples: 0, has_gap: false }
    }

    /// Takes them out of `fresh`. If nobody fetches them, samples are lost first, and laps last.
    pub(super) fn put(&mut self, fresh: &mut Vec<Note>) {
        for note in fresh.iter() {
            match *note {
                Note::Sample { sample, is_break } => {
                    if self.samples >= MOST_SAMPLES {
                        self.has_gap = true;
                        continue;
                    }
                    self.samples += 1;
                    self.notes.push(Note::Sample { sample, is_break: is_break || self.has_gap });
                    self.has_gap = false;
                }
                // Many of them mustn't leave a lap without room.
                Note::Hit(_) if self.notes.len() - self.samples >= ROOM / 2 => {}
                other => {
                    if self.notes.len() - self.samples < ROOM {
                        self.notes.push(other);
                    }
                }
            }
        }
        fresh.clear();
    }

    #[cfg(test)]
    pub(super) fn notes(&self) -> &Vec<Note> {
        &self.notes
    }

    /// Swaps them for `empty`, which has to come from `emptied`.
    pub(super) fn swap(&mut self, empty: &mut Vec<Note>) {
        std::mem::swap(&mut self.notes, empty);
        self.samples = 0;
    }
}

/// Outside the lock, since it may take memory.
pub(super) fn emptied(notes: &mut Vec<Note>) {
    notes.clear();
    notes.reserve(MOST_SAMPLES + ROOM);
}
