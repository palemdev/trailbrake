//! The situations. Most come from driving the simulated car, so that loads and slips are what the game will show.

use hud::{Attempt, Braked, Passage, Practice, PracticeStage, Quiet, Race, Rival, Sector, Sketch, SketchStretch};
use math::{vec3, Spline, Vec3};
use sim::{Car, Feedback, Observer, State};
use tb_types::{Aids, ControlInput, Fault, Lap, LapTime, LapTimes, Phase, Plane, Snapshot, SurfaceKind, DT, KMH_PER_M_S, RPM_PER_RAD_S};

pub struct Scene {
    pub name: &'static str,
    pub snapshot: Snapshot,
    pub phase: Phase,
    pub frames_per_second: f64,
    pub is_bright: bool,
    /// What the clock said a frame before, and what it says now.
    pub laps: Option<(LapTimes, LapTimes)>,
    pub race: Race,
    pub notice: Option<&'static str>,
    /// In place of the laps.
    pub practice: Option<Practice>,
    /// What the driver has switched on.
    pub aids: Aids,
    /// Where the car is on the track, as a share of a lap, if there is a track.
    pub place: Option<f64>,
}

const BEST: u64 = 107_482;

/// An invented circuit in m, for its shape on the map.
pub fn outline() -> Vec<Vec3> {
    let corners = [
        (0.0, 0.0), (0.0, 280.0), (60.0, 420.0), (190.0, 470.0), (420.0, 520.0), (760.0, 640.0), (1130.0, 700.0),
        (1190.0, 660.0), (1150.0, 600.0), (980.0, 540.0), (860.0, 430.0), (900.0, 330.0), (820.0, 250.0), (640.0, 290.0),
        (520.0, 220.0), (500.0, 40.0), (420.0, -60.0), (330.0, -20.0), (290.0, -140.0), (180.0, -260.0), (50.0, -240.0),
        (0.0, -140.0),
    ];
    let mut points = Vec::new();
    for (x, y) in corners {
        points.push(vec3(x, y, 0.0));
    }
    let mut outline = Vec::new();
    if let Some(line) = Spline::new(&points, true) {
        for i in 0..400 {
            outline.push(line.at(line.length() * i as f64 / 400.0).position);
        }
    }
    outline
}

fn clock(ticks: u64, sector: u32, is_valid: bool, last: Option<LapTime>, best: Option<u64>) -> LapTimes {
    LapTimes { lap: Lap::Timed { ticks, sector, is_valid }, last, best }
}

/// A lap of `ticks` ended 1.5 s ago, and the best one before took `best`.
fn just_done(ticks: u64, is_valid: bool, best: Option<u64>) -> Option<(LapTimes, LapTimes)> {
    let now_best = match best {
        Some(best) if !is_valid || best < ticks => Some(best),
        best => if is_valid { Some(ticks) } else { best },
    };
    let last = Some(LapTime { ticks, is_valid });
    Some((clock(ticks - 5, 2, is_valid, None, best), clock(1500, 0, true, last, now_best)))
}

/// Behind the ghost or ahead of it, with a sector that just ended or without.
fn race_of(name: &str) -> Race {
    let sector = |number: u32, ticks: u64, against: u64, is_valid: bool, is_best: bool| {
        Some(Sector { number, ticks, against: Some(against), is_valid, is_best })
    };
    let best = Race { rival: Some(Rival::Best), ..Race::NONE };
    match name {
        "lap-kerb" => Race { gap: Some(-312.0), sector: sector(1, 38_123, 38_435, true, true), ..best },
        "lap-invalid" | "lap-invalid-bright" => Race { gap: Some(1240.0), sector: sector(1, 39_675, 38_435, false, false), ..best },
        "lap-better" | "lap-better-bright" => Race { gap: Some(-3.0), sector: sector(3, 31_002, 31_347, true, true), ..best },
        "lap-worse" => Race { gap: Some(4.0), sector: sector(3, 32_207, 31_002, true, false), ..best },
        "lap-hour" => Race { rival: Some(Rival::Earlier), ..Race::NONE },
        "lap-error" => Race { rival: Some(Rival::Picked), gap: Some(870.0), ..Race::NONE },
        "lap-stalled" => Race { gap: Some(65_000.0), sector: sector(1, 61_935, 38_435, true, false), ..best },
        _ => Race::NONE,
    }
}

fn passage(ticks: u64, braked: Braked, lowest: f64, last: f64) -> Passage {
    Passage { ticks, braked, lowest_speed: lowest / KMH_PER_M_S, last_speed: last / KMH_PER_M_S }
}

