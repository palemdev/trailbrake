//! A car that goes round a circle as the test says, with the real lap clock and the real sampler.

use math::{vec3, Quat, ZERO, UP};
use session::{Jump, Lapped, Note, PracticeNow, Reading};
use std::f64::consts::TAU;
use tb_types::{Aids, Body, Lap, Phase, Snapshot, SurfaceKind, TrackInfo, TrackPoint, DT};
use timing::Timer;
use trace::{Sample, Sampler, EVERY};

mod files;
mod piece;

use lap_head::Head;
use super::*;
use std::sync::Arc;
use tb_types::{AxleInfo, CarInfo, Weather};

const LENGTH: f64 = 600.0;
const RADIUS: f64 = LENGTH / TAU;

fn track() -> TrackInfo {
    TrackInfo { length: LENGTH, sector_starts: vec![200.0, 400.0], start: ZERO, start_facing: math::FORWARD }
}

const PHYSICS: u64 = 7;
/// The sha of nothing in particular.
const ROAD_NUMBER: u64 = 0xfeed_0000_0000_0001;

fn road() -> Option<Road> {
    Some(Road { name: String::from("ring"), number: ROAD_NUMBER, length: LENGTH, weather: Weather::Dry })
}

fn info() -> CarInfo {
    let axle = |position: f64| AxleInfo {
        position,
        track: 1.5,
        wheel_radius: 0.31,
        wheel_width: 0.205,
        load_at_rest: 2700.0,
        peak_slip_ratio: 0.08,
        peak_slip_tangent: 0.11,
        warm_from: 60.0,
        warm_to: 100.0,
    };
    CarInfo {
        front: axle(1.2),
        rear: axle(-1.3),
        is_front_driven: false,
        mass_height: 0.45,
        length: 3.96,
        width: 1.74,
        steering_lock: 0.6,
        turning_grip: 9.4,
        turning_grip_by_square: 0.0002,
        locking_pedal: 0.735,
        locking_pedal_by_square: 0.0,
        grip_left: tb_types::GripLeft::ALL,
        idle_speed: 90.0,
        speed_limit: 700.0,
        peak_torque: 210.5,
        cylinders: 4,
        shift_speeds: vec![20.0, 31.25],
        gear_ratios: vec![3.1, 2.0, 1.4],
    }
}

fn car(name: &str, number: u64) -> Arc<Car> {
    let setup = String::from("[setup]\nname = Wet\n\n[values]\nfront_bar = 12000\n");
    Arc::new(Car { name: String::from(name), number, info: info(), setup })
}

struct Drive {
    laps: Laps,
    timer: Timer,
    sampler: Sampler,
    notes: Vec<Note>,
    previous: Snapshot,
    latest: Snapshot,
    /// Along the track since the first line, in m.
    way: f64,
    time: u64,
    aids: Aids,
    is_automatic: bool,
    /// Notes don't reach the laps while it is false, as if they came late.
    hears: bool,
}

impl Drive {
    /// 50 m before the line.
    fn new() -> Drive {
        let mut drive = Drive {
            laps: Laps::new(road(), car("one", 1), PHYSICS, "Trailbrake test"),
            timer: Timer::new(&track()),
            sampler: Sampler::new(EVERY),
            notes: Vec::new(),
            previous: Sample::NOTHING.snapshot,
            latest: Sample::NOTHING.snapshot,
            way: -50.0,
            time: 0,
            aids: Aids::NONE,
            is_automatic: false,
            hears: true,
        };
        drive.jump(Jump::Start, -50.0);
        drive
    }

    fn jump(&mut self, why: Jump, way: f64) {
        self.way = way;
        let epoch = self.latest.epoch + 1;
        self.latest = Snapshot { epoch, ..self.snapshot(0.0, true) };
        self.notes.push(Note::Jump(why));
        let is_break = why != Jump::Start;
        if why == Jump::Reload || why == Jump::Start {
            self.timer = Timer::new(&track());
        }
        let sample = self.sample();
        self.sampler.jump(&sample, &mut |_, _| ());
        self.notes.push(Note::Sample { sample, is_break });
        self.previous = self.latest;
    }

