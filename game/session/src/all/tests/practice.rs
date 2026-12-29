//! Exercises in the session, on the made-up ring and with a wheel that is made up too.

use super::super::practice::{PracticeNote, PracticeNow};
use super::*;
use exercise::{End, Outcome, Reason, Stage as Step};

/// What the driver of the first drive does with the car as it is, in tick `tick` of the piece, which is below 0 before it.
type Driver = fn(&Snapshot, i64) -> RawInput;

/// Where the wheel has to be to stay in the middle of the ring, about 0.4 in the bend.
fn steering(car: &Snapshot) -> f64 {
    let place = car.place.unwrap();
    let angle = place.distance / RADIUS;
    let along = vec3(angle.cos(), angle.sin(), 0.0);
    0.4 - 0.25 * place.offset - 1.5 * along.cross(ahead(car)).z
}

/// Round the ring to the left at about 12 m/s, with hands and feet that move all the time.
pub(super) fn by_stick(car: &Snapshot, tick: i64) -> RawInput {
    let wave = (tick as f64 * 0.004).sin();
    let is_fast = car.body.velocity.length() > 12.0;
    RawInput {
        steering: steering(car) + 0.05 * wave,
        throttle: if is_fast { 0.1 } else { 0.5 + 0.2 * wave },
        brake: if is_fast && tick.rem_euclid(1700) < 200 { 0.15 } else { 0.0 },
        source: Source::Gamepad,
        aids: Aids::ALL,
        is_automatic: true,
        ..RawInput::NONE
    }
}

/// Taps, one after the other.
fn by_keys(car: &Snapshot, _: i64) -> RawInput {
    RawInput {
        steering: if steering(car) > 0.4 { 1.0 } else { 0.0 },
        throttle: if car.body.velocity.length() < 9.0 { 1.0 } else { 0.0 },
        source: Source::Keyboard,
        aids: ONLY_ABS,
        ..RawInput::NONE
    }
}

/// So long the driver goes before the start of the piece.
const BEFORE: i64 = 4000;
/// And through it.
pub(super) const THROUGH: i64 = 3000;

struct Drive {
    stage: Stage<Ring, Twin>,
    driver: Driver,
    /// What the driver did in each tick of the piece. In the attempts they do the same again, without looking.
    done: Vec<RawInput>,
    /// Presses that the devices have counted, as they would go on through everything.
    up: u32,
    down: u32,
}

impl Drive {
    fn step(&mut self, raw: RawInput) {
        self.stage.shared.orders.raw = RawInput { shift_up: self.up, shift_down: self.down, ..raw };
        let before = (self.stage.runner.steps, self.stage.latest().epoch);
        self.stage.run_to(self.stage.wakes);
        assert!((self.stage.runner.steps, self.stage.latest().epoch) != before);
    }

    /// The same as in this tick of the piece.
    fn tick(&mut self, tick: i64) {
        self.step(self.done[tick as usize]);
    }

    /// Up to the start of the piece, which is pressed.
    fn to_the_start(driver: Driver, shifts: impl Fn(i64) -> (u32, u32)) -> Drive {
        let stage = Stage::on(Ring::new(), Twin::new());
        let mut drive = Drive { stage, driver, done: Vec::new(), up: 7, down: u32::MAX };
        // The devices have counted before, and that isn't meant for this car.
        drive.stage.runner.hands.ignore_shifts(&pressed(7, u32::MAX));
        for tick in -BEFORE..0 {
            let (up, down) = shifts(tick);
            (drive.up, drive.down) = (drive.up.wrapping_add(up), drive.down.wrapping_add(down));
            drive.step(driver(&drive.stage.latest(), tick));
        }
        drive.stage.shared.orders.wants_practice = true;
        drive
    }

