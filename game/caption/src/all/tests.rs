use super::recent::Recent;
use super::tower::gap_text;
use super::*;
use math::{vec3, IDENTITY, ZERO};
use tb_types::{AidsReport, AxleInfo, Body, ControlInput, LapTime, Ribs, Snapshot, SurfaceKind, Wheel, WHITE};

const FRAME: f64 = 1.0 / 60.0;
const FULL_HD: (u32, u32) = (1920, 1080);
const SIZES: [(u32, u32); 7] = [(1280, 720), (1920, 1080), (2560, 1440), (3440, 1440), (1024, 768), (600, 1000), (1000, 1000)];

fn axle() -> AxleInfo {
    AxleInfo {
        position: 1.2,
        track: 1.5,
        wheel_radius: 0.3,
        wheel_width: 0.2,
        load_at_rest: 2450.0,
        peak_slip_ratio: 0.1,
        peak_slip_tangent: 0.15,
        warm_from: 30.0,
        warm_to: 80.0,
    }
}

fn snapshot(speed: f64) -> Snapshot {
    let wheel = |temperature: f64| Wheel {
        centre: ZERO,
        steer: 0.0,
        lean: 0.0,
        spin: 0.0,
        angle: 0.0,
        load: 2500.0,
        slip_ratio: 0.0,
        slip_tangent: 0.0,
        grip_used: 0.0,
        tread_temperature: temperature,
        wear: 0.3,
        condition: 1.0,
        surface: SurfaceKind::Asphalt,
        ribs: Ribs::NONE,
        bumps: 0.0,
    };
    Snapshot {
        tick: 0,
        epoch: 1,
        fault: None,
        body: Body { position: ZERO, velocity: vec3(speed, 0.0, 0.0), orientation: IDENTITY, angular_velocity: ZERO },
        acceleration: ZERO,
        wheels: [wheel(20.0), wheel(50.0), wheel(90.0), wheel(f64::NAN)],
        engine_speed: 100.0,
        engine_torque: 0.0,
        is_stalled: false,
        gear: 4,
        next_gear: 4,
        control: ControlInput { throttle: 0.8, brake: 0.2, steering: -0.3, ..ControlInput::NONE },
        aids: AidsReport::NONE,
        rack_force: 0.0,
        place: None,
        last_blow: None,
        wall_speed: 0.0,
    }
}

/// Twelve cars, each half a second behind the one ahead, with the longest names.
fn story() -> Story {
    let line = |i: usize| Line {
        number: 11 - i,
        name: format!("WWWWWWWWWWWWWWWWWWW{}", i % 10),
        colour: [0.8, 0.1, 0.1 * i as f32],
        state: State::Driving,
        to_leader: if i == 0 { None } else { Some(Gap::Road(0.5 * i as f64)) },
        to_ahead: if i == 0 { None } else { Some(Gap::Road(0.5)) },
        last: Some(LapTime { ticks: 118_123 + i as u64, is_valid: true }),
        best: Some(117_000 + i as u64),
        place: Some(vec3(80.0 * i as f64, 500.0, 0.0)),
    };
    let sector = |rank: Rank, is_old: bool| Sector { ticks: 38_123, best: Some(38_200), rank, is_old };
    Story {
        title: String::from("Falkenbruchring"),
        part: Part::Race { lap: 2, laps: 5, is_start: false, is_won: false },
        lines: (0..12).map(line).collect(),
        followed: 7,
        rival: Some(8),
        car: Some(Driven { latest: snapshot(50.0), front: axle(), rear: axle() }),
        sectors: vec![sector(Rank::Best, false), sector(Rank::Own, false), sector(Rank::None, true)],
        lap_time: Some(65_432),
    }
}

fn captions() -> Captions {
    let mut captions = Captions::new(WHITE);
    captions.set_map(&[vec3(0.0, 0.0, 0.0), vec3(1000.0, 0.0, 0.0), vec3(1000.0, 1000.0, 0.0), vec3(0.0, 1000.0, 0.0)]);
    captions
}