    fn snapshot(&self, speed: f64, is_on: bool) -> Snapshot {
        let angle = self.way / RADIUS;
        let turn = Quat::about(UP, angle);
        let mut snapshot = self.latest;
        snapshot.tick = self.time;
        snapshot.body = Body {
            position: turn.rotate(vec3(0.0, -RADIUS, 0.5)),
            velocity: turn.rotate(vec3(speed, 0.0, 0.0)),
            orientation: turn,
            angular_velocity: vec3(0.0, 0.0, speed / RADIUS),
        };
        for wheel in &mut snapshot.wheels {
            wheel.load = 2500.0;
            wheel.surface = if is_on { SurfaceKind::Asphalt } else { SurfaceKind::Grass };
        }
        snapshot.place = Some(TrackPoint { distance: self.way.rem_euclid(LENGTH), offset: 0.0 });
        snapshot
    }

    fn sample(&mut self) -> Sample {
        let times = self.timer.after(&self.latest);
        Sample { time: self.time, snapshot: self.latest, lap: times.lap, is_automatic: false }
    }

    fn tick(&mut self, speed: f64, is_on: bool) {
        let laps = self.timer.details().laps;
        self.time += 1;
        self.way += speed * DT;
        self.previous = self.latest;
        self.latest = self.snapshot(speed, is_on);
        let sample = self.sample();
        let notes = &mut self.notes;
        self.sampler.tick(&sample, &mut |sample, is_break| notes.push(Note::Sample { sample: *sample, is_break }));
        let details = self.timer.details();
        if details.laps != laps {
            let last = self.timer.times().last.unwrap();
            notes.push(Note::Lap(Lapped {
                end: self.time,
                ticks: last.ticks,
                splits: details.last,
                is_valid: last.is_valid,
                aids: self.aids,
                is_automatic: self.is_automatic,
            }));
        }
    }

    fn reading(&self, share: f64) -> Reading {
        Reading {
            previous: self.previous,
            latest: self.latest,
            share,
            phase: Phase::Running,
            laps: Some(self.timer.times()),
            details: self.timer.details(),
            last_jump: Jump::Start,
            reloads: 0,
            has_rolled_over: false,
            has_car: true,
            race: None,
            practice: PracticeNow::Off,
            wheel: None,
            test: None,
        }
    }

    fn now(&self) -> Now {
        let seconds = 1_800_000_000 + self.time / 1000;
        Now { seconds, stamp: format!("2027-01-15-{seconds}Z") }
    }

    /// A frame of the game: its reading, then its notes.
    fn look(&mut self, share: f64) -> Shown {
        let reading = self.reading(share);
        if self.hears {
            let now = self.now();
            self.laps.hear(&self.notes, &now);
            self.notes.clear();
        }
        self.laps.follow(&reading)
    }

    /// On up to this far from the first line, with a frame every 16 ticks. Gives the last one.
    fn go(&mut self, way: f64, speed: f64) -> Shown {
        while self.way < way {
            self.tick(speed, true);
            if self.time % 16 == 0 {
                self.look(1.0);
            }
        }
        self.look(1.0)
    }
}

/// `files.rt` can't say `ghost`, which is a word of Rattle there.
fn ghost_of(shown: &Shown) -> Option<TrackPoint> {
    shown.ghost.and_then(|(car, _)| car.place)
}

fn near(a: f64, b: f64, by: f64) -> bool {
    (a - b).abs() <= by
}

/// The places are sums, so a lap can be a tick off.
fn is_lap(best: Option<u64>, ticks: u64) -> bool {
    best.is_some_and(|best| best.abs_diff(ticks) <= 1)
}

#[test]
fn there_is_nothing_to_drive_against_at_first() {
    let mut drive = Drive::new();
    let shown = drive.go(500.0, 40.0);
    assert!(shown.gap.is_none() && shown.ghost.is_none() && shown.times.unwrap().best.is_none());
    // Nor on a road without laps.
    let plain = Reading { laps: None, ..drive.reading(1.0) };
    let shown = drive.laps.follow(&plain);
    assert!(shown.times.is_none() && shown.gap.is_none() && shown.sector.is_none() && shown.ghost.is_none());
}