    /// Through the piece, whose end is pressed. It gives the state after each tick, by its hash and its tick.
    fn through(&mut self) -> Vec<u64> {
        let states = (0..THROUGH).map(|tick| {
            let raw = (self.driver)(&self.stage.latest(), tick);
            self.done.push(raw);
            self.step(raw);
            sim::hash(&self.stage.runner.state)
        });
        let states = states.collect();
        self.stage.shared.orders.wants_practice = true;
        states
    }

    fn exercise(&self) -> super::super::ExerciseNow {
        let PracticeNow::On(now) = self.stage.shared.reading(0).practice else { panic!() };
        now
    }

    /// Goes on until the driver has the car.
    fn to_the_handover(&mut self) {
        for _ in 0..6000 {
            self.tick(0);
            if self.exercise().stage == (Step::Driving { ticks: 0 }) {
                return;
            }
        }
        panic!();
    }
}

fn practice_notes<T: Tape>(stage: &mut Stage<Ring, T>) -> Vec<PracticeNote> {
    notes(stage).iter().filter_map(|note| if let Note::Practice(note) = note { Some(*note) } else { None }).collect()
}

fn attempts(notes: &[PracticeNote]) -> Vec<Outcome> {
    notes.iter().filter_map(|note| if let PracticeNote::Attempt(outcome) = note { Some(*outcome) } else { None }).collect()
}

fn no_shifts(_: i64) -> (u32, u32) {
    (0, 0)
}

/// The heart of it all: who does the same as in the first drive gets the same drive, to the last bit, in each attempt.
/// Whatever the handover forgot or added would show.
fn drives_as_the_first_time(driver: Driver, shifts: impl Fn(i64) -> (u32, u32)) {
    let mut drive = Drive::to_the_start(driver, shifts);
    let first = drive.through();
    for attempt in 1..4 {
        drive.to_the_handover();
        assert!((2500..2600).contains(&drive.exercise().lead));
        for (tick, state) in first.iter().enumerate() {
            assert!(drive.exercise().stage == (Step::Driving { ticks: tick as u64 }));
            drive.tick(tick as i64);
            assert!(sim::hash(&drive.stage.runner.state) == *state, "attempt {attempt}, tick {tick}");
        }
        let last = drive.exercise().last;
        assert!(last.number == attempt && last.end == End::Done);
        let against = last.against.unwrap();
        assert!(last.mark == against && drive.exercise().stage == (Step::Over { left: 1500 }));
    }
    let twin = &drive.stage.runner.tape;
    assert!(twin.differing == 0 && twin.ticks == drive.stage.runner.steps);
    assert!(twin.jumps == [Jump::Start, Jump::Attempt, Jump::Attempt, Jump::Attempt]);
}

#[test]
fn a_stick_drives_as_the_first_time() {
    drives_as_the_first_time(by_stick, no_shifts);
}

#[test]
fn keys_drive_as_the_first_time() {
    drives_as_the_first_time(by_keys, no_shifts);
}

/// In the middle of a shift, just after one by hand that keeps the automatic from shifting, and with counts that wrap.
#[test]
fn shifts_before_the_start_are_done_once() {
    let by_hand: Driver = |car, tick| {
        // Enough for the higher gears.
        let throttle = if car.body.velocity.length() < 12.0 { 1.0 } else { 0.1 };
        RawInput { throttle, is_automatic: false, ..by_stick(car, tick) }
    };
    drives_as_the_first_time(by_hand, |tick| (u32::from(tick == -3000 || tick == -5), 0));
    drives_as_the_first_time(by_stick, |tick| (u32::from(tick == -1), 0));
    drives_as_the_first_time(by_stick, |tick| (u32::from(tick == -2600), u32::from(tick == -1200)));
}