/// An exercise with a few attempts.
fn practice_of(name: &str) -> Option<Practice> {
    let first = passage(12_480, Braked::After(84.0), 71.0, 128.0);
    let best = passage(12_105, Braked::After(92.0), 74.0, 131.0);
    let worse = Attempt { number: 4, failure: None, passage: passage(12_391, Braked::After(97.0), 69.0, 126.0), against: Some(best) };
    let failed = |number: u32, failure: &'static str| Attempt { number, failure: Some(failure), ..worse };
    let attempts = vec![
        worse,
        failed(3, "Off the track"),
        Attempt { number: 2, passage: best, against: Some(first), ..worse },
        failed(1, "Restarted"),
    ];
    let own = Some(input(-0.05, 0.0, 0.6));
    let of = |stage: PracticeStage, attempts: Vec<Attempt>| {
        let last = attempts.first().copied().unwrap_or(Attempt { number: 0, failure: None, passage: first, against: None });
        Some(Practice {
            stage,
            number: 5,
            gap: Some(-234.0),
            best: Some(best),
            last,
            own,
            goal: Some(String::from("BRAKED TOO EARLY, GOAL 0 OF 3")),
            piece: Some((0.85, 0.12)),
            corners: ["Kanzel", "Heimkehr"].map(String::from).into(),
            headline: attempts.is_empty().then(|| String::from("Kanzel, then Heimkehr")),
            words: (!attempts.is_empty()).then(|| String::from("Slowest so far, but the best exit: braked 43 m earlier than in attempt 2. 1.5 km/h short of the goal")),
            attempts,
            quiet: None,
        })
    };
    let first = |stage: PracticeStage, title: &str, text: &str| {
        let quiet = Quiet { label: String::from("Köhlerkehre, try 3 of 5"), title: String::from(title), text: String::from(text) };
        of(stage, Vec::new()).map(|practice| Practice { quiet: Some(quiet), ..practice })
    };
    let lead = |left: u32| PracticeStage::LeadIn { left, of: 2_540 };
    match name {
        "practice-first" => of(lead(2_400), Vec::new()),
        "practice-lead" => of(lead(1_300), attempts),
        "practice-go" => of(PracticeStage::Driving { ticks: 200 }, attempts),
        "practice-drive" => of(PracticeStage::Driving { ticks: 6_234 }, attempts),
        "practice-better" => of(PracticeStage::Over, attempts[2..].to_vec()),
        "practice-worse" => of(PracticeStage::Over, attempts),
        "practice-failed" => of(PracticeStage::Over, attempts[1..].to_vec()),
        "first-lead" => first(lead(1_300), "Brake first, then turn", "All you have to do is get round"),
        "first-hint" => first(PracticeStage::Driving { ticks: 6_234 }, "Brake where the road turns orange", "Left trigger"),
        "first-over" => first(PracticeStage::Over, "Slow enough. Now easier on the throttle as you turn.", ""),
        _ => None,
    }
}

/// The review of an exercise in the last corners.
pub fn sketch(outline: &[Vec3]) -> Sketch {
    let count = outline.len();
    let stretch = |name: &str, to: f64, lost: f64, detail: &str| SketchStretch { name: String::from(name), to, lost: Some(lost), detail: String::from(detail) };
    Sketch {
        line: outline[count / 2..count * 3 / 4].to_vec(),
        stretches: vec![
            stretch("Kanzel", 0.45, 118.0, "104 km/h, computer 110 km/h"),
            stretch("Heimkehr", 0.8, -32.0, "131 km/h, computer 129 km/h"),
            stretch("After Heimkehr", 1.0, 4.0, ""),
        ],
        own: Some(0.12),
        other: Some(0.2),
        own_text: String::from("You braked after 48 m"),
        other_text: String::from("The computer braked after 80 m"),
    }
}

fn input(steering: f64, throttle: f64, brake: f64) -> ControlInput {
    ControlInput { steering, throttle, brake, ..ControlInput::NONE }
}

/// The car on its way at `speed` m/s in `gear`.
fn rolling(car: &Car, speed: f64, gear: i32) -> State {
    let mut state = sim::initial(car);
    let spin = speed / 0.302;
    state.chassis.velocity = vec3(speed, 0.0, 0.0);
    state.powertrain.wheel_spin = [spin; 4];
    if gear > 0 {
        let ratio = car.powertrain.gear_ratios[gear as usize - 1] * car.powertrain.final_ratio;
        state.powertrain.engine_speed = spin * ratio;
    }
    state.powertrain.gear = gear;
    state.powertrain.next_gear = gear;
    state
}

