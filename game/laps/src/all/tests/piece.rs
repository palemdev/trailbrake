//! An exercise over the line of the ring: from 550 m on, for 100 m.

use exercise::{Braking, End, Keys, Mark, Outcome, Reason, Stage};
use session::{Beginning, ExerciseNow, Start, PracticeNote};

use super::*;

const FROM: f64 = 550.0;
const PIECE: f64 = 100.0;

fn outcome(number: u32, end: End, ticks: u64, is_best: bool) -> Outcome {
    let keys = Keys { braking: Braking::Never, lowest_speed: 0.0, last_speed: 0.0 };
    Outcome { number, end, mark: Mark { ticks, keys }, against: None, is_best }
}

struct Exercise {
    drive: Drive,
    number: u32,
    held: u64,
    /// The last result, and where the picture is between two ticks.
    last: Outcome,
    share: f64,
    head_start: f64,
}

impl Exercise {
    /// Made of a drive at 20 m/s.
    fn new() -> Exercise {
        let mut one = Exercise { drive: Drive::new(), number: 0, held: 0, last: outcome(0, End::Done, 0, false), share: 1.0, head_start: 0.0 };
        one.begin(0);
        one.go(20.0, PIECE);
        one.drive.notes.push(Note::Practice(PracticeNote::Made(outcome(0, End::Done, one.held, true), Beginning { lesson: 0, start: Start::NONE, is_variant: false })));
        one.look(Stage::Over { left: 1500 });
        one
    }

    fn begin(&mut self, number: u32) {
        (self.number, self.held, self.drive.way) = (number, 0, FROM);
        self.drive.latest = self.drive.snapshot(20.0, true);
        self.drive.sampler = Sampler::new(EVERY);
        self.note(true);
    }

    fn note(&mut self, is_first: bool) {
        let sample = Sample { time: self.held, snapshot: self.drive.latest, lap: Lap::None, is_automatic: false };
        let notes = &mut self.drive.notes;
        let mut keep = |sample: &Sample, is_break| notes.push(Note::Piece { sample: *sample, is_break });
        if is_first {
            self.drive.sampler.jump(&sample, &mut keep);
        } else {
            self.drive.sampler.tick(&sample, &mut keep);
        }
    }

    /// Until the car is so far from the start.
    fn go(&mut self, speed: f64, to: f64) {
        while self.drive.way < FROM + to - 1e-6 {
            self.held += 1;
            self.drive.way += speed * DT;
            self.drive.latest = self.drive.snapshot(speed, true);
            self.note(false);
        }
        let notes = &mut self.drive.notes;
        self.drive.sampler.finish(&mut |sample, is_break| notes.push(Note::Piece { sample: *sample, is_break }));
    }

    fn end(&mut self, end: End, is_best: bool) {
        self.drive.notes.push(Note::Practice(PracticeNote::Attempt(outcome(self.number, end, self.held, is_best))));
    }

    /// A frame, whose notes come after its reading.
    fn look(&mut self, stage: Stage) -> Shown {
        let now = ExerciseNow {
            stage,
            number: self.number,
            lead: 2500,
            length: PIECE,
            progress: self.drive.way - FROM,
            best: None,
            last: self.last,
            own: None,
            has_other_hands: false,
            held: self.held,
            aids: Aids::NONE,
            is_automatic: false,
            start: Start::NONE,
            lesson: 0,
        };
        let reading = Reading { laps: None, practice: PracticeNow::On(now), ..self.drive.reading(self.share) };
        let time = self.drive.now();
        self.drive.laps.hear(&self.drive.notes, &time);
        self.drive.notes.clear();
        self.drive.laps.follow_ahead(&reading, self.head_start)
    }

    fn drives(&mut self) -> Shown {
        self.look(Stage::Driving { ticks: self.held })
    }
}

/// How far the ghost is from the start, in m.
fn way_of(shown: &Shown) -> f64 {
    (ghost_of(shown).unwrap().distance - FROM).rem_euclid(LENGTH)
}