#[test]
fn neither_presses_nor_pauses_in_the_lead_in_count() {
    let mut drive = Drive::to_the_start(by_stick, no_shifts);
    let first = drive.through();
    drive.tick(0);
    drive.stage.shared.orders.wants_reset = true;
    for i in 0..1000 {
        drive.up = drive.up.wrapping_add(i % 3);
        drive.down = drive.down.wrapping_add(i % 2);
        drive.tick(0);
    }
    // After the pause the lead-in begins again.
    let Step::LeadIn { left } = drive.exercise().stage else { panic!() };
    assert!(left == drive.exercise().lead - 999);
    let pause = |drive: &mut Drive| {
        drive.stage.shared.orders.is_paused = true;
        drive.stage.run_to(drive.stage.wakes + 50_000);
        drive.up = drive.up.wrapping_add(1);
        drive.stage.shared.orders.raw = RawInput { shift_up: drive.up, shift_down: drive.down, ..drive.done[0] };
        drive.stage.shared.orders.is_paused = false;
    };
    pause(&mut drive);
    drive.stage.run_to(drive.stage.wakes + 4000);
    assert!(matches!(drive.exercise().stage, Step::LeadIn { left } if left + 5 > drive.exercise().lead));
    drive.to_the_handover();
    for tick in 0..1500 {
        drive.tick(tick);
    }
    // And where the driver has the car it goes on.
    pause(&mut drive);
    while drive.exercise().stage == (Step::Driving { ticks: 1500 }) {
        drive.stage.shared.orders.raw = RawInput { shift_up: drive.up, shift_down: drive.down, ..drive.done[1500] };
        drive.stage.run_to(drive.stage.wakes);
    }
    for tick in 1501..THROUGH {
        drive.tick(tick);
    }
    assert!(sim::hash(&drive.stage.runner.state) == first[THROUGH as usize - 1]);
}

/// Aids and shifting of the start count, also if the player switches them in between.
#[test]
fn the_aids_stay_as_they_were_at_the_start() {
    let mut drive = Drive::to_the_start(by_stick, no_shifts);
    drive.through();
    drive.done[0] = RawInput { aids: Aids::NONE, is_automatic: false, ..drive.done[0] };
    drive.to_the_handover();
    drive.tick(0);
    assert!(drive.stage.latest().control.aids == Aids::ALL && drive.exercise().is_automatic);
}

#[test]
fn the_drive_stands_still_meanwhile() {
    let mut drive = Drive::to_the_start(by_stick, no_shifts);
    drive.through();
    drive.tick(0);
    let made = practice_notes(&mut drive.stage);
    assert!(made.len() == 2 && made[0] == PracticeNote::Started);
    assert!(matches!(made[1], PracticeNote::Made(outcome, _) if outcome.number == 0 && outcome.end == End::Done));
    assert!(drive.stage.shared.reading(0).laps.is_none());
    drive.to_the_handover();
    // The button does nothing now, and a reset gives up.
    drive.stage.shared.orders.wants_practice = true;
    drive.tick(0);
    drive.stage.shared.orders.wants_reset = true;
    drive.tick(0);
    drive.stage.shared.orders.wants_recovery = true;
    drive.tick(0);
    drive.stage.shared.orders.wants_practice_end = true;
    drive.tick(0);
    let all = notes(&mut drive.stage);
    // Nothing of it is in the drive but where it goes on, right after where it stopped.
    let samples = samples_in(&all);
    assert!(samples.len() == 2 && samples[1].1);
    let time = (BEFORE + THROUGH) as u64;
    assert!(samples.iter().all(|sample| sample.0.time == time));
    let said: Vec<PracticeNote> =
        all.iter().filter_map(|note| if let Note::Practice(note) = note { Some(*note) } else { None }).collect();
    assert!(said.len() == 3 && said[0] == PracticeNote::IsOn && said[2] == PracticeNote::Ended);
    assert!(attempts(&said)[0].end == End::Restarted);
    assert!(all[all.len() - 2] == Note::Jump(Jump::Reset));
    let reading = drive.stage.shared.reading(0);
    assert!(reading.practice == PracticeNow::Off && reading.laps.is_some());
    assert!(reading.latest.body.velocity.length() == 0.0 && reading.latest.gear == 1);
}

