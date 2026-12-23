//! What goes in comes out.

use super::super::block::{Rows, Table};
use super::super::channels::{visit, Channel, Visitor};
use math::clamp;
use super::*;

#[test]
fn every_tick_is_where_the_car_was() {
    let mut view = View::new(path(0, 40_000));
    for time in 0..40_001 {
        assert!(is_close(&car(time), &view.at(time as f64)));
    }
}

#[test]
fn between_two_ticks_it_goes_on_evenly() {
    let mut view = View::new(path(0, 3000));
    let mut last = view.at(0.0).snapshot.body.position;
    for quarter in 1..12_000 {
        let sample = view.at(quarter as f64 * 0.25);
        let position = sample.snapshot.body.position;
        // 1 cm in a quarter of a tick.
        assert!(((position - last).length() - 0.01).abs() < 5e-5);
        assert!(sample.time == quarter / 4);
        last = position;
    }
}

#[test]
fn a_view_finds_any_moment_in_any_order() {
    let mut view = View::new(path(0, 20_000));
    let mut random = Random(5);
    for _ in 0..500 {
        let time = random.below(20_001) as u64;
        assert!(is_close(&car(time), &view.at(time as f64)));
    }
    // Outside of it, and for what is no time at all, it stays at an end.
    assert!(view.at(-5.0).time == 0);
    assert!(view.at(1e30).time == 20_000);
    assert!(view.at(f64::INFINITY).time == 20_000);
    let _ = view.at(f64::NAN);
}

/// What can't be blended is late by less than the time between two samples, and never early.
#[test]
fn gears_and_surfaces_are_late_and_not_early() {
    let mut view = View::new(path(0, 9000));
    for time in 0..9001 {
        let snapshot = view.at(time as f64).snapshot;
        let since = |snapshot: &Snapshot| (snapshot.gear, snapshot.control.shift_up, snapshot.wheels[2].surface);
        let has = since(&snapshot);
        let mut is_found = false;
        for back in 0..EVERY {
            is_found = is_found || since(&car(time - back.min(time)).snapshot) == has;
        }
        assert!(is_found);
    }
}

/// The two laps after the first crossing.
fn crossings() -> [u64; 3] {
    let mut times = [0; 3];
    let mut count = 0;
    for time in 1..40_000 {
        if let Lap::Timed { ticks: 0, .. } = car(time).lap {
            if count < 3 {
                times[count] = time;
                count += 1;
            }
        }
    }
    assert!(count == 3);
    times
}

#[test]
fn a_lap_is_a_piece() {
    let whole = path(0, 40_000);
    let [first, second, third] = crossings();
    let lap = whole.piece(first, second).unwrap();
    assert!(lap.start() == first && lap.end() == second);
    let mut view = View::new(lap.clone());
    for time in first..second {
        let sample = view.at(time as f64);
        assert!(is_close(&car(time), &sample));
        assert!(matches!(sample.lap, Lap::Timed { ticks, .. } if ticks == time - first));
    }
    // The crossing belongs to both.
    assert!(matches!(view.at(second as f64).lap, Lap::Timed { ticks: 0, .. }));
    assert!(whole.piece(second, third).is_some() && whole.piece(first, third).is_some());
    assert!(whole.piece(first, second + 1).is_none());
    assert!(whole.piece(first + 1, second).is_none());
    assert!(lap.piece(second, third).is_none());
    assert!(whole.piece(second, second).is_none());
}

#[test]
fn a_piece_has_no_jump() {
    let [first, second, _] = crossings();
    let mut recorder = Recorder::new();
    record(&mut recorder, 0, first + 5000);
    let mut elsewhere = car(first + 5000);
    elsewhere.snapshot.body.position = vec3(500.0, 0.0, 0.0);
    recorder.push(&elsewhere, true);
    record(&mut recorder, first + 5001, second + 100);
    let whole = recorder.path().unwrap();
    assert!(whole.piece(first, second).is_none());
    assert!(whole.breaks() == vec![first + 5000]);
    // Before the jump, nothing is drawn towards where it went. After it there is another epoch.
    let mut view = View::new(whole);
    let time = (first + 5000) as f64;
    let before = view.at(time - 0.01);
    assert!((before.snapshot.body.position - car(first + 5000).snapshot.body.position).length() < 0.01);
    let after = view.at(time);
    assert!((after.snapshot.body.position - elsewhere.snapshot.body.position).length() < 0.001);
    assert!(before.snapshot.epoch == 0 && after.snapshot.epoch == 1);
}

