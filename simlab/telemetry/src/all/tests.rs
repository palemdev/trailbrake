//! Against numbers and texts that were worked out by hand.

use math::{vec3, Quat, UP, ZERO};
use tb_types::{AidsReport, Body, ControlInput, Lap, Ribs, Snapshot, SurfaceKind, TrackPoint, Wheel, GRAVITY};

use super::canvas::{thinned, tick_text, ticks, Scale};
use super::*;

fn assert_near(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} isn't {b}");
}

/// In a left turn at 20 m/s and 0.5 g.
fn turning(tick: u64) -> Snapshot {
    let wheel = |load: f64, slip_tangent: f64, grip_used: f64| Wheel {
        centre: ZERO,
        steer: 0.0,
        lean: 0.0,
        angle: 0.0,
        spin: 65.0,
        load,
        slip_ratio: 0.01,
        slip_tangent,
        grip_used,
        tread_temperature: 50.0,
        wear: 0.0,
        condition: 1.0,
        surface: SurfaceKind::Kerb,
        ribs: Ribs::NONE,
        bumps: 0.0,
    };
    let orientation = Quat::about(UP, 1.0);
    Snapshot {
        tick,
        epoch: 3,
        fault: None,
        body: Body {
            position: vec3(1.0, 2.0, 0.5),
            velocity: orientation.rotate(vec3(20.0, -1.0, 0.0)),
            orientation,
            angular_velocity: vec3(0.0, 0.0, 0.25),
        },
        acceleration: vec3(-1.962, 4.905, GRAVITY),
        wheels: [wheel(1000.0, 0.10, 0.4), wheel(3000.0, 0.06, 0.8), wheel(0.0, 9.0, 9.0), wheel(4000.0, 0.05, 0.5)],
        engine_speed: 500.0,
        engine_torque: 100.0,
        is_stalled: false,
        gear: 3,
        next_gear: 3,
        control: ControlInput { steering: 0.25, throttle: 0.5, ..ControlInput::NONE },
        aids: AidsReport { brakes: [0.9, 0.8, 0.3, 0.4], throttle: 0.7, reference_speed: 19.5 },
        rack_force: 0.0,
        place: Some(TrackPoint { distance: tick as f64 * 0.02, offset: -1.5 }),
        last_blow: None,
        wall_speed: 0.0,
    }
}

const fn timed(ticks: u64) -> Lap {
    Lap::Timed { ticks, sector: 0, is_valid: true }
}

#[test]
fn a_sample_has_the_cars_own_axes() {
    let sample = Sample::of(&turning(2500), timed(1250), 2);
    for (channel, value) in [
        (Channel::Time, 2.5),
        (Channel::Lap, 2.0),
        (Channel::LapTime, 1.25),
        (Channel::Distance, 50.0),
        (Channel::Offset, -1.5),
        (Channel::Speed, 20.0),
        (Channel::SideSpeed, -1.0),
        (Channel::Forward, -0.2),
        (Channel::Left, 0.5),
        (Channel::Steering, 0.25),
        (Channel::Gear, 3.0),
        (Channel::Epoch, 3.0),
        (Channel::ReferenceSpeed, 19.5),
        (Channel::ThrottleCap, 0.7),
        (Channel::BrakeCap, 0.3),
        (Channel::Cap1, 0.8),
        (Channel::Cap3, 0.4),
        (Channel::Load1, 3000.0),
        // (1000 * 0.4 + 3000 * 0.8) / 4000, and the wheel in the air doesn't count.
        (Channel::FrontGrip, 0.7),
        (Channel::RearGrip, 0.5),
        // (4000 * 0.7 + 4000 * 0.5) / 8000.
        (Channel::GripUsed, 0.6),
        // atan(0.10) = 0.099669 and atan(0.06) = 0.059928 make 0.069863 in front, less atan(0.05) = 0.049958.
        (Channel::Understeer, 0.019905),
    ] {
        assert_near(sample.get(channel), value, 1e-6);
    }
}