#[test]
fn a_jump_forgets_the_start_and_another_car_ends_the_exercise() {
    let mut drive = Drive::to_the_start(by_stick, no_shifts);
    drive.step(by_stick(&drive.stage.latest(), 0));
    assert!(matches!(drive.stage.shared.reading(0).practice, PracticeNow::Started { progress } if progress > 0.0));
    drive.stage.shared.orders.wants_recovery = true;
    drive.step(RawInput::NONE);
    drive.stage.shared.orders.wants_practice = true;
    drive.step(RawInput::NONE);
    let said = practice_notes(&mut drive.stage);
    assert!(said[1..] == [
        PracticeNote::Forgotten(exercise::Forgotten::Put),
        PracticeNote::Refused(exercise::Refusal::JustPut)
    ]);

    let mut drive = Drive::to_the_start(by_stick, no_shifts);
    drive.through();
    drive.to_the_handover();
    drive.stage.shared.orders.next_car = Prepared::of(other_car(), other_file(), Weather::Dry);
    drive.tick(0);
    assert!(drive.stage.shared.reading(0).practice == PracticeNow::Off);
    assert!(drive.stage.shared.reading(0).last_jump == Jump::Reload);
}

#[test]
fn faults_in_an_exercise() {
    let mut drive = Drive::to_the_start(by_stick, no_shifts);
    drive.through();
    drive.to_the_handover();
    drive.tick(0);
    // While the driver has the car: it stands still for 2 s, and then the lead-in begins.
    drive.stage.shared.orders.wants_fault = true;
    drive.stage.run_to(drive.stage.wakes);
    assert!(drive.exercise().last.end == End::Failed(Reason::Fault));
    let steps = drive.stage.runner.steps;
    drive.stage.run_to(drive.stage.wakes + 1_990_000);
    assert!(drive.stage.runner.steps == steps && matches!(drive.exercise().stage, Step::Over { left } if left < 20));
    drive.stage.run_to(drive.stage.wakes + 100_000);
    assert!(matches!(drive.exercise().stage, Step::LeadIn { .. }));
    // In the lead-in it ends the exercise.
    drive.stage.shared.orders.wants_fault = true;
    drive.stage.run_to(drive.stage.wakes);
    assert!(practice_notes(&mut drive.stage).last() == Some(&PracticeNote::Broke));
    assert!(drive.stage.shared.reading(0).practice == PracticeNow::Off && drive.stage.latest().body.velocity.length() == 0.0);

    // The third one in 10 s stops the drive, and a reset leads back into the exercise.
    let mut drive = Drive::to_the_start(by_stick, no_shifts);
    drive.through();
    drive.tick(0);
    for _ in 0..3 {
        // Whatever it was before, a recovery leads to the lead-in at once.
        drive.stage.shared.orders.wants_recovery = true;
        drive.tick(0);
        drive.to_the_handover();
        drive.stage.shared.orders.wants_fault = true;
        drive.stage.run_to(drive.stage.wakes);
    }
    assert!(drive.stage.shared.reading(0).phase == Phase::Faulted);
    drive.stage.shared.orders.wants_reset = true;
    drive.stage.run_to(drive.stage.wakes + 10_000);
    assert!(drive.stage.shared.reading(0).phase == Phase::Running);
    assert!(matches!(drive.exercise().stage, Step::LeadIn { .. }));
}

#[test]
fn a_road_without_laps_has_no_exercises() {
    let mut stage = Stage::new();
    stage.run_to(4_000_500);
    stage.shared.orders.wants_practice = true;
    stage.run_to(4_002_500);
    let notes = notes(&mut stage);
    assert!(notes.contains(&Note::Practice(PracticeNote::Refused(exercise::Refusal::NoTrack))));
}