#[test]
fn the_same_lap_again_has_its_ghost_in_the_same_place() {
    let mut drive = Drive::new();
    drive.go(LENGTH, 40.0);
    let mut frames = 0;
    while drive.way < 1.99 * LENGTH {
        drive.tick(40.0, true);
        if drive.time % 7 == 0 {
            let shown = drive.look(1.0);
            let (ghost, there) = shown.ghost.unwrap();
            // Each lap begins up to a tick after the line, which are 4 cm.
            assert!((ghost.body.position - drive.latest.body.position).length() < 0.041 && there == 1.0);
            assert!(near(shown.gap.unwrap(), 0.0, 1.01) && is_lap(shown.times.unwrap().best, 15_000));
            frames += 1;
        }
    }
    assert!(frames > 2000);
}

#[test]
fn the_ghost_moves_as_evenly_as_the_car() {
    let mut drive = Drive::new();
    drive.go(1.5 * LENGTH, 40.0);
    let mut places = Vec::new();
    for i in 0..4 {
        places.push(drive.look(0.25 * i as f64).ghost.unwrap().0.body.position);
    }
    drive.tick(40.0, true);
    places.push(drive.look(0.0).ghost.unwrap().0.body.position);
    for i in 1..5 {
        assert!(near((places[i] - places[i - 1]).length(), 0.01, 1e-5));
    }
    // Before the first tick of a lap it stands at the line.
    while drive.way < 2.0 * LENGTH {
        drive.tick(40.0, true);
    }
    assert!(matches!(drive.timer.times().lap, Lap::Timed { ticks: 0, .. }));
    let (early, late) = (drive.look(0.0).ghost.unwrap().0, drive.look(1.0).ghost.unwrap().0);
    assert!(early.body.position == late.body.position);
}

#[test]
fn the_gap_says_who_was_here_first() {
    let mut drive = Drive::new();
    drive.go(LENGTH, 40.0);
    // 300 m take 7.5 s at 40 m/s and 6 s at 50. The gap may be a fifth of a second old.
    let shown = drive.go(1.5 * LENGTH, 50.0);
    assert!(near(shown.gap.unwrap(), -1500.0, 51.0));
    let (ghost, _) = shown.ghost.unwrap();
    assert!(near(ghost.place.unwrap().distance, 240.0, 0.1));
    let shown = drive.go(1.9 * LENGTH, 20.0);
    assert!(near(shown.gap.unwrap(), -1500.0 + 6000.0, 201.0));
}

#[test]
fn the_gap_changes_five_times_a_second() {
    let mut drive = Drive::new();
    drive.go(1.1 * LENGTH, 40.0);
    let mut gaps = vec![drive.look(1.0).gap.unwrap()];
    for _ in 0..2000 {
        drive.tick(50.0, true);
        let gap = drive.look(1.0).gap.unwrap();
        if gap != gaps[gaps.len() - 1] {
            gaps.push(gap);
        }
    }
    assert!(gaps.len() == 11);
}

#[test]
fn only_a_quicker_lap_is_the_next_ghost() {
    let mut drive = Drive::new();
    drive.go(LENGTH, 40.0);
    let shown = drive.go(2.0 * LENGTH - 1.0, 50.0);
    // Up to the line it goes against the first one, however much better this one is.
    assert!(is_lap(shown.times.unwrap().best, 15_000));
    let shown = drive.go(2.5 * LENGTH, 30.0);
    assert!(near(shown.times.unwrap().best.unwrap() as f64, 12_000.0, 20.0));
    // The slower one changes nothing.
    let shown = drive.go(3.5 * LENGTH, 50.0);
    assert!(near(shown.times.unwrap().best.unwrap() as f64, 12_000.0, 20.0));
    assert!(near(shown.gap.unwrap(), 0.0, 25.0));
}

#[test]
fn a_lap_that_does_not_count_is_no_ghost_but_can_have_one() {
    let mut drive = Drive::new();
    drive.go(300.0, 40.0);
    drive.tick(40.0, false);
    let shown = drive.go(1.5 * LENGTH, 40.0);
    assert!(shown.ghost.is_none() && shown.times.unwrap().best.is_none() && shown.times.unwrap().last.is_some());
    drive.go(2.2 * LENGTH, 40.0);
    drive.tick(40.0, false);
    let shown = drive.go(2.5 * LENGTH, 40.0);
    assert!(shown.ghost.is_some() && near(shown.gap.unwrap(), 0.0, 1.01));
    assert!(matches!(shown.times.unwrap().lap, Lap::Timed { is_valid: false, .. }));
}