#[test]
fn each_tyre_has_its_own_channels() {
    let mut snapshot = turning(0);
    for (i, wheel) in snapshot.wheels.iter_mut().enumerate() {
        let i = i as f64;
        (wheel.tread_temperature, wheel.wear, wheel.condition) = (40.0 + i, 0.1 + 0.1 * i, 0.9 - 0.1 * i);
    }
    let sample = Sample::of(&snapshot, Lap::Out, 0);
    for (i, (tread, wear, condition)) in [
        (Channel::Tread0, Channel::Wear0, Channel::Condition0),
        (Channel::Tread1, Channel::Wear1, Channel::Condition1),
        (Channel::Tread2, Channel::Wear2, Channel::Condition2),
        (Channel::Tread3, Channel::Wear3, Channel::Condition3),
    ].into_iter().enumerate() {
        let wheel = &snapshot.wheels[i];
        assert!(sample.get(tread) == wheel.tread_temperature);
        assert!(sample.get(wear) == wheel.wear && sample.get(condition) == wheel.condition);
    }
}

#[test]
fn what_is_not_known_is_nan() {
    let mut snapshot = turning(0);
    snapshot.place = None;
    for wheel in &mut snapshot.wheels {
        wheel.load = 0.0;
    }
    let sample = Sample::of(&snapshot, Lap::Out, 0);
    for channel in [Channel::Distance, Channel::Offset, Channel::LapTime, Channel::GripUsed, Channel::Understeer] {
        assert!(sample.get(channel).is_nan());
    }
}

#[test]
fn channels_are_in_the_order_of_their_names() {
    for (i, channel) in CHANNELS.iter().enumerate() {
        assert!(channel.0 as usize == i);
        for other in &CHANNELS[..i] {
            assert!(other.1 != channel.1);
        }
    }
}

#[test]
fn the_recorder_keeps_the_latest_and_counts_laps() {
    let mut recorder = Recorder::new(10, 5);
    assert!(recorder.is_empty() && recorder.all().is_empty());
    // Before the first lap, and then laps of 40 ticks.
    for tick in 0..100 {
        let lap = if tick < 20 { Lap::Out } else { timed((tick - 20) % 40) };
        recorder.record(&turning(tick), lap);
    }
    // Ticks 0 to 90 make ten samples, and the last five stay.
    assert!(recorder.len() == 5);
    let all = recorder.all();
    for (i, sample) in all.iter().enumerate() {
        assert_near(sample.get(Channel::Time), 0.05 + 0.01 * i as f64, 1e-12);
    }
    // The first lap was from tick 20 to 59, and the second one goes on from 60.
    assert!(recorder.lap(1).len() == 1 && recorder.lap(2).len() == 4 && recorder.lap(0).is_empty());
    assert_near(recorder.lap(2)[0].get(Channel::LapTime), 0.0, 0.0);
    // Zeros are taken as ones.
    let mut least = Recorder::new(0, 0);
    least.record(&turning(1), Lap::None);
    least.record(&turning(2), Lap::None);
    assert!(least.len() == 1);
}

#[test]
fn a_table_has_names_units_and_short_numbers() {
    let channels = [Channel::Time, Channel::Speed, Channel::Gear, Channel::Distance, Channel::Offset];
    assert!(csv_head(&channels) == "time [s],speed [m/s],gear,distance [m],offset [m]\n");
    let mut sample = Sample::EMPTY;
    sample.set(Channel::Time, 12.5);
    sample.set(Channel::Speed, -0.0000001);
    sample.set(Channel::Gear, 100.0);
    sample.set(Channel::Offset, -1.0 / 3.0);
    assert!(csv_row(&channels, &sample) == "12.5,0,100,,-0.333333\n");
}

/// A lap of `length` m at an even speed, with a sample every metre.
fn steady(speed: f64, length: usize) -> Vec<Sample> {
    let mut samples = Vec::new();
    for i in 0..length + 1 {
        let mut sample = Sample::EMPTY;
        sample.set(Channel::Distance, i as f64);
        sample.set(Channel::LapTime, i as f64 / speed);
        sample.set(Channel::Speed, speed);
        sample.set(Channel::X, i as f64);
        sample.set(Channel::Y, 0.0);
        samples.push(sample);
    }
    samples
}

#[test]
fn laps_are_compared_at_the_same_place() {
    let (slow, fast) = (steady(20.0, 100), steady(25.0, 100));
    assert_near(value_at(&fast, Channel::Distance, 50.5, Channel::LapTime), 2.02, 1e-12);
    assert!(value_at(&fast, Channel::Distance, 100.5, Channel::LapTime).is_nan());
    assert!(value_at(&fast, Channel::Distance, f64::NAN, Channel::LapTime).is_nan());
    assert!(value_at(&[], Channel::Distance, 0.0, Channel::LapTime).is_nan());
    let late = time_difference(&slow, &fast);
    // 1 s each 100 m: 5 s against 4 s.
    assert_near(late[0], 0.0, 0.0);
    assert_near(late[50], 0.5, 1e-12);
    assert_near(late[100], 1.0, 1e-12);
}