/// One that drives by a made-up steering wheel, through a handover in a bend: no force while the car drives itself or goes
/// over to the driver, and neither steering nor pedals jump.
#[test]
fn a_wheel_takes_over_without_a_force_or_a_jerk() {
    let mut lane = super::wheel::on_the_ring();
    // A pedal counts once it has been let go.
    lane.run(20);
    let hold = |lane: &mut super::wheel::Lane<Runner<Ring, ()>>, ms: u64| {
        let mut most = 0.0f64;
        for _ in 0..ms {
            let car = lane.engine.latest;
            let is_slow = car.body.velocity.length() < 12.0;
            // The rim moves the road wheels straight, without the stick's curve.
            lane.hold(0.35 * steering(&car), if is_slow { 0.5 } else { 0.1 });
            most = most.max(lane.run(1));
        }
        most
    };
    hold(&mut lane, 4000);
    lane.orders.wants_practice = true;
    assert!(hold(&mut lane, 3000) > 0.01);
    lane.orders.wants_practice = true;
    let stage_of = |lane: &super::wheel::Lane<Runner<Ring, ()>>| match lane.engine.news(0).practice {
        PracticeNow::On(now) => now.stage,
        _ => panic!(),
    };
    // Up to the lead-in the force has gone, slowly.
    hold(&mut lane, 1);
    while !matches!(stage_of(&lane), Step::LeadIn { .. }) {
        let before = lane.desk.level();
        hold(&mut lane, 1);
        assert!((lane.desk.level() - before).abs() < 0.02 || !matches!(stage_of(&lane), Step::LeadIn { .. }));
    }
    assert!(hold(&mut lane, 1) == 0.0);
    // Hands and feet are elsewhere than those of the first drive.
    let mut before = lane.engine.latest.control;
    let (mut has_driven, mut has_pushed) = (false, false);
    for _ in 0..4000 {
        lane.hold(-0.1, 0.0);
        let level = lane.run(1);
        let stage = stage_of(&lane);
        let control = lane.engine.latest.control;
        match stage {
            Step::LeadIn { .. } => assert!(level == 0.0),
            Step::Driving { ticks } => {
                assert!(ticks > 300 || level == 0.0);
                if ticks > 0 {
                    assert!((control.steering - before.steering).abs() < 0.005);
                    assert!((control.throttle - before.throttle).abs() < 0.005);
                }
                has_driven = has_driven || ticks > 400;
                has_pushed = has_pushed || level > 0.0;
                if ticks == 300 {
                    assert!(near(control.steering, -0.1, 1e-3) && control.throttle < 1e-3);
                }
            }
            Step::Over { .. } => break,
        }
        before = control;
    }
    assert!(has_driven && has_pushed);
}

/// The same if the attempt fails before the wheel has the car alone: nothing goes faster then. The first drive goes straight
/// on in the bend, and its start is pressed just before the car is off the track.
#[test]
fn a_wheel_takes_over_as_calmly_if_the_attempt_fails_at_once() {
    let on_the_ring = |lane: &mut super::wheel::Lane<Runner<Ring, ()>>, ms: u64, throttle: f64| {
        for _ in 0..ms {
            let car = lane.engine.latest;
            lane.hold(0.35 * steering(&car), if car.body.velocity.length() < 12.0 { throttle } else { 0.1 });
            lane.run(1);
        }
    };
    let straight_on = |start: Option<u64>| {
        let mut lane = super::wheel::on_the_ring();
        lane.run(20);
        on_the_ring(&mut lane, 4000, 0.5);
        lane.hold(0.0, 0.1);
        let mut ticks = 0;
        while !timing::is_off(&lane.engine.latest) {
            lane.orders.wants_practice = start == Some(ticks);
            lane.run(1);
            ticks += 1;
        }
        (lane, ticks)
    };
    let (_, until_off) = straight_on(None);
    let (mut lane, _) = straight_on(Some(until_off - 100));
    // The end has to be a good way further along the track. On the grass the wheels spin with more throttle.
    on_the_ring(&mut lane, 8000, 0.2);
    lane.orders.wants_practice = true;
    let (mut before, mut failed, mut most) = (lane.engine.latest.control, 0, 0.0f64);
    for _ in 0..9000 {
        lane.hold(0.4, 0.9);
        let level = lane.run(1);
        let PracticeNow::On(now) = lane.engine.news(0).practice else { panic!() };
        let control = lane.engine.latest.control;
        // From here on the car is on its way from the lead-in to the driver.
        if let (Step::Over { left }, 1..) = (now.stage, now.number) {
            assert!(now.last.end == End::Failed(Reason::OffTrack) && now.last.mark.ticks < 200);
            let held = now.last.mark.ticks + (2000 - left) as u64;
            assert!(held > 300 || level == 0.0, "{held}: {level}");
            assert!(now.has_other_hands == (held < 300), "{held}");
            assert!((control.steering - before.steering).abs() < 0.005, "{held}");
            assert!((control.throttle - before.throttle).abs() < 0.005, "{held}");
            failed += 1;
            most = most.max(control.steering);
        }
        before = control;
    }
    assert!(failed > 1000 && near(most, 0.4, 1e-3), "{failed} {most}");
}