#[test]
fn an_attempt_goes_against_the_first_drive_and_then_the_best_attempt() {
    let mut one = Exercise::new();
    let shown = one.look(Stage::LeadIn { left: 100 });
    assert!(shown.ghost.is_none() && shown.gap.is_none() && shown.against == Some((Rival::Attempt(0), 5000)));
    // Twice as fast, so after 60 m the ghost is at 30 m, before the line, and got here 1.5 s later.
    one.begin(1);
    one.go(40.0, 60.0);
    let shown = one.drives();
    assert!(near(way_of(&shown), 30.0, 0.01) && near(shown.gap.unwrap(), -1500.0, 1.0));
    one.go(40.0, PIECE);
    one.end(End::Done, true);
    // It is the best one now, but this attempt goes on against the first drive. The result says how it went.
    let shown = one.look(Stage::Over { left: 1500 });
    assert!(near(way_of(&shown), 50.0, 0.01) && shown.gap.is_none() && shown.against == Some((Rival::Attempt(0), 5000)));
    let shown = one.look(Stage::LeadIn { left: 100 });
    assert!(shown.ghost.is_none() && shown.against == Some((Rival::Attempt(1), 2500)));
    // The agent gets both, each from its start to its end, and only once.
    let read = |(_, number, bytes): (u32, u32, Vec<u8>)| {
        let (head, path) = trace::file::read(&bytes).unwrap();
        assert!(head == "[attempt]\nweather = dry\n");
        (number, path.end())
    };
    assert!(one.drive.laps.take_attempts(|_| true).into_iter().map(read).eq([(0, 5000), (1, 2500)]));
    assert!(one.drive.laps.take_attempts(|_| true).is_empty());
    // Slower than that, and off the track. The ghost is through, rolls on and is gone.
    one.begin(2);
    one.go(20.0, 40.0);
    let shown = one.drives();
    assert!(near(way_of(&shown), 80.0, 0.01) && near(shown.gap.unwrap(), 1000.0, 1.0));
    one.go(20.0, 60.0);
    let (car, there) = one.drives().ghost.unwrap();
    assert!(near(car.place.unwrap().distance, 50.0, 0.1) && near(there, 0.5, 0.01));
    one.go(20.0, 80.0);
    assert!(one.drives().ghost.is_none());
    one.end(End::Failed(Reason::OffTrack), false);
    one.look(Stage::LeadIn { left: 100 });
    one.begin(3);
    assert!(one.drives().against == Some((Rival::Attempt(1), 2500)));
}

/// It waits at the start, sets off before the driver, and is where its time says at the end, so whoever is in front then has
/// beaten it. The gap says what one sees.
#[test]
fn a_ghost_with_a_head_start_is_ahead_until_it_is_caught() {
    let mut one = Exercise { head_start: 1000.0, ..Exercise::new() };
    for (left, way) in [(2000, 0.0), (1000, 0.0), (500, 10.0)] {
        assert!(near(way_of(&one.look(Stage::LeadIn { left })), way, 0.05), "{left}");
    }
    // As fast as the ghost was.
    one.begin(1);
    for (to, way) in [(1.0, 20.8), (50.0, 60.0), (90.0, 92.0)] {
        one.go(20.0, to);
        let shown = one.drives();
        assert!(near(way_of(&shown), way, 0.3) && near(shown.gap.unwrap(), 50.0 * (way - to), 25.0), "{to}: {shown:?}");
    }
}

/// One can end as the next exercise begins, and before anybody has asked for its path.
#[test]
fn an_attempt_stays_with_its_exercise() {
    let mut one = Exercise::new();
    one.begin(1);
    one.go(40.0, PIECE);
    one.end(End::Done, true);
    one.begin(0);
    one.go(20.0, PIECE);
    one.drive.notes.push(Note::Practice(PracticeNote::Made(outcome(0, End::Done, one.held, true), Beginning { lesson: 7, start: Start::NONE, is_variant: false })));
    one.look(Stage::Over { left: 1500 });
    one.drive.notes.push(Note::Practice(PracticeNote::Ended));
    one.look(Stage::Over { left: 1400 });
    let of = |(lesson, number, _): (u32, u32, Vec<u8>)| (lesson, number);
    assert!(one.drive.laps.take_attempts(|_| true).into_iter().map(of).eq([(0, 0), (0, 1), (7, 0)]));
}