/// Three resets in one moment, as when somebody hammers on the button in a pause.
#[test]
fn jumps_that_take_no_time() {
    let mut recorder = Recorder::new();
    let mut sampler = Sampler::new(EVERY);
    let mut keep = |sample: &Sample, is_jump: bool| recorder.push(sample, is_jump);
    sampler.jump(&car(0), &mut keep);
    for time in 1..1500 {
        sampler.tick(&car(time), &mut keep);
    }
    for i in 0..3 {
        let mut sample = car(1499);
        sample.snapshot.tick = i;
        sampler.jump(&sample, &mut keep);
    }
    sampler.finish(&mut keep);
    let path = recorder.path().unwrap();
    assert!(path.breaks() == vec![1499; 3]);
    let (_, path) = file::read(&file::write("", &path).unwrap()).unwrap();
    let last = View::new(path).at(1499.0);
    assert!(last.snapshot.tick == 2 && last.snapshot.epoch == 3);
}

/// The sampler keeps the tick before a hit, so the car isn't slower before it got there.
#[test]
fn a_hit_changes_nothing_before_it() {
    let mut recorder = Recorder::new();
    let mut sampler = Sampler::new(EVERY);
    let at = |time: u64| {
        let mut sample = car(0);
        sample.time = time;
        let speed = if time <= 31 { 30.0 } else { -3.0 };
        sample.snapshot.body.velocity = vec3(speed, 0.0, 0.0);
        let way = if time <= 31 { 0.03 * time as f64 } else { 0.93 - 0.003 * (time - 31) as f64 };
        sample.snapshot.body.position = vec3(way, 0.0, 0.0);
        sample.snapshot.last_blow = if time > 31 { Some(Blow { tick: 32, speed: 30.0 }) } else { None };
        sample
    };
    for time in 0..100 {
        sampler.tick(&at(time), &mut |sample, is_jump| recorder.push(sample, is_jump));
    }
    let mut view = View::new(recorder.path().unwrap());
    for time in 0..80 {
        let (sample, wanted) = (view.at(time as f64).snapshot, at(time).snapshot);
        assert!((sample.body.position - wanted.body.position).length() < 2e-4);
        assert!(sample.last_blow == wanted.last_blow);
    }
}

#[test]
fn a_recorder_goes_on_and_forgets() {
    let mut recorder = Recorder::new();
    assert!(recorder.path().is_none());
    record(&mut recorder, 0, 500);
    let early = recorder.path().unwrap();
    // Samples that aren't later are left out.
    record(&mut recorder, 100, 10_000);
    assert!(early.end() == 500);
    recorder.forget_before(5000);
    let path = recorder.path().unwrap();
    assert!(path.start() <= 5000 && path.start() >= 3900 && path.end() == 10_000);
    let mut view = View::new(path);
    assert!(is_close(&car(7000), &view.at(7000.0)));
}

/// Two channels with one name, or a sample that lost one on the way, would go unnoticed otherwise.
#[test]
fn channels_have_names_of_their_own() {
    let table = Table::own();
    assert!(table.names.len() > 80);
    assert!(Table::of(table.names.clone(), table.steps.clone()).is_some());
    let mut twice = table.names.clone();
    twice[3] = twice[4].clone();
    assert!(Table::of(twice, table.steps.clone()).is_none());
}

/// A cubic through the places and speeds of both ends is exact for a car whose acceleration changes evenly.
#[test]
fn a_changing_speed_is_followed() {
    let at = |time: u64| {
        let t = time as f64 * DT;
        let mut sample = Sample { time, ..Sample::NOTHING };
        sample.snapshot.body.position = vec3(20.0 * t - 5.0 * t * t + 40.0 * t * t * t, 0.0, 0.0);
        sample.snapshot.body.velocity = vec3(20.0 - 10.0 * t + 120.0 * t * t, 0.0, 0.0);
        sample
    };
    let mut recorder = Recorder::new();
    for i in 0..6 {
        recorder.push(&at(100 * i), false);
    }
    let mut view = View::new(recorder.path().unwrap());
    for time in 0..501 {
        let way = view.at(time as f64).snapshot.body.position - at(time).snapshot.body.position;
        assert!(way.length() < 2e-4);
    }
}

/// Puts a random number into each channel, or writes down what is there.
struct Numbers<'a> {
    random: Option<&'a mut Random>,
    seen: Vec<(Channel, f64)>,
}

impl Visitor for Numbers<'_> {
    fn number(&mut self, channel: Channel, value: &mut f64) {
        if let Some(random) = &mut self.random {
            // Kinds and flags stay small, so that each of theirs comes up.
            let number = if channel.step == 1.0 {
                random.below(6) as f64
            } else {
                (random.below(2001) as f64 - 1000.0) * 1e-3 * channel.high.min(5000.0)
            };
            *value = clamp(number, channel.low, channel.high);
        }
        self.seen.push((channel, *value));
    }
}