/// The first drive had others than the attempts would get.
#[test]
fn other_aids_forget_the_start() {
    let mut drive = Drive::to_the_start(by_stick, no_shifts);
    drive.step(by_stick(&drive.stage.latest(), 0));
    drive.step(RawInput { is_automatic: false, ..by_stick(&drive.stage.latest(), 1) });
    let said = practice_notes(&mut drive.stage);
    assert!(said == [PracticeNote::Started, PracticeNote::Forgotten(exercise::Forgotten::Changed)]);
}

/// The page of a pause has to know that there is an exercise.
#[test]
fn an_exercise_that_begins_with_a_pause_is_told_at_once() {
    let mut drive = Drive::to_the_start(by_stick, no_shifts);
    drive.through();
    drive.stage.shared.orders.is_paused = true;
    drive.stage.run_to(drive.stage.wakes + 5_000);
    assert!(drive.exercise().number == 0);
}

/// The samples of each drive through the piece come before the note of how it went. They begin where the driver gets the car,
/// and end with the tick that has the time. Nothing of the lead-in or of what follows is among them.
#[test]
fn each_drive_through_the_piece_has_its_samples() {
    let mut drive = Drive::to_the_start(by_stick, no_shifts);
    let start = drive.stage.latest().body;
    drive.through();
    for _ in 0..2 {
        drive.to_the_handover();
        for tick in 0..THROUGH {
            drive.tick(tick);
        }
    }
    // Given up at once, and there is no more of it than that.
    drive.to_the_handover();
    drive.stage.shared.orders.wants_reset = true;
    drive.tick(0);
    let all = notes(&mut drive.stage);
    let (mut pieces, mut piece): (Vec<(u32, bool)>, Vec<trace::Sample>) = (Vec::new(), Vec::new());
    for note in &all {
        match note {
            Note::Piece { sample, is_break } => {
                assert!(!is_break && piece.last().is_none_or(|last| (1..=20).contains(&(sample.time - last.time))));
                piece.push(*sample);
            }
            Note::Practice(PracticeNote::Made(outcome, _) | PracticeNote::Attempt(outcome)) => {
                assert!(piece[0].time == 0 && piece[0].snapshot.body == start);
                if outcome.end == End::Done {
                    assert!(piece[piece.len() - 1].time == outcome.mark.ticks);
                } else {
                    assert!(piece.len() == 1);
                }
                pieces.push((outcome.number, outcome.is_best));
                piece.clear();
            }
            _ => {}
        }
    }
    // The second attempt is only as good as the first one, which took the place of the first drive.
    assert!(pieces == [(0, true), (1, true), (2, false), (3, false)] && piece.is_empty(), "{pieces:?}");
}