fn drive(car: &Car, mut state: State, control: ControlInput, seconds: f64) -> Snapshot {
    let mut feedback = Feedback::NONE;
    for _ in 0..(seconds / DT) as u32 {
        if let Ok(felt) = sim::step(car, &Plane::FLAT, &mut state, &control) {
            feedback = felt;
        }
    }
    let power = &state.powertrain;
    println!(
        "  {:.1} km/h, {:.0} rpm in {}, loads {:.0?}, spin {:.1?}, {:?}",
        state.chassis.velocity.length() * KMH_PER_M_S,
        power.engine_speed * RPM_PER_RAD_S,
        power.gear,
        feedback.loads,
        power.wheel_spin,
        feedback.acceleration,
    );
    Observer::new(car).after(car, &Plane::FLAT, &state, &control, &feedback)
}

pub fn all(car: &Car) -> Vec<Scene> {
    let mut scenes = Vec::new();
    let mut add = |name: &'static str, snapshot: Snapshot, phase: Phase, is_bright: bool| {
        let (laps, notice, place) = (None, None, None);
        let aids = match name {
            // Nothing keeps the wheels of the first two from slipping.
            "locked" | "sliding" | "aids-off" | "aids-off-paused" => Aids::NONE,
            "aids-without-tc" => Aids { has_traction_control: false, ..Aids::ALL },
            _ => Aids::ALL,
        };
        let frames_per_second = 143.7;
        let race = Race::NONE;
        scenes.push(Scene { name, snapshot, phase, frames_per_second, is_bright, laps, race, notice, practice: None, aids, place });
    };
    let standing = drive(car, sim::initial(car), input(0.0, 0.0, 0.0), 1.0);
    add("standstill", standing, Phase::Running, false);

    // The task's numbers, which no gear of this car has together, on loads and slips of a real corner.
    let mut corner = drive(car, rolling(car, 33.5, 4), input(0.085, 0.45, 0.0), 1.5);
    corner.gear = 3;
    corner.next_gear = 3;
    corner.engine_speed = 5000.0 / RPM_PER_RAD_S;
    let factor = 120.0 / KMH_PER_M_S / corner.body.velocity.length();
    corner.body.velocity = corner.body.velocity * factor;
    add("cornering", corner, Phase::Running, false);
    add("cornering-bright", corner, Phase::Running, true);

    add("near-limit", drive(car, rolling(car, 33.5, 4), input(0.2, 0.6, 0.0), 1.2), Phase::Running, false);
    add("limiter", drive(car, rolling(car, 12.0, 1), input(0.0, 1.0, 0.0), 3.0), Phase::Running, false);
    add("shift-hint", drive(car, rolling(car, 23.0, 2), input(-0.02, 1.0, 0.0), 0.25), Phase::Running, true);
    add("locked", drive(car, rolling(car, 35.0, 4), input(0.0, 0.0, 1.0), 0.6), Phase::Running, false);
    add("sliding", drive(car, rolling(car, 22.0, 2), input(-0.5, 1.0, 0.0), 1.0), Phase::Running, false);

    // In front warm on the left and worn on the right, behind too cold and too hot.
    let mut tyres = corner;
    for (wheel, (temperature, wear)) in tyres.wheels.iter_mut().zip([(58.0, 0.12), (74.0, 0.88), (24.0, 0.0), (131.0, 1.0)]) {
        wheel.tread_temperature = temperature;
        wheel.wear = wear;
    }
    add("tyres", tyres, Phase::Running, false);
    add("tyres-bright", tyres, Phase::Running, true);

    let aided = |control: ControlInput| ControlInput { aids: Aids::ALL, ..control };
    let braked = drive(car, rolling(car, 35.0, 4), aided(input(0.0, 0.0, 1.0)), 0.6);
    let launched = drive(car, rolling(car, 12.5, 2), aided(input(0.4, 1.0, 0.0)), 1.0);
    add("aids-on", corner, Phase::Running, false);
    add("aids-abs-acts", braked, Phase::Running, false);
    add("aids-abs-acts-bright", braked, Phase::Running, true);
    add("aids-tc-acts", launched, Phase::Running, false);
    add("aids-without-tc", braked, Phase::Running, false);
    add("aids-off", corner, Phase::Running, false);
    add("aids-off-paused", corner, Phase::Paused, false);

    let mut stalled = standing;
    stalled.is_stalled = true;
    stalled.engine_speed = 0.0;
    add("stalled", stalled, Phase::Running, false);
    add("paused", corner, Phase::Paused, false);
    let mut faulted = corner;
    faulted.fault = Some(Fault::OutOfRange);
    add("faulted", faulted, Phase::Faulted, true);

    let mut strange = standing;
    strange.gear = -1;
    strange.next_gear = -1;
    strange.body.velocity = vec3(f64::NAN, 0.0, 0.0);
    strange.engine_speed = f64::INFINITY;
    for (wheel, load) in strange.wheels.iter_mut().zip([f64::NAN, f64::INFINITY, -1.0, 1e300]) {
        wheel.load = load;
        wheel.tread_temperature = load;
        wheel.wear = load;
    }
    strange.acceleration = vec3(f64::NAN, 1e300, 0.0);
    strange.control = input(f64::NAN, f64::NAN, 2.0);
    add("strange", strange, Phase::Running, false);

    let mut on_track = |name: &'static str, laps: Option<(LapTimes, LapTimes)>, place: f64, is_bright: bool| {
        let mut scene = Scene {
            name,
            snapshot: corner,
            phase: Phase::Running,
            frames_per_second: 143.7,
            is_bright,
            laps,
            race: race_of(name),
            notice: None,
            practice: practice_of(name),
            aids: Aids::ALL,
            place: Some(place),
        };
        match name {
            "lap-kerb" => {
                scene.snapshot.wheels[1].surface = SurfaceKind::Kerb;
                scene.snapshot.wheels[3].surface = SurfaceKind::Kerb;
            }
            "lap-invalid" => {
                scene.snapshot.wheels[0].surface = SurfaceKind::Grass;
                scene.snapshot.wheels[1].surface = SurfaceKind::Kerb;
                scene.snapshot.wheels[2].surface = SurfaceKind::Gravel;
                scene.snapshot.wheels[3].surface = SurfaceKind::Gravel;
            }
            "lap-none" => {
                scene.snapshot = standing;
                scene.notice = Some("Recovered");
            }
            "lap-error" | "lap-error-paused" => {
                scene.notice = Some(
                    "content/cars/roadster.car, line 143: \u{201c}ride_height\u{201d} has to be between 0.05 and 0.4 m, and it is \
                     1.2. The car stays as it was. Fix the file and press F5 to read it once more, or go on driving with \
                     what is loaded \u{2013} nothing is lost. Gr\u{fc}n, 赤.",
                );
            }
            "lap-stalled" => {
                scene.snapshot = stalled;
                scene.notice = Some("The car's file was read again");
            }
            _ => {}
        }
        if name == "lap-error-paused" || name == "lap-paused" {
            scene.phase = Phase::Paused;
        }
        scenes.push(scene);
    };
    let last = Some(LapTime { ticks: 108_013, is_valid: true });
    let timed = |ticks: u64, sector: u32, is_valid: bool| {
        let now = clock(ticks, sector, is_valid, last, Some(BEST));
        Some((now, now))
    };
    let still = |lap: Lap| {
        let now = LapTimes { lap, last: None, best: None };
        Some((now, now))
    };
    on_track("lap-none", still(Lap::None), 0.99, false);
    on_track("lap-out", still(Lap::Out), 0.9, true);
    on_track("lap-kerb", timed(61_234, 1, true), 0.55, false);
    on_track("lap-invalid", timed(71_934, 1, false), 0.65, false);
    on_track("lap-invalid-bright", timed(71_934, 1, false), 0.65, true);
    on_track("lap-first", just_done(BEST, true, None), 0.02, false);
    on_track("lap-better", just_done(BEST, true, Some(107_827)), 0.02, false);
    on_track("lap-better-bright", just_done(BEST, true, Some(107_827)), 0.02, true);
    on_track("lap-worse", just_done(108_687, true, Some(BEST)), 0.02, false);
    on_track("lap-not-counted", just_done(101_111, false, Some(BEST)), 0.02, false);
    on_track("lap-hour", timed(3_671_934, 1, true), 0.4, false);
    on_track("lap-error", timed(31_934, 0, true), 0.3, false);
    on_track("lap-error-paused", timed(31_934, 0, true), 0.3, false);
    on_track("lap-paused", timed(31_934, 0, true), 0.3, true);
    on_track("lap-stalled", timed(31_934, 0, true), 0.3, true);
    for name in [
        "practice-first", "practice-lead", "practice-go", "practice-drive", "practice-better", "practice-worse", "practice-failed",
        "first-lead", "first-hint", "first-over",
    ] {
        on_track(name, None, 0.3, name == "practice-worse");
    }
    scenes
}