#[test]
fn ticks_are_round_numbers() {
    assert!(ticks(0.0, 100.0, 5.0) == [0.0, 20.0, 40.0, 60.0, 80.0, 100.0]);
    assert!(ticks(-1.4, 1.4, 6.0) == [-1.0, -0.5, 0.0, 0.5, 1.0]);
    assert!(ticks(3.0, 3.0, 5.0).is_empty() && ticks(f64::NAN, 1.0, 5.0).is_empty());
    assert!(tick_text(1500.0, 500.0) == "1,500");
    assert!(tick_text(-0.5, 0.5) == "\u{2212}0.5");
    assert!(tick_text(0.25, 0.05) == "0.25");
}

#[test]
fn a_scale_holds_values_at_its_ends() {
    let scale = Scale { low: 10.0, high: 20.0, from: 100.0, to: 0.0 };
    assert_near(scale.at(15.0), 50.0, 1e-12);
    assert_near(scale.held(99.0), 0.0, 1e-12);
    assert!(scale.held(f64::NAN).is_nan());
}

#[test]
fn thinning_keeps_the_peaks() {
    let mut points = Vec::new();
    for i in 0..1000 {
        points.push((i as f64 * 0.01, if i == 555 { 9.0 } else { 0.0 }));
    }
    let kept = thinned(&points, 1.0);
    assert!(kept.len() < 45);
    assert!(kept.contains(&(5.55, 9.0)));
    assert!(kept[0] == points[0] && kept[kept.len() - 1] == points[999]);
    let broken = thinned(&[(0.0, 1.0), (f64::NAN, f64::NAN), (0.1, 2.0)], 1.0);
    assert!(broken.len() == 3);
}

/// Whether every tag is closed and no number is missing.
fn assert_drawn(picture: &str) {
    assert!(picture.starts_with("<svg xmlns=") && picture.ends_with("</svg>\n"));
    assert!(!picture.contains("NaN") && !picture.contains("inf"));
    assert!(picture.matches("<text").count() == picture.matches("</text>").count());
    let whole = picture.matches('<').count() - 2 * picture.matches("<text").count() - 2;
    assert!(whole == picture.matches("/>").count());
}

#[test]
fn plots_are_whole_pictures() {
    let (slow, mut fast) = (steady(20.0, 300), steady(25.0, 300));
    fast[7].set(Channel::Speed, f64::NAN);
    fast[8].set(Channel::Throttle, f64::INFINITY);
    let (a, b) = (Trace { name: "A <&> B", samples: &slow }, Trace { name: "Other", samples: &fast });
    let corners = [Corner { name: String::from("one"), distance: 100.0 }, Corner { name: String::from("two"), distance: 1e9 }];
    let edge = |y: f64| vec![(0.0, y), (150.0, y + 1.0), (300.0, y), (150.0, y + 200.0)];
    let places = [Place { name: String::from("1"), x: 100.0, y: 0.0, away_x: 0.0, away_y: 1.0 }];
    for picture in [
        overview("T", &[a, b], Channel::Distance, &corners),
        overview("T", &[a], Channel::LapTime, &corners),
        comparison("T", a, b, &corners),
        acceleration_diagram("T", &[a, b]),
        wheel_plot("T", &fast, &corners),
        track_map("T", &edge(6.0), &edge(-6.0), &fast, &places),
    ] {
        assert_drawn(&picture);
        assert!(picture.contains(">T</text>"));
    }
    let picture = comparison("T", a, b, &corners);
    assert!(picture.contains("A &lt;&amp;&gt; B"));
    // The corner beyond the lap's end isn't there.
    assert!(picture.contains(">one</text>") && !picture.contains(">two</text>"));
}

#[test]
fn nothing_to_draw_is_no_reason_to_panic() {
    let none = Trace { name: "none", samples: &[] };
    let nan = [Sample::EMPTY; 3];
    let unknown = Trace { name: "unknown", samples: &nan };
    for picture in [
        overview("", &[], Channel::Distance, &[]),
        comparison("", none, unknown, &[]),
        comparison("", unknown, none, &[]),
        acceleration_diagram("", &[none, unknown]),
        wheel_plot("", &nan, &[]),
        track_map("", &[], &[], &nan, &[]),
    ] {
        assert_drawn(&picture);
    }
}