#[test]
fn a_reset_leaves_the_ghost_until_the_next_lap_begins() {
    let mut drive = Drive::new();
    drive.go(1.5 * LENGTH, 40.0);
    assert!(drive.look(1.0).ghost.is_some());
    drive.jump(Jump::Reset, -50.0);
    let shown = drive.look(1.0);
    assert!(shown.ghost.is_none() && shown.against.is_none() && shown.gap.is_none() && is_lap(shown.times.unwrap().best, 15_000));
    assert!(drive.go(-1.0, 40.0).ghost.is_none());
    let shown = drive.go(100.0, 40.0);
    assert!(shown.gap.is_some() && near(shown.ghost.unwrap().0.place.unwrap().distance, 100.0, 0.05));
}

/// The racing line goes by it.
#[test]
fn the_time_to_beat_stays_for_a_whole_lap() {
    let mut drive = Drive::new();
    let beaten = |drive: &Drive| drive.laps.time_to_beat(drive.latest.epoch);
    drive.go(1.5 * LENGTH, 40.0);
    let first = beaten(&drive);
    assert!(is_lap(first, 15_000));
    drive.go(2.0 * LENGTH - 1.0, 60.0);
    assert!(beaten(&drive) == first);
    drive.go(2.1 * LENGTH, 60.0);
    let second = beaten(&drive);
    assert!(second < first);
    // The files are read only after the first look. Until the line their best lap counts at once, and it stays from there on.
    let mut next = Drive::new();
    next.look(1.0);
    assert!(beaten(&next).is_none());
    next.laps.tables = std::mem::take(&mut drive.laps.tables);
    next.go(-10.0, 40.0);
    assert!(beaten(&next) == second);
    next.go(10.0, 40.0);
    assert!(beaten(&next) == second);
    next.laps.tables.clear();
    next.go(100.0, 40.0);
    assert!(beaten(&next) == second);
}

/// The clock stays on such a lap, but it won't get a time.
#[test]
fn a_cut_across_the_infield_has_a_ghost_and_no_gap() {
    let mut drive = Drive::new();
    drive.go(1.1 * LENGTH, 40.0);
    drive.way += 300.0;
    let shown = drive.go(1.8 * LENGTH, 40.0);
    assert!(matches!(shown.times.unwrap().lap, Lap::Timed { is_valid: false, .. }));
    assert!(shown.gap.is_none() && shown.ghost.is_some());
    // It leaves no trace.
    let shown = drive.go(2.1 * LENGTH, 40.0);
    assert!(is_lap(shown.times.unwrap().best, 15_000) && shown.gap.is_some() && shown.sector.is_none());
}

#[test]
fn each_car_has_its_own_laps() {
    let mut drive = Drive::new();
    drive.go(LENGTH, 40.0);
    // It ends another lap right before the other car comes, all in one frame.
    drive.go(2.0 * LENGTH - 0.05, 50.0);
    drive.tick(50.0, true);
    drive.tick(50.0, true);
    drive.laps.expect_car(car("two", 2));
    drive.jump(Jump::Reload, 10.0);
    let shown = drive.look(1.0);
    assert!(shown.times.unwrap().best.is_none() && shown.ghost.is_none());
    let shown = drive.go(1.1 * LENGTH, 30.0);
    assert!(shown.ghost.is_none() && shown.sector.is_none() && shown.times.unwrap().best.is_none());
    let shown = drive.go(2.5 * LENGTH, 30.0);
    assert!(is_lap(shown.times.unwrap().best, 20_000));
    // Back to the first car, which had the quicker lap.
    drive.laps.expect_car(car("one", 1));
    drive.jump(Jump::Reload, -10.0);
    let shown = drive.go(300.0, 50.0);
    assert!(near(shown.times.unwrap().best.unwrap() as f64, 12_000.0, 20.0) && near(shown.gap.unwrap(), 0.0, 25.0));
}

#[test]
fn another_car_before_the_line_does_not_have_the_last_ones_best() {
    let mut drive = Drive::new();
    drive.go(LENGTH, 40.0);
    drive.jump(Jump::Reset, -50.0);
    assert!(drive.look(1.0).times.unwrap().best.is_some());
    drive.laps.expect_car(car("two", 2));
    drive.jump(Jump::Reload, -40.0);
    assert!(drive.look(1.0).times.unwrap().best.is_none());
}