fn only(graphic: Graphic) -> Choice {
    let mut choice = Choice::ALL;
    for other in GRAPHICS {
        choice.set(other, other == graphic);
    }
    choice
}

fn meet(a: &Quad, b: &Quad) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

fn with(part: Part) -> Story {
    Story { part, ..story() }
}

fn race(is_start: bool, is_won: bool) -> Part {
    Part::Race { lap: 5, laps: 5, is_start, is_won }
}

/// No graphic covers another one, all are inside the window, and none touches what is above and below them in the middle.
#[test]
fn nothing_overlaps_in_any_window() {
    let parts = [Part::Practice(String::from("RACE IN 1:20")), Part::Lights(3), race(true, false), race(false, true), Part::Results];
    for part in parts {
        let mut captions = captions();
        captions.look(with(part.clone()), FRAME);
        // Somebody beats the best lap, which is told together with all others.
        let mut faster = with(part.clone());
        faster.lines[3].best = Some(100_000);
        captions.look(faster, FRAME);
        for size in SIZES {
            for (top, bottom) in [(0.0, 0.0), (90.0, 80.0)] {
                let of = |choice: Choice| captions.quads(&choice, size, top, bottom);
                let mut all: Vec<Vec<Quad>> = GRAPHICS.iter().map(|graphic| of(only(*graphic))).collect();
                // The times stand below the map, and only without one in its place.
                let mut both = only(Graphic::Map);
                both.set(Graphic::Times, true);
                all[Graphic::Times as usize] = of(both).split_off(all[Graphic::Map as usize].len());
                assert!(of(Choice::ALL).len() == all.iter().map(Vec::len).sum::<usize>());
                for (i, one) in all.iter().enumerate() {
                    for quad in one {
                        let is_inside = quad.x >= 0.0
                            && quad.y >= 0.0
                            && quad.x + quad.w <= size.0 as f32 + 0.01
                            && quad.y + quad.h <= size.1 as f32 + 0.01;
                        assert!(is_inside, "{:?} {size:?} {quad:?}", GRAPHICS[i]);
                    }
                    for (j, other) in all.iter().enumerate().skip(i + 1) {
                        for quad in one {
                            let hit = other.iter().find(|other| meet(quad, other));
                            assert!(hit.is_none(), "{:?} on {:?} in {size:?}, {part:?}", GRAPHICS[i], GRAPHICS[j]);
                        }
                    }
                }
                if part != Part::Results {
                    let middle = [Graphic::Name, Graphic::Fight, Graphic::Car];
                    for graphic in middle {
                        let quads = &all[graphic as usize];
                        assert!(quads.iter().all(|quad| (quad.y + quad.h) as f64 <= size.1 as f64 - bottom), "{graphic:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn each_one_can_be_switched_off() {
    let mut captions = captions();
    captions.look(story(), FRAME);
    captions.look(story(), FRAME);
    let mut choice = Choice::ALL;
    let mut before = captions.quads(&choice, FULL_HD, 0.0, 0.0).len();
    assert!(before > 300);
    for graphic in GRAPHICS {
        choice.switch(graphic);
        let now = captions.quads(&choice, FULL_HD, 0.0, 0.0).len();
        // The caller draws the names above the cars.
        assert!(!choice.has(graphic) && (now < before) == (graphic != Graphic::Tags), "{graphic:?}");
        before = now;
    }
    assert!(before == 0);
    choice.switch_gaps();
    assert!(choice.gap_to == GapTo::Ahead);
}

#[test]
fn nothing_is_shown_before_there_is_something() {
    let mut captions = captions();
    assert!(captions.quads(&Choice::ALL, FULL_HD, 0.0, 0.0).is_empty());
    captions.look(story(), FRAME);
    captions.forget();
    assert!(captions.quads(&Choice::ALL, FULL_HD, 0.0, 0.0).is_empty());
}

#[test]
fn gaps_are_written_as_on_television() {
    assert!(gap_text(Gap::Road(1.26)) == "+1.3" && gap_text(Gap::Road(-0.2)) == "+0.0" && gap_text(Gap::Road(72.0)) == "+72.0");
    assert!(gap_text(Gap::Time(443)) == "+0.443" && gap_text(Gap::Time(12_443)) == "+12.443");
    assert!(gap_text(Gap::Time(72_443)) == "+1:12.443");
    assert!(gap_text(Gap::Laps(1)) == "+1 LAP" && gap_text(Gap::Laps(3)) == "+3 LAPS");
}

#[test]
fn a_name_stands_for_six_seconds_after_a_cut() {
    let mut recent = Recent::new();
    let wait = |recent: &mut Recent, followed: usize, seconds: f64| {
        for _ in 0..(seconds / FRAME).round() as usize {
            recent.look(&mut Story { followed, ..story() }, FRAME);
        }
    };
    wait(&mut recent, 7, 5.9);
    assert!(recent.has_name());
    wait(&mut recent, 7, 0.3);
    assert!(!recent.has_name());
    wait(&mut recent, 3, 0.1);
    assert!(recent.has_name());
}

#[test]
fn only_a_lap_that_beats_another_one_is_news() {
    let mut recent = Recent::new();
    let mut now = story();
    for line in &mut now.lines {
        line.best = None;
    }
    let mut look = |now: &Story, seconds: f64| {
        recent.look(&mut now.clone(), seconds);
        recent.best()
    };
    assert!(look(&now, FRAME).is_none());
    now.lines[0].best = Some(120_000);
    assert!(look(&now, FRAME).is_none(), "the first one beats nobody");
    now.lines[4].best = Some(121_000);
    assert!(look(&now, FRAME).is_none());
    now.lines[4].best = Some(119_000);
    assert!(look(&now, FRAME) == Some((7, 119_000)));
    assert!(look(&now, 5.0).is_some() && look(&now, 1.1).is_none());
}

#[test]
fn a_fight_needs_two_neighbours_that_are_close() {
    let fight = |change: &dyn Fn(&mut Story)| {
        let (mut recent, mut now) = (Recent::new(), story());
        change(&mut now);
        recent.look(&mut now, FRAME);
        recent.fight()
    };
    // Number 7 is the fifth, and 8 the fourth.
    assert!(fight(&|_| {}) == Some(((8, 7), Trend::Steady)));
    assert!(fight(&|now| now.rival = Some(6)) == Some(((7, 6), Trend::Steady)));
    assert!(fight(&|now| now.rival = Some(10)).is_none() && fight(&|now| now.rival = None).is_none());
    assert!(fight(&|now| now.lines[4].to_ahead = Some(Gap::Road(1.6))).is_none());
    assert!(fight(&|now| now.lines[4].to_ahead = Some(Gap::Laps(1))).is_none());
    assert!(fight(&|now| now.lines[3].state = State::Out).is_none());
    assert!(fight(&|now| now.part = Part::Practice(String::new())).is_none());
}

#[test]
fn a_gap_that_shrinks_is_told() {
    let trend = |rate: f64| {
        let mut recent = Recent::new();
        for i in 0..300 {
            let mut now = story();
            now.lines[4].to_ahead = Some(Gap::Road(1.0 + rate * i as f64 * FRAME));
            recent.look(&mut now, FRAME);
        }
        recent.fight().map(|(_, trend)| trend)
    };
    assert!(trend(-0.05) == Some(Trend::Closing) && trend(0.05) == Some(Trend::Opening) && trend(0.0) == Some(Trend::Steady));
}

/// What is shown is never older than half a second, and at once right when the order changes.
#[test]
fn gaps_hold_still_to_be_read() {
    let mut recent = Recent::new();
    let mut shown = Vec::new();
    for i in 0..240 {
        let gap = 1.0 + 0.1 * i as f64 * FRAME;
        let mut now = story();
        now.lines[1].to_leader = Some(Gap::Road(gap));
        recent.look(&mut now, FRAME);
        let Some(Gap::Road(seen)) = now.lines[1].to_leader else { panic!() };
        assert!((seen - gap).abs() < 0.1 * 0.55);
        if shown.last() != Some(&seen) {
            shown.push(seen);
        }
    }
    assert!((8..=9).contains(&shown.len()), "{}", shown.len());
    let mut now = story();
    now.lines.swap(0, 1);
    now.lines[1].to_leader = Some(Gap::Road(9.0));
    recent.look(&mut now, FRAME);
    assert!(now.lines[1].to_leader == Some(Gap::Road(9.0)));
}

#[test]
fn a_car_that_comes_back_is_off_a_moment_longer() {
    let mut recent = Recent::new();
    let mut look = |state: State, seconds: f64| {
        let mut now = story();
        now.lines[2].state = state;
        recent.look(&mut now, seconds);
        now.lines[2].state
    };
    assert!(look(State::Driving, FRAME) == State::Driving);
    assert!(look(State::Off, FRAME) == State::Off && look(State::Driving, 1.0) == State::Off);
    assert!(look(State::Driving, 1.0) == State::Driving);
    // Who is home isn't off.
    look(State::Off, FRAME);
    assert!(look(State::Finished { ticks: 5, laps_down: 0 }, FRAME) != State::Off);
}

/// A server may say anything.
#[test]
fn wild_numbers_and_names_do_no_harm() {
    let mut captions = captions();
    let mut wild = story();
    wild.title = "\u{1F3CE}".repeat(500);
    wild.part = Part::Race { lap: u32::MAX, laps: u32::MAX, is_start: true, is_won: false };
    wild.followed = usize::MAX;
    wild.rival = Some(usize::MAX);
    wild.lap_time = Some(u64::MAX);
    wild.sectors = vec![Sector { ticks: u64::MAX, best: Some(0), rank: Rank::Best, is_old: false }; 40];
    for (i, line) in wild.lines.iter_mut().enumerate() {
        line.name = ["", "\n\n", "<b>", "\u{202e}abc"][i % 4].repeat(1 + 90 * (i % 3));
        line.colour = [f32::NAN, f32::INFINITY, -1.0];
        line.to_leader = Some(Gap::Road([f64::NAN, f64::INFINITY, -1e300][i % 3]));
        line.to_ahead = line.to_leader;
        line.best = Some(u64::MAX - i as u64);
        line.place = Some(vec3(f64::NAN, f64::INFINITY, 1e300));
    }
    let mut car = snapshot(f64::NAN);
    car.next_gear = i32::MIN;
    car.control.throttle = f64::INFINITY;
    wild.car = Some(Driven { latest: car, front: axle(), rear: axle() });
    for part in [wild.part.clone(), Part::Results, Part::Lights(u32::MAX), Part::Practice("x".repeat(4000))] {
        for followed in [usize::MAX, 11, 5] {
            wild.part = part.clone();
            wild.followed = followed;
            for seconds in [f64::NAN, -1.0, f64::INFINITY, 0.0] {
                captions.look(wild.clone(), seconds);
                for size in [(0, 0), (1, 1), (37, 5000), (1920, 1080)] {
                    for quad in captions.quads(&Choice::ALL, size, 0.0, 0.0) {
                        assert!([quad.x, quad.y, quad.w, quad.h].iter().all(|x| x.is_finite()));
                    }
                }
            }
        }
    }
    captions.look(Story { lines: Vec::new(), ..story() }, FRAME);
    captions.quads(&Choice::ALL, FULL_HD, 0.0, 0.0);
}