fn numbers_of(sample: &Sample) -> Vec<(Channel, f64)> {
    let mut numbers = Numbers { random: None, seen: Vec::new() };
    visit(&mut sample.clone(), &mut numbers);
    numbers.seen
}

/// Every channel, with numbers of all kinds, comes back to the nearest step.
#[test]
fn every_number_comes_back() {
    let mut random = Random(41);
    let mut samples = Vec::new();
    let mut rows = Rows::new();
    for i in 0..500 {
        let mut sample = Sample { time: 1000 + 7 * i, ..Sample::NOTHING };
        visit(&mut sample, &mut Numbers { random: Some(&mut random), seen: Vec::new() });
        // It is a rotation, whatever the four numbers were.
        sample.snapshot.body.orientation = Quat::about(UP, i as f64);
        rows.push(&sample);
        samples.push(sample);
    }
    let block = super::super::block::Block::of(&rows, false);
    let read = block.samples(&Table::own(), 0).unwrap();
    assert!(read.len() == samples.len());
    for i in 0..samples.len() {
        let (wanted, found) = (numbers_of(&samples[i]), numbers_of(&read[i]));
        assert!(wanted.len() == found.len());
        for k in 0..wanted.len() {
            let ((channel, wanted), (_, found)) = (wanted[k], found[k]);
            // An angle just below a whole turn may come back as 0.
            let way = if channel.name == "angle" { math::wrap_half(wanted - found) } else { wanted - found };
            // All four numbers of the orientation move a little once more, since its length is made 1 again.
            let most = if channel.name.starts_with("body.orientation") { 1.0 } else { 0.51 };
            assert!(way.abs() <= most * channel.step);
        }
    }
}

/// What the check above can't see: that each kind has a number of its own.
#[test]
fn kinds_come_back() {
    let mut sample = car(0);
    let kinds =
        [SurfaceKind::Asphalt, SurfaceKind::Kerb, SurfaceKind::Grass, SurfaceKind::Gravel, SurfaceKind::RunOff];
    for i in 0..20 {
        let is_even = i % 2 == 0;
        sample.time = 20 * i as u64;
        sample.snapshot.is_stalled = is_even;
        sample.snapshot.fault = [None, Some(tb_types::Fault::NotFinite), Some(tb_types::Fault::OutOfRange)][i % 3];
        sample.snapshot.wheels[1].surface = kinds[i % 5];
        sample.snapshot.gear = i as i32 % 8 - 1;
        sample.snapshot.last_blow = if is_even { None } else { Some(Blow { tick: 5, speed: 3.1 }) };
        sample.snapshot.control.aids = Aids { has_abs: is_even, has_traction_control: !is_even };
        sample.lap = [Lap::None, Lap::Out, Lap::Timed { ticks: 7, sector: 3, is_valid: is_even }][i % 3];
        sample.is_automatic = is_even;
        let mut recorder = Recorder::new();
        recorder.push(&sample, false);
        let (one, found) = (&sample.snapshot, View::new(recorder.path().unwrap()).at(sample.time as f64));
        let other = &found.snapshot;
        assert!(one.is_stalled == other.is_stalled && one.fault == other.fault && one.gear == other.gear);
        assert!(one.wheels[1].surface == other.wheels[1].surface && one.control.aids == other.control.aids);
        assert!(one.last_blow.is_some() == other.last_blow.is_some());
        assert!(other.last_blow.is_none_or(|blow| blow.tick == 5 && (blow.speed - 3.1).abs() < 0.03));
        assert!(found.lap == sample.lap && found.is_automatic == is_even);
    }
}

/// One every 20 ticks, and on a track of a single sector also where a lap begins.
#[test]
fn a_sampler_keeps_no_more_than_it_needs() {
    let mut times = Vec::new();
    let mut sampler = Sampler::new(EVERY);
    for time in 0..101 {
        let mut sample = Sample { time, ..Sample::NOTHING };
        let ticks = if time < 50 { 1000 + time } else { time - 50 };
        sample.lap = Lap::Timed { ticks, sector: 0, is_valid: true };
        sampler.tick(&sample, &mut |sample, _| times.push(sample.time));
    }
    assert!(times == vec![0, 20, 40, 50, 70, 90]);
}

/// A block of one sample would only repeat the end of the one before.
#[test]
fn a_full_second_is_one_block() {
    let mut recorder = Recorder::new();
    for i in 0..51 {
        recorder.push(&car(20 * i), false);
    }
    assert!(recorder.path().unwrap().blocks.len() == 1);
    recorder.push(&car(1000), true);
    recorder.push(&car(1020), false);
    assert!(recorder.path().unwrap().blocks.len() == 2);
}