#[test]
fn a_new_drive_keeps_the_laps() {
    let mut drive = Drive::new();
    drive.go(1.2 * LENGTH, 40.0);
    drive.jump(Jump::Start, -50.0);
    let shown = drive.go(200.0, 40.0);
    assert!(is_lap(shown.times.unwrap().best, 15_000) && shown.times.unwrap().last.is_none() && shown.ghost.is_some());
    assert!(drive.go(1.5 * LENGTH, 40.0).ghost.is_some());
}

#[test]
fn a_lap_with_a_hole_is_no_ghost() {
    let mut drive = Drive::new();
    drive.go(100.0, 40.0);
    drive.hears = false;
    drive.go(200.0, 40.0);
    // The session throws samples away if nobody fetches them.
    drive.notes.clear();
    drive.hears = true;
    while drive.notes.is_empty() {
        drive.tick(40.0, true);
    }
    let last = drive.notes.len() - 1;
    if let Note::Sample { is_break, .. } = &mut drive.notes[last] {
        *is_break = true;
    }
    let shown = drive.go(1.5 * LENGTH, 40.0);
    assert!(shown.ghost.is_none() && shown.times.unwrap().last.unwrap().is_valid);
}

#[test]
fn the_end_of_a_sector_shows_for_four_seconds() {
    let mut drive = Drive::new();
    assert!(drive.go(199.0, 40.0).sector.is_none());
    let first = drive.go(202.0, 40.0).sector.unwrap();
    assert!(first == SectorEnd { number: 1, ticks: first.ticks, against: None, is_valid: true, is_best: true });
    assert!(near(first.ticks as f64, 5000.0, 1.0));
    assert!(drive.go(359.0, 40.0).sector.is_some() && drive.go(361.0, 40.0).sector.is_none());
    // The last one shows after the line, and it isn't compared with itself.
    let last = drive.go(LENGTH + 1.0, 40.0).sector.unwrap();
    assert!(last.number == 3 && last.against.is_none() && last.is_best && near(last.ticks as f64, 5000.0, 1.0));
    assert!(drive.go(LENGTH + 161.0, 40.0).sector.is_none());

    // The second lap: slower, quicker, and quicker but off the track.
    let slower = drive.go(LENGTH + 201.0, 25.0).sector.unwrap();
    assert!(near(slower.against.unwrap() as f64, 5000.0, 1.0) && slower.is_valid && !slower.is_best);
    let quicker = drive.go(LENGTH + 401.0, 50.0).sector.unwrap();
    assert!(quicker.number == 2 && quicker.is_best && near(quicker.ticks as f64, 4000.0, 30.0));
    drive.tick(50.0, false);
    let off = drive.go(2.0 * LENGTH + 1.0, 50.0).sector.unwrap();
    assert!(off.number == 3 && !off.is_valid && !off.is_best && near(off.against.unwrap() as f64, 5000.0, 1.0));
}

#[test]
fn after_a_reset_the_last_lap_has_no_sector_to_show() {
    let mut drive = Drive::new();
    drive.go(LENGTH + 10.0, 40.0);
    drive.jump(Jump::Reset, -10.0);
    assert!(drive.look(1.0).sector.is_none());
    assert!(drive.go(10.0, 40.0).sector.is_none());
}

/// The best sectors come from all laps that counted, not only from the best one.
#[test]
fn a_sector_is_compared_with_every_lap() {
    let mut drive = Drive::new();
    drive.go(LENGTH, 40.0);
    // Quicker in the first sector, and slower as a whole.
    drive.go(LENGTH + 200.0, 50.0);
    drive.go(2.0 * LENGTH, 30.0);
    let first = drive.go(2.0 * LENGTH + 201.0, 45.0).sector.unwrap();
    // It beats the ghost, but not the second lap.
    assert!(first.ticks < first.against.unwrap() && first.is_valid && !first.is_best);
    // Nor does the third lap take that away from the second.
    let again = drive.go(3.0 * LENGTH + 201.0, 48.0).sector.unwrap();
    assert!(again.is_valid && !again.is_best);
}