/// Better none than one that isn't what the times are compared with.
#[test]
fn a_best_attempt_with_a_hole_has_no_ghost() {
    for is_begin in [false, true] {
        let mut one = Exercise::new();
        one.begin(1);
        one.go(40.0, PIECE);
        if is_begin {
            one.drive.notes.remove(0);
        } else if let Note::Piece { is_break, .. } = &mut one.drive.notes[60] {
            *is_break = true;
        }
        one.end(End::Done, true);
        assert!(one.look(Stage::LeadIn { left: 100 }).against.is_none());
        one.begin(2);
        let shown = one.drives();
        assert!(shown.ghost.is_none() && shown.gap.is_none() && shown.against.is_none());
    }
}

/// A first drive that failed is nothing to go against, and neither is anything from the exercise before.
#[test]
fn an_exercise_begins_without_the_ghost_of_another() {
    let mut one = Exercise::new();
    let failed = outcome(0, End::Failed(Reason::OffTrack), 5000, false);
    one.drive.notes.push(Note::Practice(PracticeNote::Made(failed, Beginning { lesson: 0, start: Start::NONE, is_variant: false })));
    one.look(Stage::LeadIn { left: 100 });
    one.begin(1);
    assert!(one.drives().against.is_none());
}

/// The first samples of a new drive are lost, and those of one that was given up are still there.
#[test]
fn a_drive_isnt_joined_to_one_that_was_given_up() {
    let mut one = Exercise::new();
    one.begin(1);
    one.go(20.0, 30.0);
    one.look(Stage::Driving { ticks: 1500 });
    one.begin(1);
    one.go(20.0, PIECE);
    one.drive.notes.remove(0);
    if let Note::Piece { is_break, .. } = &mut one.drive.notes[0] {
        *is_break = true;
    }
    one.end(End::Done, true);
    assert!(one.look(Stage::LeadIn { left: 100 }).against.is_none());
}

#[test]
fn after_a_fault_the_ghost_stands_still_too() {
    let mut one = Exercise::new();
    one.begin(1);
    one.go(40.0, 60.0);
    one.last = outcome(1, End::Failed(Reason::Fault), one.held, false);
    let ways = [0.0, 0.5, 1.0].map(|share| {
        one.share = share;
        way_of(&one.look(Stage::Over { left: 900 }))
    });
    assert!(ways[0] == ways[1] && ways[1] == ways[2]);
}

/// The line is 50 m after the start.
#[test]
fn an_attempt_is_compared_with_the_first_drive_place_by_place() {
    let mut one = Exercise::new();
    one.begin(1);
    one.go(20.0, 60.0);
    one.go(40.0, 80.0);
    one.go(10.0, PIECE);
    one.end(End::Done, false);
    one.look(Stage::Over { left: 1500 });
    let (own, first) = one.drive.laps.stretches(1, &[0.0, 60.0, 80.0, PIECE]).unwrap();
    for (found, (ticks, slowest)) in own.iter().zip([(3000.0, 20.0), (500.0, 40.0), (2000.0, 10.0)]) {
        assert!(near(found.ticks, ticks, 25.0) && near(found.slowest, slowest, 0.01), "{own:?}");
    }
    assert!(first.iter().zip([3000.0, 1000.0, 1000.0]).all(|(found, ticks)| near(found.ticks, ticks, 1.0) && near(found.slowest, 20.0, 0.01)), "{first:?}");
    // Only of the last one.
    assert!(one.drive.laps.stretches(0, &[0.0, 60.0]).is_none() && one.drive.laps.stretches(2, &[0.0, 60.0]).is_none());
}