#[test]
fn a_ghost_that_is_done_rolls_on_and_fades() {
    let mut drive = Drive::new();
    drive.go(LENGTH, 40.0);
    // The ghost ends its lap when the car has done half of its own.
    drive.go(1.5 * LENGTH, 20.0);
    let line = drive.look(1.0).ghost.unwrap().0.body.position;
    let mut before = 1.0;
    for i in 1..11 {
        for _ in 0..90 {
            drive.tick(20.0, true);
        }
        let (car, there) = drive.look(1.0).ghost.unwrap();
        assert!(there < before && near((car.body.position - line).length(), 3.6 * i as f64, 0.1));
        before = there;
    }
    assert!(near(before, 0.1, 0.01));
    for _ in 0..110 {
        drive.tick(20.0, true);
    }
    let shown = drive.look(1.0);
    assert!(shown.ghost.is_none() && shown.gap.is_some() && shown.against.unwrap().0 == Rival::Best && is_lap(shown.against.map(|rival| rival.1), 15_000));
}

/// While the session goes on between a reading and its notes, the notes know more than the reading.
#[test]
fn notes_that_are_ahead_of_the_reading_change_nothing_yet() {
    let mut drive = Drive::new();
    drive.go(LENGTH - 0.05, 40.0);
    let reading = drive.reading(1.0);
    drive.tick(40.0, true);
    drive.tick(40.0, true);
    drive.laps.hear(&drive.notes, &Now::default());
    drive.notes.clear();
    assert!(drive.laps.follow(&reading).times.unwrap().best.is_none());
    let shown = drive.look(1.0);
    assert!(is_lap(shown.times.unwrap().best, 15_000) && shown.ghost.is_some() && shown.sector.unwrap().number == 3);
}

#[test]
fn a_ghost_that_is_near_is_not_in_the_way() {
    let (car, side) = (vec3(10.0, 5.0, 1.0), vec3(0.0, 1.0, 0.0));
    let at = |distance: f64| solidity(1.0, car + side * distance, car, None);
    assert!(at(0.0) == 0.0 && at(4.0) == 0.0 && near(at(8.0), 0.5 * at(12.0), 1e-9) && at(12.0) == at(500.0));
    assert!(at(12.0) > 0.3 && at(12.0) < 0.7);
    assert!(near(solidity(0.5, car + side * 50.0, car, None), 0.5 * at(50.0), 1e-9));
    // Between the camera and the car.
    let eye = car - side * 20.0;
    let seen = |distance: f64| solidity(1.0, eye + side * distance, car, Some(eye));
    assert!(seen(2.0) == 0.0 && near(seen(4.5), 0.5 * at(12.0), 1e-9) && near(seen(7.0), at(12.0), 1e-9));
}

#[test]
fn a_car_is_the_same_whatever_its_comments_say() {
    let number_of_car = |text: &str| super::number_of_car(text, Weather::Dry);
    assert!(number_of_car("[body]\nmass = 5 # kg\n") == number_of_car("[body]\r\n\r\nmass = 5"));
    assert!(number_of_car("[body]\nmass = 5") != number_of_car("[body]\nmass = 6"));
    assert!(number_of_car("[body]\nmass = 5") == number_of_car("[body]\nmass = 5\n[steady]\nfront_axle.spring = 7"));
    // Its rain tyres only count in the wet.
    let of = |film: &str, weather| super::number_of_car(&format!("[body]\nmass = 5\n[rain_tyre]\nfilm = {film}"), weather);
    assert!(of("1", Weather::Dry) == number_of_car("[body]\nmass = 5") && of("1", Weather::Damp) != of("2", Weather::Damp));
    // Power steering is only for the hands.
    assert!(number_of_car("[body]\nmass = 5") == number_of_car("[body]\nmass = 5\n[power_steering]\nfeel = 0.4"));
}

#[test]
fn a_track_is_the_same_under_another_name() {
    let number_of_track = |text: &str| super::number_of_track(text, Weather::Dry);
    let one = "[track]\nname = A\nstart = 5\nwidth = 9\n[trees]\n1, 2\n";
    assert!(number_of_track(one) == number_of_track("[track]\nname = B\nstart = 6\nwidth = 9\n"));
    let wet = |depth: &str, weather| super::number_of_track(&format!("{one}[water]\n1, {depth}\n"), weather);
    assert!(wet("1", Weather::Dry) == number_of_track(one) && wet("1", Weather::Rain) != wet("2", Weather::Rain));
    assert!(number_of_track(one) != number_of_track("[track]\nname = A\nstart = 5\nwidth = 10\n"));
}

#[test]
fn a_head_comes_back_whole() {
    let head = head();
    let text = head.text();
    let back = Head::of(&text).unwrap();
    let expected = Head { car: Car { setup: String::new(), ..head.car.clone() }, setup_name: String::from("Wet"), ..head };
    assert!(back == expected);
    // From before there was any other weather.
    let old: Vec<&str> = text.lines().filter(|line| !line.starts_with("weather")).collect();
    assert!(Head::of(&old.join("\n")).unwrap().rules.weather == Weather::Dry);
    assert!(Head::of(&text.replace("weather = damp", "weather = snow")).is_none());
}

/// The players' laps from before there was a second car stay in the list. All were driven in the roadster.
#[test]
fn a_head_of_an_older_version_has_the_roadsters_numbers() {
    let mut head = head();
    (head.car.info.length, head.car.info.width) = (4.7, 2.03);
    head.car.info.is_front_driven = true;
    (head.car.info.turning_grip, head.car.info.turning_grip_by_square) = (14.0, 0.01);
    (head.car.info.locking_pedal, head.car.info.locking_pedal_by_square) = (0.5, 0.00005);
    let of = |text: &str| Head::of(text).unwrap().car.info;
    assert!(of(&head.text()) == head.car.info);
    let is_new = |line: &str| ["length", "width", "drive", "turning_grip", "locking_pedal"].iter().any(|name| line.starts_with(name));
    let old: Vec<String> = head.text().lines().filter(|line| !is_new(line)).map(String::from).collect();
    assert!(old.len() + 7 == head.text().lines().count());
    assert!(of(&old.join("\n")) == info());
}

fn head() -> Head {
    Head {
        rules: Rules { weather: Weather::Damp, physics: u64::MAX, car: 1, track: 0x8000_0000_0000_0000 },
        track: String::from("ring"),
        car: Car::clone(&car("one", 1)),
        setup_name: String::new(),
        program: String::from("Trailbrake 0.3 (abc)"),
        time: 1_800_000_000,
        ticks: 95_123,
        splits: vec![30_000, 30_001, 35_122],
        aids: Aids { has_abs: true, has_traction_control: false },
        is_automatic: true,
    }
}

/// Whether the picture shows the car where it was `ticks` after the film's beginning.
fn is_there(playing: &Playing, way: f64) -> bool {
    let (previous, latest) = playing.around();
    let share = playing.share();
    let place = previous.snapshot.body.position.blend(latest.snapshot.body.position, share);
    let angle = way / RADIUS;
    let at = Quat::about(UP, angle).rotate(vec3(0.0, -RADIUS, 0.5));
    previous.snapshot.epoch == latest.snapshot.epoch && (place - at).length() < 1e-3
}

#[test]
fn a_film_shows_each_moment_of_the_drive() {
    let mut drive = Drive::new();
    drive.go(2.5 * LENGTH, 40.0);
    // The path begins 50 m before the line, and the car needs a tick for 4 cm.
    let mut playing = Playing::new(drive.laps.this_drive().unwrap());
    assert!(playing.moves() && !playing.is_lap() && playing.car_name() == "one");
    for i in 0..1000 {
        assert!(near(playing.time(), i as f64 * 16.6, 1e-3) && is_there(&playing, -50.0 + 0.04 * playing.time()));
        playing.go_on(0.0166);
    }
    // Slowly, between two ticks too.
    for _ in 0..50 {
        playing.go_on(0.00023);
        assert!(is_there(&playing, -50.0 + 0.04 * playing.time()));
    }
    let epoch = playing.around().1.snapshot.epoch;
    playing.leap(3000.0);
    assert!(playing.around().1.snapshot.epoch != epoch && is_there(&playing, 70.0));
    playing.leap(f64::MAX);
    assert!(playing.time() == playing.length() && is_there(&playing, -50.0 + 0.04 * playing.length()));
    playing.leap(-5.0);
    assert!(playing.time() == 0.0);
    // At the end it stops, and then begins again.
    playing.go_on(1e6);
    assert!(!playing.moves() && playing.time() == playing.length());
    playing.go_on(1.0);
    assert!(playing.time() == playing.length());
    playing.toggle();
    assert!(playing.moves() && playing.time() == 0.0);
    playing.stop();
    playing.go_on(1.0);
    assert!(playing.time() == 0.0);
}

#[test]
fn a_film_goes_from_lap_to_lap() {
    let mut drive = Drive::new();
    drive.go(2.5 * LENGTH, 40.0);
    let mut playing = Playing::new(drive.laps.this_drive().unwrap());
    // The lines are 50 and 650 m after the beginning.
    let mut times = Vec::new();
    for _ in 0..4 {
        playing.on();
        times.push(playing.time());
    }
    assert!(near(times[0], 1250.0, 2.0) && near(times[1], 16_250.0, 3.0) && near(times[2], 31_250.0, 3.0));
    assert!(times[3] == times[2]);
    playing.go_on(5.0);
    playing.back();
    assert!(playing.time() == times[2]);
    playing.go_on(1.0);
    playing.back();
    assert!(playing.time() == times[1]);
}

/// Nothing is blended across a reset, and the cameras begin afresh there.
#[test]
fn a_film_leaps_where_the_car_did() {
    let mut drive = Drive::new();
    drive.go(300.0, 40.0);
    drive.jump(Jump::Reset, -50.0);
    drive.go(100.0, 40.0);
    let mut playing = Playing::new(drive.laps.this_drive().unwrap());
    let mut epochs = Vec::new();
    while playing.moves() {
        let (previous, latest) = playing.around();
        let apart = (previous.snapshot.body.position - latest.snapshot.body.position).length();
        assert!(apart < 0.05 && previous.snapshot.epoch == latest.snapshot.epoch);
        epochs.push(latest.snapshot.epoch);
        playing.go_on(0.0077);
    }
    epochs.dedup();
    assert!(epochs.len() == 2);
}

/// After an hour at the start, too.
#[test]
fn the_first_lap_after_a_long_wait_is_kept() {
    let mut drive = Drive::new();
    drive.time = 3_595_000;
    drive.tick(0.0, true);
    for _ in 0..3 {
        drive.look(1.0);
    }
    drive.go(1.2 * LENGTH, 40.0);
    assert!(drive.laps.list().lines.len() == 1);
    // An hour of it, in which the whole path goes by.
    drive.time += 3_620_000;
    drive.jump(Jump::Reset, -50.0);
    drive.go(1.2 * LENGTH, 42.0);
    assert!(drive.laps.list().lines.len() == 2);
}

/// As after a spin right there.
#[test]
fn a_car_that_rolls_back_over_the_line_is_not_a_lap_ahead() {
    let mut drive = Drive::new();
    drive.go(LENGTH + 0.1, 40.0);
    drive.go(LENGTH + 0.2, 1.0);
    for _ in 0..600 {
        drive.tick(-0.6, true);
        if let Some(gap) = drive.look(1.0).gap {
            assert!(gap > -100.0 && gap < 1500.0);
        }
    }
    assert!(drive.way < LENGTH);
}

#[test]
fn a_lap_says_what_it_was_driven_with() {
    let mut drive = Drive::new();
    drive.aids = Aids { has_abs: true, has_traction_control: false };
    drive.is_automatic = true;
    drive.go(1.1 * LENGTH, 40.0);
    let line = drive.laps.list().lines[0].clone();
    assert!(line.aids == drive.aids && line.is_automatic && line.setup == "Wet");
    assert!(line.time.abs_diff(1_800_000_000 + drive.time / 1000) <= 2);
}

#[test]
fn a_sum_of_sectors_that_is_not_the_lap_is_no_lap() {
    let text = Head { splits: vec![30_000, 30_001, 35_121], ..head() }.text();
    assert!(Head::of(&text).is_none() && Head::of(&head().text()).is_some());
}

#[test]
fn nothing_is_between_the_ticks_of_a_leap() {
    let mut drive = Drive::new();
    drive.go(300.0, 40.0);
    drive.jump(Jump::Reset, -50.0);
    drive.go(100.0, 40.0);
    let film = drive.laps.this_drive().unwrap();
    let breaks = film.path.breaks();
    assert!(!breaks.is_empty());
    let start = film.path.start();
    let mut playing = Playing::new(film);
    for at in breaks {
        playing.leap((at - start) as f64 - 0.5);
        let (previous, latest) = playing.around();
        let apart = (previous.snapshot.body.position - latest.snapshot.body.position).length();
        assert!(apart < 0.05);
    }
}
