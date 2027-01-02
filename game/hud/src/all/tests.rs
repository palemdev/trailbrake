use super::lamps::{Lamp, Lamps};
use super::laps::{finished, Finished};
use canvas::Map;
use canvas::{clock, difference, fixed, short};
use super::race::{self, gap_text};
use super::gauges::{AMBER, BLUE, DARK, GREEN, INK, QUIET, RED};
use super::tyre::{grip, Grip};
use super::practice::{braked_text, lit};
use super::{Arranged, Layout, Part, Spot, PARTS};
use super::{Attempt, Banner, BannerKind, Braked, Corner, Parts, Passage, Practice, PracticeStage, Quiet, Dot, Force, Hud, Lights, Nearby, Race, RaceView, Radar, Rival, Row, Sector, Style, Table, Tag, LAMPS};
use super::{lost_text, Sketch, SketchStretch};
use super::{Sign, DASH_HEIGHT, DASH_WIDTH};
use canvas::{shape_of, shapes, Cell, Sheet, Size, BAR, DISC, WIDTH};
use math::{vec3, Vec3, IDENTITY, ZERO};
use tb_types::{Aids, AidsReport, AxleInfo, Body, CarInfo, ControlInput, Lap, LapTime, LapTimes, Phase, Quad, Ribs, Snapshot, SurfaceKind, Wheel, WHITE};

const FULL_HD: (u32, u32) = (1920, 1080);
/// Turns per minute into rad/s.
const RPM: f64 = std::f64::consts::PI / 30.0;

fn near(a: f64, b: f64, by: f64) -> bool {
    (a - b).abs() <= by
}

fn axle(position: f64, load_at_rest: f64) -> AxleInfo {
    AxleInfo {
        position,
        track: 1.5,
        wheel_radius: 0.306,
        wheel_width: 0.2,
        load_at_rest,
        peak_slip_ratio: 0.12,
        peak_slip_tangent: 0.167,
        warm_from: 30.0,
        warm_to: 80.0,
    }
}

/// Much like content/cars/roadster.car, but with the same torque at every speed, so that only the limiter calls for a
/// shift.
fn car() -> CarInfo {
    CarInfo {
        front: axle(1.245, 2304.0),
        rear: axle(-1.105, 2601.0),
        is_front_driven: false,
        mass_height: 0.47,
        length: 3.96,
        width: 1.74,
        steering_lock: 0.5585,
        turning_grip: 9.4,
        turning_grip_by_square: 0.0002,
        locking_pedal: 0.735,
        locking_pedal_by_square: 0.0,
        grip_left: tb_types::GripLeft::ALL,
        idle_speed: 850.0 * RPM,
        speed_limit: 7500.0 * RPM,
        peak_torque: 215.0,
        cylinders: 4,
        shift_speeds: vec![7050.0 * RPM; 5],
        gear_ratios: vec![13.5, 9.2, 6.9, 5.4, 4.3, 3.3],
    }
}

fn wheel(load: f64) -> Wheel {
    Wheel {
        centre: ZERO,
        steer: 0.0,
        lean: 0.0,
        angle: 0.0,
        spin: 0.0,
        load,
        slip_ratio: 0.0,
        slip_tangent: 0.0,
        grip_used: 0.0,
        tread_temperature: 50.0,
        wear: 0.0,
        condition: 1.0,
        surface: SurfaceKind::Asphalt,
        ribs: Ribs::NONE,
        bumps: 0.0,
    }
}

fn standing() -> Snapshot {
    Snapshot {
        tick: 0,
        epoch: 0,
        fault: None,
        body: Body { position: ZERO, velocity: ZERO, orientation: IDENTITY, angular_velocity: ZERO },
        acceleration: vec3(0.0, 0.0, 9.81),
        wheels: [wheel(2300.0), wheel(2300.0), wheel(2600.0), wheel(2600.0)],
        engine_speed: 850.0 * RPM,
        engine_torque: 0.0,
        is_stalled: false,
        gear: 1,
        next_gear: 1,
        control: ControlInput::NONE,
        aids: AidsReport::NONE,
        rack_force: 0.0,
        place: None,
        last_blow: None,
        wall_speed: 0.0,
    }
}

/// 120 km/h in third with 4000 rpm, half throttle and half steering to the left.
fn driving() -> Snapshot {
    let mut snapshot = standing();
    snapshot.body.velocity = vec3(120.0 / 3.6, 0.0, 0.0);
    snapshot.gear = 3;
    snapshot.next_gear = 3;
    snapshot.engine_speed = 4000.0 * RPM;
    for wheel in &mut snapshot.wheels {
        wheel.spin = 110.0;
    }
    snapshot.control.throttle = 0.5;
    snapshot.control.steering = 0.5;
    snapshot
}

/// Nothing in it is a sensible number.
fn broken(value: f64) -> Snapshot {
    let mut snapshot = driving();
    snapshot.body.velocity = vec3(value, value, value);
    snapshot.engine_speed = value;
    snapshot.gear = i32::MIN;
    snapshot.next_gear = i32::MAX;
    for wheel in &mut snapshot.wheels {
        wheel.spin = value;
        wheel.load = value;
        wheel.slip_ratio = value;
        wheel.slip_tangent = -value;
        wheel.grip_used = value;
        wheel.tread_temperature = value;
        wheel.wear = value;
    }
    snapshot.acceleration = vec3(value, -value, value);
    snapshot.aids = AidsReport { brakes: [value; 4], throttle: value, reference_speed: value };
    snapshot.control = ControlInput { steering: value, throttle: value, brake: value, ..ControlInput::NONE };
    snapshot
}

fn quads(snapshot: &Snapshot) -> Vec<Quad> {
    Hud::new(&car(), WHITE).quads(snapshot, Phase::Running, 144.0, FULL_HD)
}

fn timed(ticks: u64, last: Option<u64>, best: Option<u64>) -> LapTimes {
    let last = match last {
        Some(ticks) => Some(LapTime { ticks, is_valid: true }),
        None => None,
    };
    LapTimes { lap: Lap::Timed { ticks, sector: 1, is_valid: true }, last, best }
}

/// 1 km square, driven to the left from its bottom left corner.
fn square() -> Vec<Vec3> {
    vec![ZERO, vec3(1000.0, 0.0, 5.0), vec3(1000.0, 1000.0, 5.0), vec3(0.0, 1000.0, 0.0)]
}

const LONG: &str = "content/cars/roadster.car, line 143: the front spring has to be between 1000 and 1000000 N/m, and it \
    is 12. The car stays as it was, so go on driving, or mend the file and read it once more. There is more to say about \
    it than there is room for, and so this text ends in three dots at last, wherever that may be in this window.";

/// With the widest numbers.
fn racing(gap: f64, is_best: bool) -> Race {
    let sector = Sector { number: 2, ticks: 88_888, against: Some(188_888), is_valid: true, is_best };
    Race { rival: Some(Rival::Earlier), gap: Some(gap), sector: Some(sector) }
}

fn tag(x: f64, y: f64, solid: f64) -> Tag {
    Tag { text: String::from("WWWWWWWWWWWWWWWW"), x, y, solid }
}

/// With names and times as wide as they get.
fn crowd(count: usize) -> Table {
    let row = |i: usize| Row {
        name: String::from("WWWWWWWWWWWWWWWW"),
        value: String::from("99:59:59.999"),
        is_own: i == 1,
        is_quiet: i == 2,
    };
    let (title, note, foot) = (String::from("A server with a name"), String::from("12:34"), String::from("4 broadcast"));
    Table { title, note, rows: (0..count).map(row).collect(), foot }
}

/// Of the design: as it was made, the smallest and the largest.
const SHARES: [f64; 3] = [1.0, 0.6, 1.25];

/// Shows all there is at once, but for the names above cars, which may be anywhere.
fn full() -> Hud {
    let mut hud = Hud::new(&car(), WHITE);
    hud.set_aids(Aids::ALL, &aided());
    hud.set_laps(Some(timed(107_000, None, Some(107_500))), None);
    hud.set_laps(Some(timed(1500, Some(107_100), Some(107_100))), None);
    hud.set_map(square());
    hud.set_race(racing(-61_234.0, false));
    hud.set_notice(Some(String::from(LONG)));
    hud.set_table(Some(crowd(12)));
    hud.set_ping(Some(u32::MAX));
    hud.set_force(Some(Force { share: -0.5, is_at_limit: true }));
    hud
}

fn is_at(quad: &Quad, x: f64, y: f64, w: f64, h: f64) -> bool {
    near(quad.x as f64, x, 0.01) && near(quad.y as f64, y, 0.01) && near(quad.w as f64, w, 0.01) && near(quad.h as f64, h, 0.01)
}

fn count_at(quads: &[Quad], x: f64, y: f64, w: f64, h: f64) -> usize {
    let mut count = 0;
    for quad in quads {
        if is_at(quad, x, y, w, h) {
            count += 1;
        }
    }
    count
}

/// Whether the quad shows all of this part of the image. Plain ones show none.
fn shows(sheet: &Sheet, quad: &Quad, cell: Cell) -> bool {
    let (width, height) = (WIDTH as f64, sheet.height as f64);
    near(quad.u0 as f64 * width, cell.x as f64, 0.01)
        && near(quad.v0 as f64 * height, cell.y as f64, 0.01)
        && near(quad.u1 as f64 * width, (cell.x + cell.width) as f64, 0.01)
        && near(quad.v1 as f64 * height, (cell.y + cell.height) as f64, 0.01)
}

fn size_of(sheet: &Sheet, capital: f64) -> &Size {
    for size in &sheet.sizes {
        if size.measures.capital == capital {
            return size;
        }
    }
    panic!("no such size");
}

/// Where the character is shown in letters of this size.
fn places(quads: &[Quad], sheet: &Sheet, capital: f64, code: u8) -> Vec<(f64, f64)> {
    let cell = size_of(sheet, capital).cell(code).unwrap();
    let mut places = Vec::new();
    for quad in quads {
        if shows(sheet, quad, cell) {
            places.push((quad.x as f64, quad.y as f64));
        }
    }
    places
}

#[test]
fn numbers_have_no_surprises() {
    assert!(fixed(0.0, 0, 999.0) == "0");
    assert!(fixed(-0.0, 1, 999.0) == "0.0");
    assert!(fixed(-0.04, 1, 999.0) == "0.0");
    assert!(fixed(-0.06, 1, 999.0) == "-0.1");
    assert!(fixed(0.05, 2, 999.0) == "0.05");
    assert!(fixed(99.96, 1, 999.0) == "100.0");
    assert!(fixed(119.5, 0, 999.0) == "120");
    assert!(fixed(1234.5678, 3, 9999.0) == "1234.568");
    assert!(fixed(1e300, 1, 99.9) == "99.9");
    assert!(fixed(-1e300, 0, 999.0) == "-999");
    assert!(fixed(f64::NAN, 1, 999.0) == "-");
    assert!(fixed(f64::INFINITY, 0, 999.0) == "-");
    assert!(fixed(f64::NEG_INFINITY, 2, 999.0) == "-");
}

#[test]
fn gears_have_names() {
    assert!(super::gauges::gear_name(-1) == "R");
    assert!(super::gauges::gear_name(0) == "N");
    assert!(super::gauges::gear_name(1) == "1");
    assert!(super::gauges::gear_name(12) == "12");
}

#[test]
fn speed_is_where_it_belongs() {
    // At 72 pixels, a digit is 33 + 9 wide with 5 on both sides. The number ends at 1920 - 24 - 372 + 268 = 1792, and
    // stands on 1080 - 24 - 188 + 70 + 72 = 1010.
    let sheet = Sheet::new();
    let shown = quads(&driving());
    assert!(places(&shown, &sheet, 72.0, b'1') == [(1641.0, 938.0)]);
    assert!(places(&shown, &sheet, 72.0, b'2') == [(1693.0, 938.0)]);
    assert!(places(&shown, &sheet, 72.0, b'0') == [(1745.0, 938.0)]);
    assert!(count_at(&shown, 1641.0, 938.0, 42.0, 72.0) == 1);
    // One digit stands where the last one of three does.
    assert!(places(&quads(&standing()), &sheet, 72.0, b'0') == [(1745.0, 938.0)]);
    // It is the same going backwards.
    let mut back = driving();
    back.body.velocity = vec3(-120.0 / 3.6, 0.0, 0.0);
    assert!(places(&quads(&back), &sheet, 72.0, b'1') == [(1641.0, 938.0)]);
}

#[test]
fn the_gear_to_come_is_shown() {
    let sheet = Sheet::new();
    assert!(places(&quads(&driving()), &sheet, 43.0, b'3').len() == 1);
    let mut shifting = driving();
    shifting.next_gear = 4;
    let shown = quads(&shifting);
    assert!(places(&shown, &sheet, 43.0, b'3').is_empty() && places(&shown, &sheet, 43.0, b'4').len() == 1);
}

#[test]
fn bars_are_as_long_as_their_values() {
    // The right panel begins at (1524, 868), and its bars at 1544 and 332 wide.
    let shown = quads(&driving());
    // The rev bar ends at 8000: 4000 is half of it, 850 is 35 pixels, and 7500 is 311.
    assert!(count_at(&shown, 1544.0, 888.0, 35.0, 14.0) == 1);
    assert!(count_at(&shown, 1579.0, 888.0, 131.0, 14.0) == 1);
    assert!(count_at(&shown, 1855.0, 888.0, 21.0, 14.0) == 1);
    // Throttle: half of 54, at the bottom of the bar. The brake has only its empty bar.
    assert!(count_at(&shown, 1864.0, 965.0, 12.0, 27.0) == 1);
    assert!(count_at(&shown, 1864.0, 938.0, 12.0, 54.0) == 1);
    assert!(count_at(&shown, 1846.0, 938.0, 12.0, 54.0) == 1);
    // Steering: half of 166, to the left of the middle at 1710.
    assert!(count_at(&shown, 1627.0, 1026.0, 83.0, 10.0) == 1);
    let mut right = driving();
    right.control.steering = -1.0;
    right.control.brake = 1.0;
    let shown = quads(&right);
    assert!(count_at(&shown, 1710.0, 1026.0, 166.0, 10.0) == 1);
    assert!(count_at(&shown, 1846.0, 938.0, 12.0, 54.0) == 2);
}

#[test]
fn the_force_of_the_wheel_is_below_the_steering() {
    let bars = |force: Option<Force>| {
        let mut hud = Hud::new(&car(), WHITE);
        hud.set_force(force);
        hud.quads(&driving(), Phase::Running, 60.0, (1920, 1080))
    };
    let without = bars(None);
    // Of 166 to each side of the middle at 1710. NaN is none.
    for (share, x, w) in [(0.5, 1627.0, 83.0), (-1.0, 1710.0, 166.0), (-7.0, 1710.0, 166.0), (f64::NAN, 0.0, 0.0)] {
        let colours = [false, true].map(|is_at_limit| {
            let shown = bars(Some(Force { share, is_at_limit }));
            assert!(count_at(&shown, 1544.0, 1042.0, 332.0, 5.0) == 1);
            assert!(shown.len() == without.len() + if w > 0.0 { 2 } else { 1 });
            shown.iter().find(|quad| is_at(quad, x, 1042.0, w, 5.0)).map(|quad| quad.colour)
        });
        assert!(colours[0].is_some() == (w > 0.0) && (w == 0.0 || colours[0] != colours[1]));
    }
    assert!(count_at(&without, 1544.0, 1042.0, 332.0, 5.0) == 0);
}

/// ABS holds one wheel at 0.5 of a full brake, and traction control has as much to do.
fn aided() -> Snapshot {
    let mut snapshot = driving();
    snapshot.tick = 5000;
    snapshot.control.brake = 1.0;
    snapshot.control.throttle = 1.0;
    snapshot.aids.brakes[2] = 0.5;
    snapshot.aids.throttle = 0.5;
    snapshot
}

#[test]
fn a_lamp_is_lit_while_its_aid_acts_and_a_moment_after() {
    let acting = aided();
    let idle = |ticks: u64| Snapshot { tick: acting.tick + ticks, aids: AidsReport::NONE, ..acting };
    let mut lamps = Lamps::new();
    assert!(lamps.shown(&acting) == (Lamp::Off, Lamp::Off));
    lamps.set(Aids::ALL, &idle(0));
    assert!(lamps.shown(&idle(0)) == (Lamp::Waiting, Lamp::Waiting));
    lamps.set(Aids::ALL, &acting);
    // Also for as long as a pause lasts.
    for _ in 0..1000 {
        lamps.set(Aids::ALL, &acting);
        assert!(lamps.shown(&acting) == (Lamp::Acting, Lamp::Acting));
    }
    lamps.set(Aids::ALL, &idle(249));
    assert!(lamps.shown(&idle(249)) == (Lamp::Acting, Lamp::Acting));
    assert!(lamps.shown(&idle(250)) == (Lamp::Waiting, Lamp::Waiting));
    // Not for a car that was put somewhere else, whether its ticks go on or not.
    for tick in [0, 5010] {
        let elsewhere = Snapshot { epoch: 1, tick, ..idle(0) };
        assert!(lamps.shown(&elsewhere) == (Lamp::Waiting, Lamp::Waiting));
    }
    // A cap that only follows the pedal is no aid at work.
    let mut following = acting;
    following.aids = AidsReport { brakes: [0.985; 4], throttle: 0.985, ..AidsReport::NONE };
    let mut lamps = Lamps::new();
    lamps.set(Aids::ALL, &following);
    assert!(lamps.shown(&following) == (Lamp::Waiting, Lamp::Waiting));
}

/// What the game says counts, and not what the snapshot was driven with.
#[test]
fn an_aid_that_is_off_has_no_light() {
    let acting = aided();
    let mut lamps = Lamps::new();
    lamps.set(Aids::ALL, &acting);
    lamps.set(Aids { has_abs: false, has_traction_control: true }, &acting);
    assert!(lamps.shown(&acting) == (Lamp::Off, Lamp::Acting));
    // Back on, it has to act anew.
    let later = Snapshot { tick: 5010, aids: AidsReport::NONE, ..acting };
    lamps.set(Aids { has_abs: true, has_traction_control: false }, &later);
    assert!(lamps.shown(&later) == (Lamp::Waiting, Lamp::Off));
}

#[test]
fn the_lamps_are_beside_the_pedals() {
    // 274 further in than the panel at (1524, 868), and 70 and 95 down. With corners of 4, 12 of their 20 are one piece.
    let show = |aids: Aids, snapshot: &Snapshot| {
        let mut hud = Hud::new(&car(), WHITE);
        hud.set_aids(aids, snapshot);
        hud.quads(snapshot, Phase::Running, 144.0, FULL_HD)
    };
    let back = |quads: &[Quad], y: f64| {
        let mut found = Vec::new();
        for quad in quads {
            if is_at(quad, 1798.0, y + 4.0, 40.0, 12.0) {
                found.push(quad.colour);
            }
        }
        found
    };
    let mut only_abs = aided();
    only_abs.aids.throttle = 1.0;
    let shown = show(Aids::ALL, &only_abs);
    let (abs, traction_control) = (back(&shown, 938.0), back(&shown, 963.0));
    assert!(abs.len() == 1 && abs[0] == super::gauges::AMBER);
    assert!(traction_control.len() == 1 && traction_control[0] == super::gauges::TRACK);
    // Struck out, through the middle.
    let shown = show(Aids::NONE, &only_abs);
    assert!(back(&shown, 938.0).is_empty() && back(&shown, 963.0).is_empty());
    assert!(count_at(&shown, 1798.0, 948.0, 40.0, 1.0) == 1 && count_at(&shown, 1798.0, 973.0, 40.0, 1.0) == 1);
}

#[test]
fn a_word_below_the_gear_says_that_it_changes_by_itself() {
    let count = |is_automatic: bool| {
        let mut hud = Hud::new(&car(), WHITE);
        hud.set_automatic(is_automatic);
        hud.quads(&driving(), Phase::Running, 144.0, FULL_HD).len()
    };
    // Its four letters.
    assert!(count(true) == count(false) + 4);
}

#[test]
fn the_dot_goes_where_the_car_is_pushed() {
    // 1 g is at two thirds of the radius of 58. The middle is at (316, 946), and
    // the dot has a radius of 6.
    let mut snapshot = driving();
    let dot = |snapshot: &Snapshot, x: f64, y: f64| count_at(&quads(snapshot), x - 6.0, y - 6.0, 12.0, 12.0) == 1;
    assert!(dot(&snapshot, 316.0, 946.0));
    snapshot.acceleration = vec3(0.0, 9.81, 9.81);
    assert!(dot(&snapshot, 277.0, 946.0));
    snapshot.acceleration = vec3(-9.81, 0.0, 9.81);
    assert!(dot(&snapshot, 316.0, 985.0));
    // 5 g is beyond the edge, where it stays.
    snapshot.acceleration = vec3(49.05, 0.0, 9.81);
    assert!(dot(&snapshot, 316.0, 888.0));
}

#[test]
fn shifts_are_hinted_where_they_help() {
    let revs = super::Revs::of(&car());
    assert!(near(revs.limit, 7500.0, 1e-6) && revs.end == 8000.0 && revs.step == 1000.0 && near(revs.idle, 850.0, 1e-6));
    let mut snapshot = driving();
    snapshot.control.throttle = 1.0;
    snapshot.engine_speed = 7049.0 * RPM;
    assert!(!revs.wants_shift(&snapshot));
    snapshot.engine_speed = 7051.0 * RPM;
    assert!(revs.wants_shift(&snapshot));
    snapshot.control.throttle = 0.0;
    assert!(!revs.wants_shift(&snapshot));
    snapshot.control.throttle = 1.0;
    for gear in [-1, 0, 6] {
        snapshot.gear = gear;
        snapshot.next_gear = gear;
        assert!(!revs.wants_shift(&snapshot));
    }
    // Each gear has its own.
    let mut early = car();
    early.shift_speeds[0] = 5700.0 * RPM;
    let revs = super::Revs::of(&early);
    snapshot.gear = 1;
    snapshot.next_gear = 1;
    snapshot.engine_speed = 5650.0 * RPM;
    assert!(!revs.wants_shift(&snapshot));
    snapshot.engine_speed = 5750.0 * RPM;
    assert!(revs.wants_shift(&snapshot));
}

#[test]
fn tyres_are_told_apart() {
    let fast = 120.0 / 3.6;
    let seen = |spin: f64, grip_used: f64, load: f64, speed: f64| {
        grip(&Wheel { spin, grip_used, ..wheel(load) }, speed, 0.306)
    };
    assert!(seen(110.0, 0.5, 2000.0, fast) == Grip::Calm);
    assert!(seen(110.0, 1.0, 2000.0, fast) == Grip::Near);
    assert!(seen(110.0, 2.0, 2000.0, fast) == Grip::Sliding);
    assert!(seen(110.0, 2.0, 0.0, fast) == Grip::Calm);
    assert!(seen(0.0, 2.0, 2000.0, fast) == Grip::Locked);
    // A parked car's tyres may be wound up, but they hold.
    assert!(seen(0.0, 2.0, 2000.0, 0.0) == Grip::Calm);
    // Wheels that spin on the spot slide.
    assert!(seen(50.0, 2.0, 2000.0, 0.0) == Grip::Sliding);
}

/// The rear right tyre's temperature is the only text of its size to the right of its picture, and the tread's bar is
/// beside that.
#[test]
fn a_tyre_shows_its_temperature_and_its_tread() {
    let sheet = Sheet::new();
    let mut snapshot = driving();
    for (temperature, digits, colour) in [(24.4, "24", BLUE), (30.0, "30", INK), (80.0, "80", INK), (131.0, "131", AMBER)] {
        snapshot.wheels[3].tread_temperature = temperature;
        let shown = quads(&snapshot);
        let mut read = String::new();
        for quad in &shown {
            let is_there = quad.x >= 190.0 && quad.x < 235.0 && quad.y > 960.0 && quad.y < 1010.0;
            for digit in b'0'..=b'9' {
                if let Some(cell) = size_of(&sheet, 13.0).cell(digit) {
                    if is_there && shows(&sheet, quad, cell) {
                        read.push(digit as char);
                        for i in 0..3 {
                            assert!(near(quad.colour[i] as f64, colour[i] as f64, 1e-6));
                        }
                    }
                }
            }
        }
        assert!(read == digits, "{read} for {digits}");
    }
    // The picture's foot is at the panel's lower edge less its margin: 1080 - 24 - 20.
    for (wear, height, colour) in [(0.0, 64.0, QUIET), (0.25, 48.0, QUIET), (0.875, 8.0, AMBER)] {
        snapshot.wheels[3].wear = wear;
        let shown = quads(&snapshot);
        let bar = shown.iter().find(|quad| is_at(quad, 185.0, 1036.0 - height, 3.0, height) && quad.colour[0] == colour[0]);
        assert!(bar.is_some());
    }
    snapshot.wheels[3].wear = 1.0;
    let shown = quads(&snapshot);
    assert!(count_at(&shown, 185.0, 972.0, 3.0, 64.0) == 1);
}

#[test]
fn each_tyre_has_its_own_numbers() {
    let sheet = Sheet::new();
    let mut snapshot = driving();
    for (i, (temperature, wear)) in [(41.0, 0.125), (52.0, 0.25), (63.0, 0.375), (68.0, 0.5)].into_iter().enumerate() {
        (snapshot.wheels[i].tread_temperature, snapshot.wheels[i].wear) = (temperature, wear);
    }
    let shown = quads(&snapshot);
    // Text to the outside of each picture, whose foot is at 952 in front and 1036 behind. The tread's bar is between them.
    for (digits, height, from, bar, foot) in [
        ("41", 56.0, 45.0, 94.0, 952.0),
        ("52", 48.0, 190.0, 185.0, 952.0),
        ("63", 40.0, 45.0, 94.0, 1036.0),
        ("68", 32.0, 190.0, 185.0, 1036.0),
    ] {
        let mut read = String::new();
        for quad in &shown {
            let (x, y) = (quad.x as f64, quad.y as f64);
            for digit in b'0'..=b'9' {
                if let Some(cell) = size_of(&sheet, 13.0).cell(digit) {
                    if x >= from && x < from + 45.0 && y > foot - 64.0 && y < foot && shows(&sheet, quad, cell) {
                        read.push(digit as char);
                    }
                }
            }
        }
        assert!(read == digits, "{read} for {digits}");
        assert!(count_at(&shown, bar, foot - height, 3.0, height) == 1);
    }
}

/// It stands above the map, also as wide as it gets, and only for who is on a server.
#[test]
fn the_ping_is_the_one_of_the_server() {
    let sheet = Sheet::new();
    let digits = |ping: Option<u32>| {
        let mut hud = Hud::new(&car(), WHITE);
        hud.set_ping(ping);
        let mut found: Vec<(f32, char)> = Vec::new();
        for quad in hud.quads(&driving(), Phase::Running, 60.0, FULL_HD) {
            let is_there = quad.x >= 1670.0 && quad.x + quad.w <= 1786.0 && quad.y < 48.0;
            for digit in b'0'..=b'9' {
                let has = |size: &Size| size.cell(digit).is_some_and(|cell| shows(&sheet, &quad, cell));
                if is_there && sheet.sizes.iter().any(has) {
                    found.push((quad.x, digit as char));
                }
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|(_, digit)| digit).collect::<String>()
    };
    assert!(digits(None).is_empty());
    for (ping, text) in [(0, "0"), (47, "47"), (238, "238"), (u32::MAX, "9999")] {
        assert!(digits(Some(ping)) == text, "{ping}");
    }
    // The widest frame rate has room beside it.
    let mut hud = Hud::new(&car(), WHITE);
    hud.set_ping(Some(9999));
    let shown = hud.quads(&driving(), Phase::Running, 9999.0, FULL_HD);
    assert!(!has_something_in(&shown, [1786.5, 24.0, 1792.0, 48.0]) && has_something_in(&shown, [1830.0, 24.0, 1896.0, 48.0]));
}

#[test]
fn only_letters_that_exist_are_written() {
    let hud = Hud::new(&car(), WHITE);
    let sheet = Sheet::new();
    let mut stalled = driving();
    stalled.is_stalled = true;
    for snapshot in [driving(), stalled, broken(f64::NAN)] {
        for phase in [Phase::Running, Phase::Paused, Phase::Faulted] {
            // A character without a drawing would show as a question mark, which no text here has.
            for quad in &hud.quads(&snapshot, phase, 60.0, FULL_HD) {
                for size in &sheet.sizes {
                    if let Some(cell) = size.cell(b'?') {
                        assert!(!shows(&sheet, quad, cell));
                    }
                }
            }
        }
    }
}

#[test]
fn the_driver_chooses_the_style() {
    let mut hud = Hud::new(&car(), WHITE);
    let mut stalled = driving();
    stalled.is_stalled = true;
    let count = |hud: &Hud, snapshot: &Snapshot| hud.quads(snapshot, Phase::Running, 144.0, FULL_HD).len();
    let (before, before_stalled) = (count(&hud, &driving()), count(&hud, &stalled));
    let mut style = Style { is_mph: true, has_frame_rate: true, throttle: String::from("right trigger or \u{fc}W") };
    hud.set_style(&style);
    // 120 km/h are 75 mph, which has one digit less and one letter less. A letter that the typeface lacks is a question mark.
    assert!(count(&hud, &driving()) == before - 2);
    assert!(count(&hud, &stalled) == before_stalled - 2 + 4);
    // `144 fps` has six letters on a panel of 7 quads.
    style.has_frame_rate = false;
    hud.set_style(&style);
    assert!(count(&hud, &driving()) == before - 2 - 6 - 7);
    // The longest name of a key stays on the panel, which is 480 wide in the middle.
    style.throttle = "WW ".repeat(30);
    hud.set_style(&style);
    for quad in hud.quads(&stalled, Phase::Running, 144.0, FULL_HD) {
        let is_advice = quad.y > 151.0 + 60.0 && quad.y < 151.0 + 104.0 && quad.x > 400.0 && quad.x < 1500.0;
        assert!(!is_advice || (quad.x >= 720.0 && quad.x + quad.w <= 1200.0));
    }
}

#[test]
fn a_stalled_engine_is_explained() {
    let hud = Hud::new(&car(), WHITE);
    let count = |snapshot: &Snapshot, phase: Phase| hud.quads(snapshot, phase, 60.0, FULL_HD).len();
    let mut stalled = driving();
    stalled.is_stalled = true;
    // "Engine stalled" and what to do have 13 and 37 letters, on a panel of 7 quads.
    assert!(count(&stalled, Phase::Running) == count(&driving(), Phase::Running) + 13 + 37 + 7);
    assert!(count(&stalled, Phase::Paused) == count(&driving(), Phase::Paused));
    // Beside a menu, the display is the same but for messages.
    assert!(count(&driving(), Phase::Paused) == count(&driving(), Phase::Running));
}

#[test]
fn a_number_that_is_not_finite_is_a_dash() {
    let sheet = Sheet::new();
    let shown = quads(&broken(f64::NAN));
    assert!(places(&shown, &sheet, 72.0, b'-').len() == 1);
    // Four loads and the acceleration.
    assert!(places(&shown, &sheet, 13.0, b'-').len() == 5);
}

/// Ten windows, from none at all to the largest that the backend can have.
const WINDOWS: [(u32, u32); 10] = [
    (0, 0),
    (1, 1),
    (1, 2000),
    (3000, 7),
    (64, 64),
    (320, 180),
    (600, 1000),
    (1920, 1080),
    (3840, 2160),
    (16384, 16384),
];

#[test]
fn quads_are_finite_and_in_the_window() {
    let (plain, mut full) = (Hud::new(&car(), WHITE), full());
    let mut exercises = STAGES.map(|stage| practising(stage, None));
    // Nor does anything else in it have to be a number.
    for (hud, value) in exercises.iter_mut().zip([f64::NAN, f64::INFINITY, 1e300, -1e300]) {
        let passage = Passage { ticks: u64::MAX, braked: Braked::After(value), lowest_speed: value, last_speed: value };
        let mut practice = hud.practice.clone().unwrap();
        practice.best = Some(passage);
        practice.gap = Some(value);
        practice.last.against = Some(passage);
        practice.own = Some(ControlInput { steering: value, throttle: value, brake: value, ..ControlInput::NONE });
        hud.set_practice(Some(practice));
    }
    full.set_tags((0..11).map(|i| tag(100.0 * i as f64, 60.0 * i as f64, 0.1 * i as f64)).collect());
    let values = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 1e-300];
    for size in WINDOWS {
        for i in 0..values.len() + 2 {
            let snapshot = match i {
                0 => standing(),
                1 => driving(),
                _ => broken(values[i - 2]),
            };
            for phase in [Phase::Running, Phase::Paused, Phase::Faulted] {
                for hud in [&plain, &full].into_iter().chain(&exercises) {
                    let shown = hud.quads(&snapshot, phase, snapshot.control.brake, size);
                    // The backend takes 65536 a frame.
                    assert!(shown.len() < 2000, "{}", shown.len());
                    for quad in &shown {
                        assert!(is_fine(quad, size));
                    }
                }
            }
        }
    }
}

fn is_fine(quad: &Quad, size: (u32, u32)) -> bool {
    let (width, height) = (size.0 as f32, size.1 as f32);
    let mut is_unit = true;
    for part in [quad.u0, quad.v0, quad.u1, quad.v1] {
        is_unit = is_unit && part >= 0.0 && part <= 1.0;
    }
    for part in quad.colour {
        is_unit = is_unit && part >= 0.0 && part <= 1.0;
    }
    // The sums are rounded to 24 bits.
    let room = 0.01;
    is_unit
        && quad.x >= 0.0
        && quad.y >= 0.0
        && quad.w > 0.0
        && quad.h > 0.0
        && quad.x + quad.w <= width + room
        && quad.y + quad.h <= height + room
}

#[test]
fn the_two_sides_never_meet() {
    let mut hud = full();
    hud.set_notice(None);
    hud.set_race(Race::NONE);
    for size in WINDOWS {
        // The middle column of the window stays free while driving.
        for quad in &hud.quads(&driving(), Phase::Running, 60.0, size) {
            let middle = 0.5 * size.0 as f32;
            assert!(size.0 < 64 || quad.x > middle || quad.x + quad.w < middle);
        }
    }
}

fn meet(a: &Quad, b: &Quad) -> bool {
    let room = 0.01;
    a.x + a.w > b.x + room && b.x + b.w > a.x + room && a.y + a.h > b.y + room && b.y + b.h > a.y + room
}

#[test]
fn a_notice_covers_nothing() {
    for share in SHARES {
        let (mut without, mut with) = (full(), full());
        without.set_notice(None);
        without.set_size(share);
        with.set_size(share);
        for size in [(1280, 720), (1920, 1080), (3440, 1440), (1024, 768), (600, 1000), (1000, 1000)] {
            let count = without.quads(&driving(), Phase::Running, 60.0, size).len();
            let shown = with.quads(&driving(), Phase::Running, 60.0, size);
            // Its panel, its mark, and three lines.
            assert!(shown.len() > count + 100);
            for i in count..shown.len() {
                for j in 0..count {
                    assert!(!meet(&shown[i], &shown[j]), "{share} {size:?} {:?} {:?}", shown[i], shown[j]);
                }
            }
        }
    }
}

fn flag(kind: BannerKind, text: &str) -> Option<Banner> {
    Some(Banner { kind, text: String::from(text) })
}

/// With the mirror and without, in the place of a notice.
#[test]
fn a_flag_covers_nothing() {
    for share in SHARES {
        for (size, has_mirror) in usual_windows().flat_map(|size| [(size, false), (size, true)]) {
            let hud = |banner: Option<Banner>| {
                let mut hud = in_a_race(Lights::None);
                // There is no ghost where there are other cars.
                hud.set_race(Race::NONE);
                // Nor a server's table, since only races alone have flags.
                hud.set_table(None);
                hud.set_mirror(has_mirror);
                hud.set_size(share);
                if banner.is_none() {
                    hud.set_notice(None);
                }
                hud.set_banner(banner);
                hud.quads(&driving(), Phase::Running, 60.0, size)
            };
            let (without, with) = (hud(None), hud(flag(BannerKind::Yellow, "Yellow: car in 300 m")));
            // Its panel, its band and 16 letters. In a tiny window the panel has no corners.
            assert!(with.len() > without.len() + 16);
            for (i, quad) in with[without.len()..].iter().enumerate() {
                assert!(is_fine(quad, size), "{size:?} {i}");
                assert!(!without.iter().any(|other| meet(quad, other)), "{share} {size:?} {has_mirror} {quad:?}");
            }
        }
    }
}

#[test]
fn each_flag_has_its_colour_and_none_shows_in_a_pause() {
    let mut hud = Hud::new(&car(), WHITE);
    let bands = |hud: &Hud, phase: Phase, colour: [f32; 4]| {
        let shown = hud.quads(&driving(), phase, 60.0, FULL_HD);
        shown.iter().filter(|quad| quad.colour == colour && quad.w > 300.0 && quad.y < 60.0).count()
    };
    let kinds = [(BannerKind::WrongWay, RED), (BannerKind::Yellow, AMBER), (BannerKind::Points, INK), (BannerKind::Blue, BLUE)];
    for (kind, colour) in kinds {
        hud.set_banner(flag(kind, "Flag"));
        for (_, other) in kinds {
            assert!(bands(&hud, Phase::Running, other) == (other == colour) as usize);
            assert!(bands(&hud, Phase::Paused, other) == 0);
        }
    }
    // Black has a light edge around it.
    hud.set_banner(flag(BannerKind::Black, "Flag"));
    assert!(bands(&hud, Phase::Running, DARK) == 1 && bands(&hud, Phase::Running, INK) == 1);
    hud.set_banner(None);
    assert!(kinds.iter().all(|(_, colour)| bands(&hud, Phase::Running, *colour) == 0));
}

/// Below the panel of a race there is room for it. Penalties have room within it.
#[test]
fn whoever_is_see_through_or_has_a_penalty_is_told() {
    for size in usual_windows() {
        let shown = |change: RaceView| {
            let mut hud = in_a_race(Lights::Go);
            hud.set_race_view(Some(change));
            hud.quads(&driving(), Phase::Running, 60.0, size)
        };
        let without = shown(running(Lights::Go));
        let changes = [
            (RaceView { is_see_through: true, ..running(Lights::Go) }, 20),
            (RaceView { penalty: u32::MAX, ..running(Lights::Go) }, 4),
        ];
        for (change, letters) in changes {
            let is_within = change.penalty > 0;
            let with = shown(change);
            let new: Vec<&Quad> = with.iter().filter(|quad| !without.iter().any(|other| is_same(quad, other))).collect();
            assert!(new.len() > letters);
            // Within it, only the panel itself lies below.
            let is_free = |quad: &Quad| without.iter().filter(|other| meet(quad, other)).count() <= is_within as usize;
            assert!(new.iter().all(|quad| is_fine(quad, size) && is_free(quad)), "{size:?} {new:?}");
        }
    }
}

/// With as many words as there ever are.
#[test]
fn the_corner_is_inside_and_says_what_it_takes() {
    let texts = ["Somebody with a name: two cars from beside the track, but nobody is near".to_string(),
        "Arrows or 1 to 0: car. B beside, V two cars, H helicopter, F fixed, O on board, N free. F1 to F8 graphics, G gaps, I display".to_string(),
        "W, A, S, D, Q, E and the mouse: fly. Shift: faster. Mouse wheel: zoom".to_string()];
    let mut hud = full();
    for size in [(1280, 720), (1920, 1080), (3440, 1440), (1024, 768), (1000, 1000), (600, 1000)] {
        let Corner { quads, top, bottom } = hud.corner(&texts, 60.0, 0.4 * size.1 as f64, size);
        assert!(quads.len() > 100 && bottom > 0.0 && bottom < 0.2 * size.1 as f64);
        for quad in quads {
            assert!(quad.x >= 0.0 && quad.y >= 0.0 && quad.x + quad.w <= size.0 as f32 && quad.y + quad.h <= size.1 as f32);
            let (from, to) = (quad.y as f64, (quad.y + quad.h) as f64);
            // Where there is no room at the top, the notice is below the sides.
            let is_notice = to <= top + 0.01 || (top == 0.0 && from >= 0.4 * size.1 as f64 && to < 0.7 * size.1 as f64);
            assert!(is_notice || from >= size.1 as f64 - bottom - 0.01, "{size:?} {quad:?}");
        }
    }
    hud.set_notice(None);
    let Corner { quads, top, bottom } = hud.corner(&[], 60.0, 0.0, FULL_HD);
    assert!(quads.is_empty() && top == 0.0 && bottom == 0.0);
}

/// Whoever watches has nothing of the driver's display but these.
#[test]
fn the_names_come_alone() {
    let mut hud = full();
    let tag = Tag { text: String::from("Ada"), x: 900.0, y: 500.0, solid: 1.0 };
    hud.set_tags(vec![tag]);
    let count = hud.names(FULL_HD).len();
    assert!((4..=16).contains(&count), "{count}");
    hud.set_tags(Vec::new());
    assert!(hud.names(FULL_HD).is_empty());
}

#[test]
fn times_are_written_as_drivers_read_them() {
    assert!(clock(0) == "0:00.000");
    assert!(clock(7) == "0:00.007");
    assert!(clock(59_999) == "0:59.999");
    assert!(clock(60_000) == "1:00.000");
    assert!(clock(107_482) == "1:47.482");
    assert!(clock(3_599_999) == "59:59.999");
    assert!(clock(3_600_000) == "1:00:00.000");
    assert!(clock(3_671_934) == "1:01:11.934");
    assert!(clock(u64::MAX) == "99:59:59.999");
    assert!(short(38_123) == "38.123" && short(5_023) == "5.023" && short(23) == "0.023" && short(60_007) == "1:00.007");
    assert!(gap_text(0.0) == "0.00" && gap_text(-4.0) == "0.00" && gap_text(4.9) == "0.00" && gap_text(5.1) == "+0.01");
    assert!(gap_text(-312.0) == "-0.31" && gap_text(12_345.6) == "+12.35" && gap_text(1e9) == "+99.99");
    assert!(difference(100_000, 100_345) == "-0.345");
    assert!(difference(101_205, 100_000) == "+1.205");
    assert!(difference(5, 5) == "+0.000");
    assert!(difference(159_999, 100_000) == "+59.999");
    assert!(difference(100_000, 162_345) == "-1:02.345");
    assert!(difference(0, u64::MAX) == "-99:59:59.999");
}

#[test]
fn the_clock_is_where_it_belongs() {
    // At 43 pixels, a digit has 3 on its left. The time begins at 24 + 20 and stands on 24 + 92. At 16 pixels, a digit is
    // 9 wide with 1 on its right. The last lap ends at 24 + 280, and stands on 24 + 125, and the best one on 24 + 150.
    let sheet = Sheet::new();
    let mut hud = Hud::new(&car(), WHITE);
    let without = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
    assert!(places(&without, &sheet, 43.0, b':').is_empty());
    hud.set_laps(Some(timed(481_234, Some(108_019), Some(107_486))), None);
    let shown = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
    assert!(places(&shown, &sheet, 43.0, b'8') == [(47.0, 73.0)]);
    assert!(places(&shown, &sheet, 16.0, b'9') == [(294.0, 133.0)]);
    assert!(places(&shown, &sheet, 16.0, b'6') == [(294.0, 158.0)]);
    // The rest of the screen stays as it was.
    assert!(shown.len() > without.len() && count_at(&shown, 1641.0, 938.0, 42.0, 72.0) == 1);

    // With no time yet there are dashes: six in each of the three.
    hud.set_laps(Some(LapTimes { lap: Lap::Out, last: None, best: None }), None);
    let shown = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
    assert!(places(&shown, &sheet, 43.0, b'-').len() == 6 && places(&shown, &sheet, 16.0, b'-').len() == 12);

    // From an hour on, it is written smaller and stays in its panel, which ends at 324.
    hud.set_laps(Some(timed(u64::MAX, None, None)), None);
    for quad in &hud.quads(&driving(), Phase::Running, 60.0, FULL_HD) {
        assert!(quad.y > 194.0 || quad.x > 960.0 || quad.x + quad.w <= 324.0);
    }
}

#[test]
fn a_lap_that_does_not_count_is_marked() {
    let sheet = Sheet::new();
    let mut hud = Hud::new(&car(), WHITE);
    let mut times = timed(481_234, None, None);
    let look = |times: LapTimes, hud: &mut Hud| {
        hud.set_laps(Some(times), None);
        hud.quads(&driving(), Phase::Running, 60.0, FULL_HD)
    };
    let valid = look(times, &mut hud);
    times.lap = Lap::Timed { ticks: 481_234, sector: 1, is_valid: false };
    let invalid = look(times, &mut hud);
    // A panel of 7 quads and the 7 letters of "INVALID".
    assert!(invalid.len() == valid.len() + 14);
    // "HIT A WALL" has 8 letters.
    hud.set_spoiled_by_wall(true);
    assert!(look(times, &mut hud).len() == valid.len() + 15);
    hud.set_spoiled_by_wall(false);
    // The clock goes on, in grey.
    let cell = size_of(&sheet, 43.0).cell(b'8').unwrap();
    let colour = |quads: &[Quad]| {
        for quad in quads {
            if shows(&sheet, quad, cell) {
                return quad.colour;
            }
        }
        panic!("no such digit");
    };
    assert!(colour(&valid) == super::gauges::INK && colour(&invalid) == super::gauges::QUIET);
}

#[test]
fn the_end_of_a_lap_is_noticed() {
    let done = |ticks: u64, best: Option<u64>| Some(Finished { lap: LapTime { ticks, is_valid: true }, best });
    // The first lap of all, and a quicker one.
    assert!(finished(&timed(99_990, None, None), &timed(4, Some(100_000), Some(100_000)), None) == done(100_000, None));
    let quicker = finished(&timed(98_990, Some(100_000), Some(100_000)), &timed(4, Some(99_000), Some(99_000)), None);
    assert!(quicker == done(99_000, Some(100_000)) && quicker.unwrap().is_best());
    assert!(!done(100_000, Some(100_000)).unwrap().is_best() && done(100_000, None).unwrap().is_best());
    assert!(!Finished { lap: LapTime { ticks: 5, is_valid: false }, best: None }.is_best());
    // Nothing new.
    let times = timed(500, Some(100_000), Some(100_000));
    assert!(finished(&times, &timed(507, Some(100_000), Some(100_000)), None).is_none() && finished(&times, &times, None).is_none());
    // A lap that takes just as long as the one before it.
    let again = finished(&timed(99_990, Some(100_000), Some(100_000)), &timed(4, Some(100_000), Some(100_000)), None);
    assert!(again == done(100_000, Some(100_000)));
    // After a reset there is no lap that ended.
    let out = LapTimes { lap: Lap::Out, ..times };
    assert!(finished(&times, &out, None).is_none() && finished(&out, &timed(0, Some(100_000), Some(100_000)), None).is_none());
    // With a count, the clock can begin anew without a lap that ended, as after a cut across the infield.
    let (old, new) = (timed(99_990, Some(100_000), Some(100_000)), timed(4, Some(100_000), Some(100_000)));
    assert!(finished(&old, &new, Some((1, 1))).is_none() && finished(&old, &new, Some((1, 2))) == done(100_000, Some(100_000)));
}

#[test]
fn a_finished_lap_is_shown_for_six_seconds() {
    let mut hud = Hud::new(&car(), WHITE);
    // The strip is 300 by 64 at (24, 227), and the widest part of its panel is 44 high.
    let is_shown = |hud: &Hud| {
        count_at(&hud.quads(&driving(), Phase::Running, 60.0, FULL_HD), 24.0, 237.0, 300.0, 44.0) == 1
    };
    let (best, new) = (Some(100_000), Some(101_000));
    // One that was there before the display is no news.
    hud.set_laps(Some(timed(100, best, best)), None);
    assert!(!is_shown(&hud));
    hud.set_laps(Some(timed(100_990, best, best)), None);
    assert!(!is_shown(&hud));
    hud.set_laps(Some(timed(6, new, best)), None);
    assert!(is_shown(&hud));
    // Each frame gives the times again, and in a pause they stand still.
    hud.set_laps(Some(timed(5999, new, best)), None);
    hud.set_laps(Some(timed(5999, new, best)), None);
    assert!(is_shown(&hud));
    hud.set_laps(Some(timed(6000, new, best)), None);
    assert!(!is_shown(&hud));
    // A reset ends it, also for the lap after the next out lap.
    hud.set_laps(Some(timed(7, best, best)), None);
    assert!(is_shown(&hud));
    hud.set_laps(Some(LapTimes { lap: Lap::Out, ..timed(0, best, best) }), None);
    hud.set_laps(Some(timed(1, best, best)), None);
    assert!(!is_shown(&hud));
}

#[test]
fn the_map_shows_the_track_and_the_car() {
    // 1 km is 190 pixels. The panel is 226 wide, from 1670 and 56 on, and the picture begins 18 further in.
    let mut hud = Hud::new(&car(), WHITE);
    let count = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD).len();
    hud.set_map(square());
    let dot = |x: f64, y: f64, px: f64, py: f64| {
        let mut snapshot = driving();
        snapshot.body.position = vec3(x, y, 0.0);
        count_at(&hud.quads(&snapshot, Phase::Running, 60.0, FULL_HD), px - 6.0, py - 6.0, 12.0, 12.0) == 1
    };
    assert!(dot(0.0, 0.0, 1688.0, 264.0));
    assert!(dot(1000.0, 1000.0, 1878.0, 74.0));
    assert!(dot(500.0, 0.0, 1783.0, 264.0));
    // Far away it stays at the edge, 9 pixels off the picture.
    assert!(dot(1e9, 500.0, 1887.0, 169.0));
    // 760 pixels in dashes of at most 4.5 are 169, with 2 for the start, 7 for the panel and 2 for the car.
    assert!(hud.quads(&driving(), Phase::Running, 60.0, FULL_HD).len() == count + 169 + 2 + 7 + 2);
    let mut lost = driving();
    lost.body.position = vec3(f64::NAN, 0.0, 0.0);
    assert!(hud.quads(&lost, Phase::Running, 60.0, FULL_HD).len() == count + 169 + 2 + 7);
    hud.set_map(Vec::new());
    assert!(hud.quads(&driving(), Phase::Running, 60.0, FULL_HD).len() == count);
}

#[test]
fn the_line_of_the_map_goes_round() {
    let map = Map::of(&square()).unwrap();
    assert!(near(map.width, 190.0, 1e-9) && near(map.height, 190.0, 1e-9));
    // It begins at the bottom left, to the right. The start is marked across it.
    assert!(map.line[0].way == 0 && near(map.line[0].x, 2.25, 0.01) && near(map.line[0].y, 190.0, 1e-9));
    assert!(map.start[0].way == 16 && near(map.start[0].x, 0.0, 1e-9) && near(map.start[0].y, 187.0, 1e-9));
    assert!(map.start[1].way == 16 && near(map.start[1].x, 0.0, 1e-9) && near(map.start[1].y, 193.0, 1e-9));
    // Then up, back, and down. Only at the corners do dashes slant.
    assert!(map.line[60].way == 16 && near(map.line[60].x, 190.0, 1e-9));
    assert!(map.line[100].way == 0 && near(map.line[100].y, 0.0, 1e-9));
    assert!(map.line[150].way == 16 && near(map.line[150].x, 0.0, 1e-9));
    for i in 0..map.line.len() {
        let (one, next) = (map.line[i], map.line[(i + 1) % map.line.len()]);
        let (x, y) = (next.x - one.x, next.y - one.y);
        assert!((x * x + y * y).sqrt() < 4.51);
    }
    // To the top right, which is half of a quarter turn to the left: 8 of 32 ways.
    let rising = Map::of(&[ZERO, vec3(10.0, 10.0, 0.0)]).unwrap();
    assert!(rising.line[0].way == 8 && rising.line[0].x < 5.0 && rising.line[0].y > 185.0);
}

#[test]
fn a_map_needs_an_extent() {
    for outline in [vec![], vec![ZERO], vec![ZERO, ZERO, ZERO], vec![vec3(f64::NAN, 0.0, 0.0), vec3(1e300, 0.0, 0.0)]] {
        assert!(Map::of(&outline).is_none());
    }
    // Bad points are left out.
    let mut outline = square();
    outline.push(vec3(f64::INFINITY, 0.0, 0.0));
    outline.push(vec3(0.0, f64::NAN, 0.0));
    assert!(Map::of(&outline).unwrap().line == Map::of(&square()).unwrap().line);
    // However wild the line is, the dashes have an end.
    let mut wild = Vec::new();
    for i in 0..5000 {
        wild.push(vec3((i * 7919 % 1000) as f64, (i * 104_729 % 1000) as f64, 0.0));
    }
    let map = Map::of(&wild).unwrap();
    assert!(map.line.len() <= 300 && map.line.len() > 290);
}

#[test]
fn a_notice_is_shown_on_top() {
    let sheet = Sheet::new();
    let mut hud = Hud::new(&car(), WHITE);
    let count = |hud: &Hud, phase: Phase| hud.quads(&driving(), phase, 60.0, FULL_HD).len();
    let (running, paused) = (count(&hud, Phase::Running), count(&hud, Phase::Paused));
    // Seven quads of a panel, a mark and nine letters.
    hud.set_notice(Some(String::from("Recovered")));
    assert!(count(&hud, Phase::Running) == running + 17 && count(&hud, Phase::Paused) == paused);
    // Its panel ends where it says.
    let (alone, bottom, _) = hud.notice(FULL_HD, None);
    assert!(alone.len() == 17 && bottom > 24.0 && bottom < 100.0);
    hud.set_notice(Some(String::from("\u{8d64}")));
    assert!(places(&hud.quads(&driving(), Phase::Running, 60.0, FULL_HD), &sheet, 14.0, b'?').len() == 1);
    hud.set_notice(None);
    assert!(count(&hud, Phase::Running) == running && hud.notice(FULL_HD, None).0.is_empty() && hud.notice(FULL_HD, None).1 == 0.0);
}

#[test]
fn the_ground_beside_the_asphalt_is_named() {
    let count = |snapshot: &Snapshot| quads(snapshot).len();
    let mut snapshot = driving();
    let asphalt = count(&snapshot);
    for (surface, more) in [(SurfaceKind::Kerb, 4 + 3), (SurfaceKind::Grass, 5), (SurfaceKind::Gravel, 6)] {
        snapshot.wheels[2].surface = surface;
        assert!(count(&snapshot) == asphalt + more);
        // In the air it says nothing.
        let mut flying = snapshot;
        flying.wheels[2].load = 0.0;
        let mut above = flying;
        above.wheels[2].surface = SurfaceKind::Asphalt;
        assert!(count(&flying) == count(&above));
    }
}

/// The colour of the panel, or of the letter, that `is_it` finds.
fn colour_of(quads: &[Quad], is_it: impl Fn(&Quad) -> bool) -> [f32; 4] {
    quads.iter().find(|quad| is_it(quad)).unwrap().colour
}

#[test]
fn the_gap_is_in_the_middle_and_says_with_its_colour_who_leads() {
    let sheet = Sheet::new();
    let mut hud = Hud::new(&car(), WHITE);
    hud.set_laps(Some(timed(481_234, None, None)), None);
    let look = |hud: &Hud| hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
    let without = look(&hud).len();
    let sign = |hud: &Hud, code: u8| {
        let cell = size_of(&sheet, 21.0).cell(code).unwrap();
        colour_of(&look(hud), |quad| shows(&sheet, quad, cell))
    };
    hud.set_race(Race { gap: Some(-312.0), ..Race::NONE });
    // A panel, and five characters.
    assert!(look(&hud).len() == without + 7 + 5 && sign(&hud, b'-') == GREEN);
    // The panel is 132 by 46, in the middle of the 1920 pixels.
    assert!(count_at(&look(&hud), 894.0, 34.0, 132.0, 26.0) == 1);
    hud.set_race(Race { gap: Some(312.0), ..Race::NONE });
    assert!(sign(&hud, b'+') == AMBER);
    hud.set_race(Race { gap: Some(0.0), ..Race::NONE });
    assert!(sign(&hud, b'0') == INK);
    // On a lap that doesn't count.
    hud.set_race(Race { gap: Some(-312.0), ..Race::NONE });
    hud.set_laps(Some(LapTimes { lap: Lap::Timed { ticks: 500, sector: 0, is_valid: false }, last: None, best: None }), None);
    assert!(sign(&hud, b'-') == QUIET);
    // Without laps there is none.
    hud.set_laps(None, None);
    assert!(look(&hud).len() == look(&Hud::new(&car(), WHITE)).len());
}

#[test]
fn the_end_of_a_sector_is_green_if_nobody_was_quicker() {
    let mut hud = Hud::new(&car(), WHITE);
    hud.set_laps(Some(timed(481_234, None, None)), None);
    let panel = |hud: &Hud| {
        let shown = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
        // 74 high from 76 on, and the widest part of it is 54 high.
        colour_of(&shown, |quad| is_at(quad, 894.0, 86.0, 132.0, 54.0))
    };
    hud.set_race(racing(100.0, true));
    assert!(panel(&hud) == GREEN);
    hud.set_race(racing(100.0, false));
    assert!(panel(&hud) == super::gauges::PANEL);
    // It keeps its place without a gap.
    hud.set_race(Race { gap: None, ..racing(100.0, false) });
    assert!(panel(&hud) == super::gauges::PANEL);
}

/// Neither the panels at the sides, nor what tells of a stalled engine.
#[test]
fn the_gap_and_the_sector_cover_nothing() {
    for share in SHARES {
        let (mut with, mut without) = (full(), full());
        let mut stalled = driving();
        stalled.is_stalled = true;
        with.set_notice(None);
        with.set_size(share);
        without.set_size(share);
        without.set_notice(None);
        without.set_race(Race { rival: Some(Rival::Earlier), ..Race::NONE });
        for size in WINDOWS {
            if size.0 < 64 || size.1 < 64 {
                continue;
            }
            let scale = with.scale(size.0 as f64, size.1 as f64);
            let (left, right) = (0.5 * (size.0 as f64 - scale * race::WIDTH), 0.5 * (size.0 as f64 + scale * race::WIDTH));
            let area = Quad::plain(left as f32, 0.0, (right - left) as f32, (scale * race::BOTTOM) as f32, INK);
            for quad in &without.quads(&stalled, Phase::Running, 60.0, size) {
                assert!(!meet(quad, &area), "{share} {size:?} {quad:?} {area:?}");
            }
            // And all of it is in there.
            let shown = with.quads(&stalled, Phase::Running, 60.0, size);
            assert!(shown.iter().filter(|quad| meet(quad, &area)).count() > 30, "{share} {size:?}");
            for quad in shown.iter().filter(|quad| meet(quad, &area)) {
                // Panels are on whole pixels.
                assert!(quad.x as f64 >= left - 1.0 && (quad.x + quad.w) as f64 <= right + 1.0, "{share} {size:?} {quad:?} {left} {right}");
            }
        }
    }
}

#[test]
fn the_ghost_has_a_name() {
    let count = |rival: Option<Rival>| {
        let mut hud = Hud::new(&car(), WHITE);
        hud.set_laps(Some(timed(481_234, None, None)), None);
        hud.set_race(Race { rival, ..Race::NONE });
        hud.quads(&driving(), Phase::Running, 60.0, FULL_HD).len()
    };
    let none = count(None);
    // NONE, BEST LAP, PICKED LAP and EARLIER VERSION.
    assert!(count(Some(Rival::Best)) == none + 3 && count(Some(Rival::Picked)) == none + 5);
    assert!(count(Some(Rival::Earlier)) == none + 10);
}

/// The panel is below the clock and ends above the tyres, also with more rows than it has room for.
#[test]
fn the_table_covers_nothing() {
    for share in SHARES {
        let (mut with, mut without) = (full(), full());
        with.set_notice(None);
        with.set_size(share);
        without.set_size(share);
        without.set_notice(None);
        without.set_table(None);
        with.set_table(Some(crowd(40)));
        for size in WINDOWS {
            if size.0 < 64 || size.1 < 64 {
                continue;
            }
            let others = without.quads(&driving(), Phase::Running, 60.0, size);
            let shown = with.quads(&driving(), Phase::Running, 60.0, size);
            assert!(shown.len() > others.len() + 12);
            let is_known = |quad: &Quad| others.iter().any(|other| is_at(other, quad.x as f64, quad.y as f64, quad.w as f64, quad.h as f64));
            for quad in shown.iter().filter(|quad| !is_known(quad)) {
                assert!(is_fine(quad, size));
                assert!(!others.iter().any(|other| meet(other, quad)));
            }
        }
    }
}

#[test]
fn a_name_is_shown_where_all_of_it_fits() {
    let count = |tags: Vec<Tag>| {
        let mut hud = Hud::new(&car(), WHITE);
        hud.set_tags(tags);
        hud.quads(&driving(), Phase::Running, 60.0, FULL_HD).len()
    };
    let none = count(Vec::new());
    assert!(count(vec![tag(900.0, 500.0, 1.0)]) >= none + 16);
    assert!(count(vec![tag(900.0, 500.0, 0.3), tag(1400.0, 500.0, 5.0)]) >= none + 32);
    // Two on top of each other could only be read worse.
    assert!(count(vec![tag(900.0, 500.0, 1.0), tag(910.0, 510.0, 1.0)]) == count(vec![tag(910.0, 510.0, 1.0)]));
    for (x, y) in [(3.0, 500.0), (1917.0, 500.0), (900.0, 4.0), (900.0, 1090.0), (-1e300, 5.0), (f64::NAN, 500.0), (900.0, f64::INFINITY)] {
        assert!(count(vec![tag(x, y, 1.0)]) == none, "{x} {y}");
    }
    for solid in [0.0, -1.0, f64::NAN] {
        assert!(count(vec![tag(900.0, 500.0, solid)]) == none);
    }
    assert!(count(vec![Tag { text: String::from("\u{4e2d}"), ..tag(900.0, 500.0, 1.0) }]) >= none);
}

fn running(lights: Lights) -> RaceView {
    let dot = |x: f64, y: f64| Dot { place: vec3(x, y, 0.0), colour: [0.1, 0.2, 0.5] };
    RaceView {
        lights,
        place: 12,
        cars: 12,
        lap: 19,
        laps: 20,
        has_finished: false,
        ahead: Some(123.44),
        behind: Some(0.26),
        is_beside_left: true,
        is_beside_right: true,
        is_see_through: false,
        penalty: 0,
        points: Some((123, 310)),
        dots: vec![dot(1000.0, 0.0), dot(500.0, 0.0), dot(f64::NAN, 0.0), dot(1e9, -1e9)],
    }
}

/// With the widest numbers.
fn in_a_race(lights: Lights) -> Hud {
    let mut hud = full();
    hud.set_race_view(Some(running(lights)));
    hud
}

const ALL_LIGHTS: [Lights; 5] = [Lights::None, Lights::Red(0), Lights::Red(3), Lights::Red(9), Lights::Go];

fn is_same(a: &Quad, b: &Quad) -> bool {
    (a.x, a.y, a.w, a.h, a.u0, a.v0, a.colour) == (b.x, b.y, b.w, b.h, b.u0, b.v0, b.colour)
}

/// The panels, the lights, the arrows, the gauges and the notice, in every window and state.
#[test]
fn nothing_overlaps_in_a_race() {
    for share in SHARES {
        for size in WINDOWS {
            if size.0 < 64 || size.1 < 64 {
                continue;
            }
            for lights in ALL_LIGHTS {
                for has_finished in [false, true] {
                    let mut hud = in_a_race(lights);
                    hud.set_notice(None);
                    let mut bare = in_a_race(Lights::None);
                    bare.set_notice(None);
                    hud.set_size(share);
                    bare.set_size(share);
                    let mut view = running(lights);
                    view.has_finished = has_finished;
                    hud.set_race_view(Some(view.clone()));
                    (view.lights, view.is_beside_left, view.is_beside_right) = (Lights::None, false, false);
                    bare.set_race_view(Some(view));
                    let shown = hud.quads(&driving(), Phase::Running, 60.0, size);
                    let without = bare.quads(&driving(), Phase::Running, 60.0, size);
                    assert!(shown.len() > without.len());
                    for quad in &shown {
                        assert!(is_fine(quad, size));
                    }
                    // What came with the lights and the arrows meets nothing that was there before.
                    for quad in shown.iter().filter(|quad| !without.iter().any(|other| is_same(quad, other))) {
                        for other in &without {
                            assert!(!meet(quad, other), "{size:?} {lights:?} {quad:?} {other:?}");
                        }
                    }
                }
            }
        }
    }
}

/// The panel is where the lap times are otherwise, and is no larger.
#[test]
fn a_race_replaces_the_lap_times() {
    let shown = in_a_race(Lights::None).quads(&driving(), Phase::Paused, 60.0, FULL_HD);
    let panel = Quad::plain(24.0, 24.0, 300.0, 220.0, INK);
    let inside: Vec<&Quad> = shown.iter().filter(|quad| meet(quad, &panel)).collect();
    assert!(inside.len() > 40);
    for quad in inside {
        assert!(quad.x >= 24.0 && quad.x + quad.w <= 324.0 && quad.y >= 24.0 && quad.y + quad.h <= 244.0);
    }
    // And nothing is in the middle at the top, where the ghost's gap was.
    let middle = Quad::plain(894.0, 0.0, 132.0, race::BOTTOM as f32, INK);
    assert!(!shown.iter().any(|quad| meet(quad, &middle)));
}

#[test]
fn points_are_amber_from_half_on_and_take_no_room_if_none_are_counted() {
    let below = |points: Option<(u32, u32)>, colour: [f32; 4]| {
        let mut hud = Hud::new(&car(), WHITE);
        hud.set_race_view(Some(RaceView { points, ..running(Lights::None) }));
        let shown = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
        shown.iter().filter(|quad| quad.x < 324.0 && quad.y > 206.0 && quad.y < 244.0 && quad.colour == colour).count()
    };
    assert!(below(Some((9, 19)), AMBER) == 0 && below(Some((9, 19)), INK) >= 4);
    assert!(below(Some((10, 19)), AMBER) >= 5 && below(Some((10, 19)), INK) == 0);
    assert!(below(None, AMBER) == 0 && below(None, INK) == 0);
}

#[test]
fn the_lights_come_on_one_by_one() {
    let discs = |lights: Lights, colour: [f32; 4]| {
        let mut hud = Hud::new(&car(), WHITE);
        hud.set_race_view(Some(running(lights)));
        let shown = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
        shown.iter().filter(|quad| quad.y < 90.0 && quad.colour == colour && quad.x > 700.0 && quad.x < 1220.0).count()
    };
    for count in 0..=LAMPS {
        assert!(discs(Lights::Red(count), super::gauges::RED) == count as usize);
    }
    assert!(discs(Lights::Go, super::gauges::RED) == 0 && discs(Lights::Go, GREEN) == 2 && discs(Lights::None, GREEN) == 0);
}

#[test]
fn each_arrow_is_on_its_side() {
    let amber = |is_left: bool, is_right: bool| {
        let mut hud = Hud::new(&car(), WHITE);
        let view = RaceView { is_beside_left: is_left, is_beside_right: is_right, ..running(Lights::None) };
        hud.set_race_view(Some(view));
        let shown = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
        let at = |from: f32, to: f32| {
            shown.iter().filter(|q| q.colour == AMBER && q.x > from && q.x < to && q.y > 500.0 && q.y < 580.0).count()
        };
        (at(400.0, 960.0), at(960.0, 1500.0))
    };
    assert!(amber(false, false) == (0, 0) && amber(true, false) == (2, 0));
    assert!(amber(false, true) == (0, 2) && amber(true, true) == (2, 2));
}

#[test]
fn others_are_on_the_map_below_the_players_dot() {
    let mut hud = in_a_race(Lights::None);
    let blue = [0.1, 0.2, 0.5, 1.0];
    let shown = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
    let dots = |shown: &[Quad]| shown.iter().filter(|quad| quad.colour == blue).count();
    // The one that is nowhere has none, and the one far away is at the edge.
    assert!(dots(&shown) == 3);
    hud.set_race_view(None);
    assert!(dots(&hud.quads(&driving(), Phase::Running, 60.0, FULL_HD)) == 0);
}

/// What a change of the race alters is where it belongs.
#[test]
fn each_number_of_the_race_is_in_its_place() {
    let shown = |view: RaceView| {
        let mut hud = Hud::new(&car(), WHITE);
        hud.set_race_view(Some(view));
        hud.quads(&driving(), Phase::Running, 60.0, FULL_HD)
    };
    let mut view = running(Lights::None);
    (view.place, view.cars, view.lap, view.laps) = (3, 8, 1, 5);
    (view.ahead, view.behind) = (Some(1.1), Some(1.1));
    let before = shown(view.clone());
    // From where to where the new shapes are, across and down.
    let area = |change: fn(&mut RaceView)| {
        let mut other = view.clone();
        change(&mut other);
        let mut area = (f32::MAX, 0.0f32, f32::MAX, 0.0f32);
        for quad in shown(other).iter().filter(|quad| !before.iter().any(|old| is_same(quad, old))) {
            area.0 = area.0.min(quad.x);
            area.1 = area.1.max(quad.x + quad.w);
            area.2 = area.2.min(quad.y);
            area.3 = area.3.max(quad.y + quad.h);
        }
        assert!(area.0 < area.1, "nothing changed");
        area
    };
    let (place, cars) = (area(|view| view.place = 4), area(|view| view.cars = 9));
    assert!(place.0 < 60.0 && place.1 < cars.0 && cars.1 < 160.0, "{place:?} {cars:?}");
    let (lap, laps) = (area(|view| view.lap = 2), area(|view| view.laps = 6));
    assert!(lap.0 > 200.0 && lap.1 <= laps.0 && laps.1 < 324.0, "{lap:?} {laps:?}");
    let (ahead, behind) = (area(|view| view.ahead = Some(1.2)), area(|view| view.behind = Some(1.2)));
    assert!(ahead.2 > 125.0 && ahead.3 <= behind.2 && behind.3 < 180.0, "{ahead:?} {behind:?}");
    // The word is where the lap was.
    let finished = area(|view| view.has_finished = true);
    assert!(finished.0 > 160.0 && finished.1 < 324.0 && finished.3 < 130.0, "{finished:?}");
}

/// The tip is at the outer end. The drawings of a dash are in the image in the order of its ways, and the one that rises
/// to the right comes before the one that falls.
#[test]
fn each_arrow_points_away_from_the_car() {
    let dashes = |is_left: bool| {
        let mut hud = Hud::new(&car(), WHITE);
        let view = RaceView { is_beside_left: is_left, is_beside_right: !is_left, ..running(Lights::None) };
        hud.set_race_view(Some(view));
        let shown = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
        let arrow = shown.iter().filter(|q| q.colour == AMBER && q.y > 500.0 && q.y < 580.0);
        let mut arrow: Vec<Quad> = arrow.cloned().collect();
        assert!(arrow.len() == 2);
        arrow.sort_by(|a, b| a.y.total_cmp(&b.y));
        ((arrow[0].v0, arrow[0].u0), (arrow[1].v0, arrow[1].u0))
    };
    let (left, right) = (dashes(true), dashes(false));
    assert!(left.0 < left.1 && right.0 == left.1 && right.1 == left.0);
}

fn nearby(ahead: f64, left: f64) -> Nearby {
    Nearby { ahead, left, turn: 0.0, solid: 1.0 }
}

fn quiet(cars: Vec<Nearby>) -> Radar {
    Radar { cars, left: 0.0, right: 0.0, behind: 0.0 }
}

/// All warnings, and cars wherever they can be, turned in every way.
fn surrounded() -> Radar {
    let mut cars = Vec::new();
    for i in 0..30 {
        for j in 0..30 {
            let (ahead, left) = (i as f64 - 14.5, j as f64 - 14.5);
            cars.push(Nearby { turn: 0.7 * (i + 3 * j) as f64, ..nearby(ahead, left) });
        }
    }
    Radar { cars, left: 1.0, right: 1.0, behind: 1.0 }
}

/// What the radar adds to an otherwise bare display.
fn on_the_radar(radar: Radar, size: (u32, u32)) -> Vec<Quad> {
    beside_the_mirror(radar, false, size)
}

/// The same with or without a mirror, whose frame comes first.
fn beside_the_mirror(radar: Radar, has_mirror: bool, size: (u32, u32)) -> Vec<Quad> {
    beside_the_mirror_at(1.0, radar, has_mirror, size)
}

fn beside_the_mirror_at(share: f64, radar: Radar, has_mirror: bool, size: (u32, u32)) -> Vec<Quad> {
    let mut hud = Hud::new(&car(), WHITE);
    hud.set_size(share);
    let count = hud.quads(&driving(), Phase::Running, 60.0, size).len();
    hud.set_mirror(has_mirror);
    hud.set_radar(Some(radar));
    let mut shown = hud.quads(&driving(), Phase::Running, 60.0, size);
    // It is below all else but the names.
    shown.truncate(shown.len() - count);
    shown
}

/// The middle of a quad, from the middle of the window and the top.
fn middle_of(quad: &Quad, size: (u32, u32)) -> (f64, f64) {
    ((quad.x + 0.5 * quad.w) as f64 - 0.5 * size.0 as f64, (quad.y + 0.5 * quad.h) as f64)
}

#[test]
fn a_radar_needs_a_reason() {
    assert!(on_the_radar(quiet(Vec::new()), FULL_HD).is_empty());
    // Too far away, invisible or nowhere.
    let ghost = Nearby { solid: 0.0, ..nearby(5.0, 0.0) };
    let lost = Nearby { turn: f64::NAN, ..nearby(5.0, 0.0) };
    let cars = vec![nearby(12.0, 0.0), nearby(-9.0, 9.0), nearby(f64::NAN, 0.0), nearby(0.0, f64::INFINITY), ghost, lost];
    assert!(on_the_radar(quiet(cars), FULL_HD).is_empty());
    for strength in [f64::NAN, f64::NEG_INFINITY, -1.0, 0.0] {
        assert!(on_the_radar(Radar { left: strength, right: strength, behind: strength, ..quiet(Vec::new()) }, FULL_HD).is_empty());
    }
    // The disc, one car and the player's.
    assert!(on_the_radar(quiet(vec![nearby(6.0, 0.0)]), FULL_HD).len() == 4 + 1 + 1);
    // A warning comes with the disc and the player's car, also if it is stronger than can be.
    for strength in [1e-3, 1.0, 1e300, f64::INFINITY] {
        assert!(on_the_radar(Radar { behind: strength, ..quiet(Vec::new()) }, FULL_HD).len() == 4 + 1 + 1);
    }
}

#[test]
fn cars_are_on_the_radar_where_they_are_on_the_road() {
    for (size, pixels) in [(FULL_HD, 150.0 / 13.0), ((3840, 2160), 300.0 / 13.0)] {
        let own = 250.0 * size.1 as f64 / 1080.0;
        for (ahead, left) in [(6.0, 0.0), (-6.0, 0.0), (0.0, 2.5), (0.0, -2.5), (4.0, 3.0), (-3.0, -5.0)] {
            let shown = on_the_radar(quiet(vec![nearby(ahead, left)]), size);
            let (x, y) = middle_of(&shown[4], size);
            // Ahead is up, and a car to the left is on the left.
            assert!(near(x, -left * pixels, 0.1) && near(y, own - ahead * pixels, 0.1), "{x} {y}");
            let (x, y) = middle_of(&shown[5], size);
            assert!(near(x, 0.0, 0.1) && near(y, own, 0.1), "{x} {y}");
        }
    }
}

#[test]
fn each_warning_is_on_its_side() {
    let place = |left: f64, right: f64, behind: f64| {
        let shown = on_the_radar(Radar { left, right, behind, ..quiet(Vec::new()) }, FULL_HD);
        assert!(shown.len() == 4 + 1 + 1);
        (middle_of(&shown[4], FULL_HD), shown[4].colour)
    };
    let ((left, height), red) = place(1.0, 0.0, 0.0);
    assert!(left < -90.0 && near(height, 250.0, 0.6) && red[0] > 0.9 && red[1] < 0.1);
    let ((right, height), colour) = place(0.0, 1.0, 0.0);
    assert!(near(right, -left, 0.01) && near(height, 250.0, 0.6) && colour == red);
    let ((middle, height), amber) = place(0.0, 0.0, 1.0);
    assert!(near(middle, 0.0, 0.01) && height > 340.0 && height < 400.0 && amber[1] > 0.3);
    // A weaker one is fainter, by as much.
    let ((_, _), faint) = place(0.25, 0.0, 0.0);
    assert!(near(faint[3] as f64, 0.25 * red[3] as f64, 1e-6) && faint[..3] == red[..3]);
}

#[test]
fn cars_fade_before_they_would_leave_the_disc() {
    let solid = |distance: f64| {
        let shown = on_the_radar(quiet(vec![nearby(0.6 * distance, 0.8 * distance)]), FULL_HD);
        // The car, the player's, and the disc, which all come and go together.
        shown.get(4).map_or((0.0, 0.0, 0.0), |car| (car.colour[3], shown[5].colour[3], shown[0].colour[3]))
    };
    assert!(solid(8.0).0 == 1.0 && solid(11.0) == (0.0, 0.0, 0.0));
    let mut before = solid(8.0);
    for i in 0..300 {
        let now = solid(8.0 + 0.01 * i as f64);
        assert!(now.0 <= before.0 && before.0 - now.0 < 0.006 && now.0 == now.1 && now.2 <= before.2);
        before = now;
    }
    // Two cars far away are no more reason for a disc than one.
    let two = on_the_radar(quiet(vec![nearby(9.8, 0.0), nearby(-9.8, 0.0)]), FULL_HD);
    let one = on_the_radar(quiet(vec![nearby(9.8, 0.0)]), FULL_HD);
    assert!(two[0].colour == one[0].colour);
}

/// All cars of a race are as long as the player's, and a long one is gone sooner, since its corners reach further.
#[test]
fn the_radar_draws_cars_as_long_as_they_are() {
    let shown = |length: f64, distance: f64| {
        let mut hud = Hud::new(&CarInfo { length, ..car() }, WHITE);
        let count = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD).len();
        hud.set_radar(Some(quiet(vec![nearby(distance, 0.0)])));
        let mut shown = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
        shown.truncate(shown.len() - count);
        shown
    };
    let (short, long) = (shown(3.96, 5.0), shown(4.70, 5.0));
    let metre = short[0].w as f64 / 13.0;
    for i in [4, 5] {
        // Their drawings are of whole pixels, and there is one for each of a few sizes.
        let (longer, wider) = ((long[i].h - short[i].h) as f64, (long[i].w - short[i].w) as f64);
        assert!(near(longer, 0.74 * metre, 2.0) && near(wider, 0.74 * metre * 1.74 / 3.96, 2.0), "{longer} {wider}");
        assert!(near(middle_of(&long[i], FULL_HD).1, middle_of(&short[i], FULL_HD).1, 0.01));
    }
    assert!(!shown(3.96, 10.6).is_empty() && shown(4.70, 10.6).is_empty());
}

#[test]
fn nothing_leaves_the_disc() {
    for size in WINDOWS {
        let shown = on_the_radar(surrounded(), size);
        if size.0 < 320 || size.1 < 180 {
            // There may be room for a part of it.
            assert!(shown.iter().all(|quad| is_fine(quad, size)));
            continue;
        }
        assert!(shown.len() > 4 + 3 + 200 + 1);
        let (x, y) = ((shown[0].x + shown[0].w) as f64, (shown[0].y + shown[0].h) as f64);
        let radius = shown[0].w as f64;
        for quad in &shown {
            assert!(is_fine(quad, size));
        }
        // The corners of a car, which are inside of its quad.
        let metre = radius / 13.0;
        for quad in &shown[7..] {
            let (across, down) = ((quad.x + 0.5 * quad.w) as f64 - x, (quad.y + 0.5 * quad.h) as f64 - y);
            let reach = 0.5 * (3.96f64 * 3.96 + 1.74 * 1.74).sqrt() * metre;
            assert!((across * across + down * down).sqrt() + reach <= radius + 0.01, "{size:?}");
        }
    }
}

/// With all lights, a notice of three lines, the table of a server, and a stalled engine.
#[test]
fn only_a_notice_covers_the_front_of_the_radar() {
    for share in SHARES {
        for (size, has_mirror) in usual_windows().flat_map(|size| [(size, false), (size, true)]) {
            let radar = beside_the_mirror_at(share, surrounded(), has_mirror, size);
            let radar = &radar[radar.iter().filter(|quad| quad.colour == DARK).count()..];
            let (disc, own) = (&radar[0], &radar[radar.len() - 1]);
            let whole = Quad::plain(disc.x, disc.y, 2.0 * disc.w, 2.0 * disc.h, INK);
            // From the front of the player's car on.
            let rear = Quad::plain(disc.x, own.y, 2.0 * disc.w, disc.y + 2.0 * disc.h - own.y, INK);
            for lights in [None, Some(Lights::Red(3)), Some(Lights::None)] {
                for has_notice in [false, true] {
                    let mut hud = full();
                    // There is no ghost where there are other cars.
                    hud.set_race(Race::NONE);
                    hud.set_race_view(lights.map(running));
                    if !has_notice {
                        hud.set_notice(None);
                    }
                    hud.set_mirror(has_mirror);
                    hud.set_size(share);
                    hud.set_radar(Some(surrounded()));
                    let mut snapshot = driving();
                    snapshot.is_stalled = true;
                    let shown = hud.quads(&snapshot, Phase::Running, 60.0, size);
                    let frame = if hud.mirror(size).is_some() { 4 } else { 0 };
                    assert!(is_same(&shown[frame], disc));
                    for quad in &shown[frame + radar.len()..] {
                        assert!(!meet(quad, &rear), "{size:?} {has_mirror} {lights:?} {has_notice} {quad:?} {rear:?}");
                        assert!(has_notice || !meet(quad, &whole), "{size:?} {quad:?} {whole:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn arrows_are_for_those_without_a_radar() {
    let count = |radar: Option<Radar>| {
        let mut hud = Hud::new(&car(), WHITE);
        hud.set_race_view(Some(running(Lights::None)));
        hud.set_radar(radar);
        let shown = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
        shown.iter().filter(|q| q.colour == AMBER && q.y > 500.0 && q.y < 580.0 && q.x > 400.0 && q.x < 1500.0).count()
    };
    assert!(count(None) == 4 && count(Some(quiet(Vec::new()))) == 0 && count(Some(surrounded())) == 0);
}

/// The mirror's image as a quad.
fn image_of(hud: &Hud, size: (u32, u32)) -> Option<Quad> {
    hud.mirror(size).map(|place| {
        let [x, y, w, h] = place.map(|length| length as f32);
        Quad::plain(x, y, w, h, INK)
    })
}

/// Of the windows in which the display is to be read.
fn usual_windows() -> impl Iterator<Item = (u32, u32)> {
    let more = [(1280, 720), (3440, 1440), (1024, 768), (1000, 1000), (1183, 1080), (1185, 1080), (984, 1080), (1366, 768)];
    WINDOWS.into_iter().chain(more).filter(|size| size.0 >= 320 && size.1 >= 180)
}

#[test]
fn the_mirror_is_at_the_top_in_the_middle() {
    let mut hud = in_a_race(Lights::None);
    assert!(hud.mirror(FULL_HD).is_none());
    hud.set_mirror(true);
    assert!(hud.mirror(FULL_HD) == Some([703, 27, 514, 124]));
    assert!(hud.mirror((3840, 2160)) == Some([1406, 54, 1028, 248]));
    // Smaller where there is less room, and gone where nobody would see much in it.
    let [x, _, w, h] = hud.mirror((1064, 1080)).unwrap();
    assert!((x, w) == (335, 394) && h == 94);
    assert!(hud.mirror((984, 1080)).is_some() && hud.mirror((983, 1080)).is_none());
    for size in WINDOWS {
        if let Some([x, y, w, h]) = hud.mirror(size) {
            assert!(x + w <= size.0 && y + h <= size.1 && w > 0 && h > 0);
            assert!(x.abs_diff(size.0 - x - w) <= 1, "{size:?}");
        }
    }
}

/// Something else has its place for a while.
#[test]
fn the_mirror_makes_room() {
    for lights in ALL_LIGHTS {
        let mut hud = in_a_race(lights);
        hud.set_mirror(true);
        assert!(hud.mirror(FULL_HD).is_some() == (lights == Lights::None));
    }
    // Not in a race: the gap to the ghost.
    let mut hud = full();
    hud.set_mirror(true);
    assert!(hud.mirror(FULL_HD).is_none());
    hud.set_race(Race::NONE);
    assert!(hud.mirror(FULL_HD).is_some());
}

/// In a race and on a server, with a notice, names everywhere, a radar and a stalled engine.
#[test]
fn nothing_covers_the_mirror() {
    for share in SHARES {
        for size in usual_windows() {
            for is_race in [false, true] {
                for is_stalled in [false, true] {
                    let mut hud = if is_race { in_a_race(Lights::None) } else { full() };
                    hud.set_race(Race::NONE);
                    hud.set_radar(Some(surrounded()));
                    hud.set_tags((0..400).map(|i| tag((i % 20 * size.0 / 20) as f64, (i / 20 * size.1 / 20) as f64, 1.0)).collect());
                    hud.set_mirror(true);
                    hud.set_size(share);
                    let Some(image) = image_of(&hud, size) else { continue };
                    let mut snapshot = driving();
                    snapshot.is_stalled = is_stalled;
                    let shown = hud.quads(&snapshot, Phase::Running, 60.0, size);
                    let edges: Vec<&Quad> = shown.iter().filter(|quad| touch(quad, &image)).collect();
                    assert!(shown.iter().all(|quad| is_fine(quad, size) && !meet(quad, &image)), "{size:?} {is_race}");
                    assert!(edges.len() == 4, "{size:?} {}", edges.len());
                    for edge in edges {
                        let others = shown.iter().filter(|quad| !is_same(quad, edge));
                        assert!(others.filter(|quad| meet(quad, edge)).count() == 0, "{size:?} {edge:?}");
                    }
                }
            }
        }
    }
}

/// Whether they share an edge, and more than a corner.
fn touch(a: &Quad, b: &Quad) -> bool {
    let larger = |by_x: f32, by_y: f32| Quad::plain(a.x - by_x, a.y - by_y, a.w + 2.0 * by_x, a.h + 2.0 * by_y, INK);
    !meet(a, b) && (meet(&larger(0.1, 0.0), b) || meet(&larger(0.0, 0.1), b))
}

/// It is smaller then, and doesn't move when the starting lights go out.
#[test]
fn the_radar_is_below_the_mirror() {
    for size in usual_windows() {
        let (with, without) = (beside_the_mirror(surrounded(), true, size), on_the_radar(surrounded(), size));
        let mut hud = Hud::new(&car(), WHITE);
        hud.set_mirror(true);
        let Some(image) = image_of(&hud, size) else {
            assert!(with.len() == without.len() && with.iter().zip(&without).all(|(a, b)| is_same(a, b)));
            continue;
        };
        let disc = |quads: &[Quad]| (quads[0].x + quads[0].w, quads[0].y, quads[0].y + 2.0 * quads[0].h);
        let ((x, top, bottom), (old_x, _, old_bottom)) = (disc(&with[4..]), disc(&without));
        assert!(x == old_x && top > image.y + image.h && near(bottom as f64, old_bottom as f64, 2.0), "{size:?}");
        for lights in ALL_LIGHTS {
            hud.set_race_view(Some(running(lights)));
            hud.set_radar(Some(surrounded()));
            let shown = hud.quads(&driving(), Phase::Running, 60.0, size);
            assert!(shown.iter().any(|quad| is_same(quad, &with[4])), "{size:?} {lights:?}");
        }
    }
    let radar = beside_the_mirror(surrounded(), true, FULL_HD);
    assert!((radar[4].y, radar[4].w) == (162.0, 119.0));
}

/// Left, right, bottom and top of each shape at its own size.
fn extents() -> Vec<[f64; 4]> {
    let extent = |shape: &tb_types::Shape| {
        let mut extent = [f64::MAX, f64::MIN, f64::MAX, f64::MIN];
        for vertex in &shape.vertices {
            let (x, y) = (vertex.position[0] as f64, vertex.position[1] as f64);
            extent = [extent[0].min(x), extent[1].max(x), extent[2].min(y), extent[3].max(y)];
        }
        extent
    };
    shapes().iter().map(extent).collect()
}

/// The same on the glass.
fn extent_of(sign: &Sign, extents: &[[f64; 4]]) -> [f64; 4] {
    let [left, right, bottom, top] = extents[sign.shape];
    [sign.x + sign.width * left, sign.x + sign.width * right, sign.y + sign.height * bottom, sign.y + sign.height * top]
}

/// The letters that begin in this part of the glass, from left to right.
fn written(signs: &[Sign], across: (f64, f64), up: (f64, f64)) -> String {
    let is_there = |sign: &&Sign| sign.x >= across.0 && sign.x < across.1 && sign.y >= up.0 && sign.y < up.1;
    let mut letters: Vec<&Sign> = signs.iter().filter(is_there).collect();
    letters.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut text = String::new();
    for sign in letters {
        text.extend(('!'..='~').find(|letter| shape_of(*letter) == Some(sign.shape)));
    }
    text
}

/// The letters in this part of the screen.
fn read(quads: &[Quad], sheet: &Sheet, across: (f32, f32), down: (f32, f32)) -> String {
    let is_there = |quad: &&Quad| quad.x >= across.0 && quad.x < across.1 && quad.y >= down.0 && quad.y < down.1;
    let mut letters: Vec<&Quad> = quads.iter().filter(is_there).collect();
    letters.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut text = String::new();
    for quad in letters {
        let is_it = |code: &u8| sheet.sizes.iter().any(|size| size.cell(*code).is_some_and(|cell| shows(sheet, quad, cell)));
        text.extend((b'!'..=b'~').find(is_it).map(|code| code as char));
    }
    text
}

/// At the longest texts and at none, in both units, with each lamp in each state.
#[test]
fn the_signs_of_the_dash_are_on_its_glass_and_cover_nothing() {
    let extents = extents();
    let mut huge = driving();
    (huge.body.velocity, huge.gear, huge.next_gear) = (vec3(1e4, 0.0, 0.0), 99, 99);
    let mut fast = aided();
    (fast.body.velocity, fast.engine_speed) = (vec3(200.0, 0.0, 0.0), 7600.0 * RPM);
    for (i, degrees) in [-1e4, 1e4, 888.0, -888.0].into_iter().enumerate() {
        huge.wheels[i].tread_temperature = degrees;
        fast.wheels[i].tread_temperature = -degrees;
    }
    let long = Some(timed(u64::MAX, Some(u64::MAX), None));
    let mut finished = running(Lights::None);
    finished.has_finished = true;
    let mut longest = running(Lights::None);
    (longest.place, longest.cars, longest.lap, longest.laps, longest.ahead) = (88, 88, 88, 88, Some(-1e9));
    let races = [None, Some(running(Lights::None)), Some(finished), Some(longest)];
    let snapshots = [standing(), driving(), huge, fast, broken(f64::NAN), broken(f64::INFINITY), broken(-1e300)];
    let mut hud = full();
    for snapshot in &snapshots {
        for (laps, gap) in [(None, None), (Some(timed(1, None, None)), None), (long, Some(-1e9)), (long, Some(1e9))] {
            for view in &races {
                for (is_mph, aids) in [(false, Aids::NONE), (true, Aids::ALL)] {
                    hud.set_style(&Style { is_mph, has_frame_rate: true, throttle: String::new() });
                    hud.set_laps(laps, None);
                    hud.set_race(Race { gap, ..Race::NONE });
                    hud.set_race_view(view.clone());
                    hud.set_aids(aids, snapshot);
                    let signs = hud.dash(snapshot);
                    assert!(signs.len() > 40 && signs.len() < 160, "{}", signs.len());
                    let places: Vec<[f64; 4]> = signs.iter().map(|sign| extent_of(sign, &extents)).collect();
                    for (i, place) in places.iter().enumerate() {
                        let [left, right, bottom, top] = *place;
                        // 3 mm stay free, and the glass's corners are round by 4.
                        let (side, end) = (0.5 * DASH_WIDTH - 3.0 + 1e-6, 0.5 * DASH_HEIGHT - 3.0 + 1e-6);
                        assert!(left >= -side && right <= side && bottom >= -end && top <= end, "{:?}", signs[i]);
                        assert!(right > left && top > bottom, "{:?}", signs[i]);
                        for (j, other) in places[..i].iter().enumerate() {
                            // The parts of the bar share an edge.
                            let is_apart = left > other[1] - 1e-4 || right < other[0] + 1e-4 || bottom > other[3] - 1e-4 || top < other[2] + 1e-4;
                            assert!(is_apart, "{:?} {:?}", signs[i], signs[j]);
                        }
                        assert!(i == 0 || signs[i].shape >= signs[i - 1].shape);
                    }
                    assert!(signs.iter().all(|sign| Some(sign.shape) != shape_of('?')));
                }
            }
        }
    }
}

/// The two are read back, and have to say the same.
#[test]
fn the_dash_says_what_the_screen_says() {
    let sheet = Sheet::new();
    let mut snapshot = driving();
    snapshot.body.velocity = vec3(63.0, 0.0, 0.0);
    (snapshot.gear, snapshot.next_gear) = (4, 5);
    for (i, degrees) in [21.0, 52.0, 83.0, 104.0].into_iter().enumerate() {
        snapshot.wheels[i].tread_temperature = degrees;
    }
    let mut info = car();
    info.rear.warm_to = 90.0;
    let mut hud = Hud::new(&info, WHITE);
    let times = LapTimes { lap: Lap::Timed { ticks: 83_456, sector: 1, is_valid: true }, last: Some(LapTime { ticks: 107_098, is_valid: true }), best: Some(1) };
    for (is_mph, speed, unit) in [(false, "227", "km/h"), (true, "141", "mph")] {
        hud.set_style(&Style { is_mph, has_frame_rate: true, throttle: String::new() });
        hud.set_laps(Some(times), None);
        hud.set_race(Race { gap: Some(-234.0), ..Race::NONE });
        let (screen, signs) = (hud.quads(&snapshot, Phase::Paused, 60.0, FULL_HD), hud.dash(&snapshot));
        // Where each is on the screen, and on the glass.
        for (text, across, down, on_glass, up) in [
            ("5", (1544.0, 1616.0), (938.0, 1010.0), (-22.0, 22.0), (-14.0, 0.0)),
            (speed, (1620.0, 1792.0), (930.0, 1005.0), (-22.0, 22.0), (-37.0, -30.0)),
            (unit, (1792.0, 1840.0), (995.0, 1010.0), (-22.0, 22.0), (-47.0, -40.0)),
            ("1:23.456", (40.0, 310.0), (60.0, 116.0), (-92.0, -23.0), (0.0, 10.0)),
            ("-0.23", (900.0, 1020.0), (24.0, 70.0), (-92.0, -23.0), (-23.0, -20.0)),
            ("1:47.098", (150.0, 310.0), (130.0, 150.0), (-92.0, -23.0), (-47.0, -40.0)),
            ("21", (40.0, 90.0), (900.0, 935.0), (23.0, 57.5), (0.0, 5.0)),
            ("52", (190.0, 240.0), (900.0, 935.0), (57.5, 92.0), (0.0, 5.0)),
            ("83", (40.0, 90.0), (980.0, 1010.0), (23.0, 57.5), (-16.0, -10.0)),
            ("104", (190.0, 240.0), (980.0, 1010.0), (57.5, 92.0), (-16.0, -10.0)),
        ] {
            let (one, other) = (read(&screen, &sheet, across, down), written(&signs, on_glass, up));
            assert!(one == text && other == text, "{text}: {one} on the screen, {other} in the car");
        }
    }
    // The strip beside each tyre has the colour of its number on the screen. A rear tyre may be hotter in this car.
    let signs = hud.dash(&snapshot);
    for (x, y, colour) in [(24.0, 2.0, BLUE), (86.0, 2.0, INK), (24.0, -14.5, INK), (86.0, -14.5, AMBER)] {
        let strip = signs.iter().find(|sign| sign.shape == BAR && sign.x == x && sign.y == y);
        assert!(strip.unwrap().colour == [colour[0], colour[1], colour[2]]);
    }
    // The gear is dim until it is in.
    let gear = |snapshot: &Snapshot| hud.dash(snapshot).iter().find(|sign| sign.height == 34.0).map(|sign| sign.colour);
    assert!(gear(&snapshot) == Some([QUIET[0], QUIET[1], QUIET[2]]));
    assert!(gear(&Snapshot { gear: 5, ..snapshot }) == Some([INK[0], INK[1], INK[2]]));
    let mut view = running(Lights::None);
    (view.place, view.cars, view.lap, view.laps, view.ahead) = (3, 11, 4, 15, Some(1.26));
    hud.set_race_view(Some(view.clone()));
    let left = |signs: &[Sign], y: f64| written(signs, (-92.0, -23.0), (y - 0.1, y + 0.1));
    let (screen, signs) = (hud.quads(&snapshot, Phase::Paused, 60.0, FULL_HD), hud.dash(&snapshot));
    for (text, across, down, y) in
        [("3/11", (40.0, 160.0), (60.0, 116.0), 2.0), ("4/15", (170.0, 310.0), (60.0, 116.0), -22.0), ("1.3", (150.0, 310.0), (130.0, 150.0), -46.0)]
    {
        let (one, other) = (read(&screen, &sheet, across, down), left(&signs, y));
        assert!(one == text && other == text, "{text}: {one} on the screen, {other} in the car");
    }
    // Who leads has nobody ahead, and who is done has no lap.
    (view.ahead, view.has_finished) = (None, true);
    hud.set_race_view(Some(view));
    let signs = hud.dash(&snapshot);
    assert!(left(&signs, -46.0) == "-" && left(&signs, -22.0) == "FINISHED");
    // The gauges on the screen can go, and then only they do.
    let above = |hud: &Hud| {
        let quads = hud.quads(&snapshot, Phase::Paused, 60.0, FULL_HD);
        let count = quads.iter().filter(|quad| quad.y < 860.0).count();
        (count, quads.len() - count)
    };
    let before = above(&hud);
    hud.set_gauges(false);
    assert!(before.1 > 50 && above(&hud) == (before.0, 0) && hud.dash(&snapshot) == signs);
}

/// What isn't known yet is a dash, and a lap that doesn't count is as pale as on the screen.
#[test]
fn the_dash_knows_no_more_than_there_is() {
    let mut hud = Hud::new(&car(), WHITE);
    let row = |hud: &Hud, y: f64| {
        let signs = hud.dash(&driving());
        let text = written(&signs, (-92.0, -23.0), (y - 0.1, y + 0.1));
        let first = signs.iter().find(|sign| sign.x == -91.0 && near(sign.y, y, 0.1) && sign.shape > DISC);
        (text, first.map(|sign| sign.colour))
    };
    let colour = |colour: [f32; 4]| Some([colour[0], colour[1], colour[2]]);
    let nothing = |text: &str| (String::from(text), colour(QUIET));
    for laps in [None, Some(LapTimes { lap: Lap::Out, last: None, best: None })] {
        hud.set_laps(laps, None);
        assert!(row(&hud, 2.0) == nothing("-:--.---") && row(&hud, -22.0) == nothing("-") && row(&hud, -46.0) == nothing("-:--.---"));
    }
    for (is_valid, expected) in [(true, [INK, GREEN, INK]), (false, [QUIET; 3])] {
        let last = Some(LapTime { ticks: 9, is_valid });
        hud.set_laps(Some(LapTimes { lap: Lap::Timed { ticks: 7, sector: 0, is_valid }, last, best: None }), None);
        hud.set_race(Race { gap: Some(-500.0), ..Race::NONE });
        assert!([row(&hud, 2.0).1, row(&hud, -22.0).1, row(&hud, -46.0).1] == expected.map(colour));
    }
}

/// How many pairs of the shift lamps are lit from the ends on, and whether all are blue.
fn shift_lamps(hud: &Hud, snapshot: &Snapshot) -> (usize, bool) {
    let mut lamps: Vec<Sign> = hud.dash(snapshot).into_iter().filter(|sign| sign.shape == DISC).collect();
    lamps.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert!(lamps.len() == 10);
    let is_lit = |sign: &Sign| sign.colour.iter().any(|part| *part > 0.3);
    let mut count = 0;
    for i in 0..5 {
        let (one, other) = (&lamps[i], &lamps[9 - i]);
        assert!(one.colour == other.colour && near(one.x, -other.x - other.width, 1e-9));
        // None is lit whose neighbour towards the end is dark.
        assert!(!is_lit(one) || count == i);
        count += is_lit(one) as usize;
    }
    let is = |lamp: &Sign, colour: [f32; 4]| lamp.colour == [colour[0], colour[1], colour[2]];
    let is_blue = lamps.iter().all(|lamp| is(lamp, BLUE));
    // Before it is time, those that are lit have the colours of their places.
    for (lamp, colour) in lamps[..count].iter().zip([GREEN, GREEN, RED, RED, BLUE]) {
        assert!(is_blue || is(lamp, colour));
    }
    (count, is_blue)
}

#[test]
fn the_shift_lamps_come_on_in_order_and_in_time() {
    let mut info = car();
    info.shift_speeds = [5000.0, 5700.0, 6400.0, 7000.0, 7050.0].map(|speed| speed * RPM).to_vec();
    let hud = Hud::new(&info, WHITE);
    let mut snapshot = driving();
    snapshot.control.throttle = 1.0;
    // The top gear's lamps are for the limiter, about which the engine hangs.
    for (gear, shift) in [(1, 5000.0), (2, 5700.0), (3, 6400.0), (4, 7000.0), (5, 7050.0), (6, 0.995 * 7500.0)] {
        (snapshot.gear, snapshot.next_gear) = (gear, gear);
        let mut before = 0;
        let mut seen = [false; 6];
        for rpm in (800..7600).step_by(10) {
            snapshot.engine_speed = (rpm as f64 + 0.1) * RPM;
            let (count, is_blue) = shift_lamps(&hud, &snapshot);
            let is_time = rpm as f64 + 0.1 >= shift;
            assert!(count >= before && is_blue == is_time && (count == 5) == is_time, "{gear} {rpm} {count}");
            // Dark in the lower three quarters, and lit enough before it is time to be a warning.
            assert!(count == 0 || rpm as f64 > 0.75 * shift);
            assert!(count > 0 || (rpm as f64) < 0.85 * shift);
            before = count;
            seen[count] = true;
        }
        assert!(seen == [true; 6]);
    }
    // Who coasts or is shifting already wants no hint. Neither is reverse a gear to shift up from.
    (snapshot.gear, snapshot.next_gear, snapshot.engine_speed) = (3, 3, 7450.0 * RPM);
    assert!(shift_lamps(&hud, &snapshot) == (5, true));
    let coasting = Snapshot { control: ControlInput::NONE, ..snapshot };
    let shifting = Snapshot { next_gear: 4, ..snapshot };
    let backwards = Snapshot { gear: -1, next_gear: -1, ..snapshot };
    let shifting_to_top = Snapshot { gear: 5, next_gear: 6, engine_speed: 7490.0 * RPM, ..snapshot };
    for other in [coasting, shifting, backwards, shifting_to_top] {
        assert!(shift_lamps(&hud, &other) == (4, false));
    }
    let broken = Snapshot { engine_speed: f64::NAN, ..snapshot };
    assert!(shift_lamps(&hud, &broken) == (0, false));
}

/// The bar has the length of the one on the screen, and its colour.
#[test]
fn the_dash_has_the_bar_of_the_screen() {
    let hud = Hud::new(&car(), WHITE);
    let mut snapshot = driving();
    snapshot.control.throttle = 1.0;
    for (rpm, colour) in [(2000.0, INK), (4400.0, INK), (7100.0, AMBER), (7480.0, RED), (7900.0, RED)] {
        snapshot.engine_speed = rpm * RPM;
        let signs = hud.dash(&snapshot);
        let lit = signs.iter().filter(|sign| sign.shape == BAR && sign.y == 26.0 && sign.colour == [colour[0], colour[1], colour[2]]);
        let end = lit.map(|sign| sign.x + sign.width).fold(f64::MIN, f64::max);
        // A notch is 0.4 mm to each side of a number.
        assert!(near(end, -91.0 + 182.0 * rpm / 8000.0, 0.41), "{rpm} {end}");
    }
}

/// Whoever watches sees the aids of the car in the picture, and nothing of their own or of the car before.
#[test]
fn a_watched_car_has_its_own_aids() {
    let mut hud = Hud::new(&car(), WHITE);
    let driven = |aids: Aids, snapshot: Snapshot| Snapshot { control: ControlInput { aids, ..snapshot.control }, ..snapshot };
    let idle = |snapshot: Snapshot| Snapshot { aids: AidsReport::NONE, ..snapshot };
    let only_abs = Aids { has_abs: true, has_traction_control: false };
    let (one, other) = (driven(only_abs, aided()), driven(Aids::ALL, idle(aided())));
    // The strip below each word, and the word.
    let shown = |hud: &Hud, snapshot: &Snapshot| {
        let signs = hud.dash(snapshot);
        [(24.0, shape_of('A')), (61.0, shape_of('T'))].map(|(x, first)| {
            let strip = signs.iter().find(|sign| sign.shape == BAR && sign.x == x && sign.y == -46.0);
            let word = signs.iter().find(|sign| Some(sign.shape) == first && sign.y == -39.0).unwrap();
            let is_amber = |colour: [f32; 3]| colour == [AMBER[0], AMBER[1], AMBER[2]];
            match strip {
                None => Lamp::Off,
                Some(strip) if is_amber(strip.colour) && is_amber(word.colour) => Lamp::Acting,
                Some(strip) => {
                    assert!(!is_amber(strip.colour) && !is_amber(word.colour));
                    Lamp::Waiting
                }
            }
        })
    };
    // Those of whoever watches are the opposite each time.
    hud.set_aids_of(Some(3));
    hud.set_aids(Aids { has_abs: false, has_traction_control: true }, &one);
    assert!(shown(&hud, &one) == [Lamp::Acting, Lamp::Off]);
    // The next car is in the same tick, and its ABS doesn't act.
    hud.set_aids_of(Some(4));
    hud.set_aids(Aids::NONE, &other);
    assert!(shown(&hud, &other) == [Lamp::Waiting, Lamp::Waiting]);
    // The lamps on the screen say the same, and that a lamp stays lit for a moment is still so for a watched car.
    assert!(hud.lamps.shown(&other) == (Lamp::Waiting, Lamp::Waiting));
    hud.set_aids_of(Some(3));
    hud.set_aids(Aids::NONE, &one);
    hud.set_aids_of(Some(3));
    let later = Snapshot { tick: one.tick + 100, ..idle(one) };
    hud.set_aids(Aids::NONE, &later);
    assert!(shown(&hud, &later) == [Lamp::Acting, Lamp::Off]);
    // Back in one's own car, one's own count, also in a pause.
    hud.set_aids_of(None);
    hud.set_aids(Aids { has_abs: false, has_traction_control: true }, &later);
    assert!(shown(&hud, &later) == [Lamp::Off, Lamp::Waiting]);
}

const STAGES: [PracticeStage; 4] = [
    PracticeStage::LeadIn { left: 900, of: 2_500 },
    PracticeStage::Driving { ticks: 100 },
    PracticeStage::Driving { ticks: 5_000 },
    PracticeStage::Over,
];

fn passage(ticks: u64, braked: f64) -> Passage {
    Passage { ticks, braked: Braked::After(braked), lowest_speed: 20.0, last_speed: 40.0 }
}

/// In an exercise with ten attempts, of which the last one failed for this, if there is something.
fn practising(stage: PracticeStage, failure: Option<&'static str>) -> Hud {
    let mut hud = full();
    hud.set_table(None);
    hud.set_laps(None, None);
    hud.set_race(Race::NONE);
    let attempt = |number: u32| Attempt { number, failure: None, passage: passage(7_000, 84.0), against: Some(passage(7_250, 80.0)) };
    let last = Attempt { failure, ..attempt(10) };
    hud.set_practice(Some(Practice {
        stage,
        number: 11,
        gap: Some(-1_234.0),
        best: Some(passage(7_000, 84.0)),
        last,
        own: Some(ControlInput { steering: 0.5, brake: 1.0, ..ControlInput::NONE }),
        piece: Some((0.95, 0.1)),
        corners: ["Kanzel", "Heimkehr", "Sägewerk", "Weiher", "Försterei"].map(String::from).into(),
        headline: failure.map(|_| String::from("Kanzel, then Heimkehr")),
        attempts: std::iter::once(last).chain((1..10).rev().map(attempt)).collect(),
        quiet: None,
    }));
    hud
}

/// The same for a new player, with these words.
fn beginning(stage: PracticeStage, title: &str, text: &str) -> Hud {
    let mut hud = practising(stage, None);
    let mut practice = hud.practice.clone().unwrap();
    practice.quiet = Some(Quiet { label: String::from("Köhlerkehre, try 3 of 5"), title: String::from(title), text: String::from(text) });
    // The part has no list of names without its map.
    hud.set_practice(Some(practice));
    hud.set_parts(Parts { has_times: false, has_gap: true, has_map: false, has_speed: true, has_tyres: false, has_table: false, has_ping: false });
    hud
}

/// A new player sees the words in the middle or nothing, and never what belongs to an exercise at the left. A notice stays
/// clear of the words.
#[test]
fn a_new_player_reads_only_what_helps_now() {
    let sentence = "Slow enough. Now easier on the throttle as you turn.";
    for size in usual_windows() {
        for stage in STAGES {
            for (title, text) in [("", ""), (sentence, ""), ("Brake where the road turns orange", "Left trigger")] {
                let mut hud = beginning(stage, title, text);
                let with = hud.quads(&driving(), Phase::Running, 60.0, size);
                hud.set_notice(None);
                let all = hud.quads(&driving(), Phase::Running, 60.0, size);
                assert!(!with[all.len()..].iter().any(|a| all.iter().any(|b| meet(a, b))), "{size:?} {stage:?} {title}");
                hud.set_practice(None);
                let others = hud.quads(&driving(), Phase::Running, 60.0, size);
                let more = all.len() - others.len();
                // After an attempt without a sentence, there is nothing.
                assert_eq!(more > 0, !title.is_empty() || stage != PracticeStage::Over, "{stage:?} {title}");
                assert!(title.is_empty() || more > title.chars().filter(|letter| *letter != ' ').count());
            }
        }
    }
}

/// The sentence after an attempt is what a new player learns from, so it is as large as a single word.
#[test]
fn a_long_sentence_is_as_large_as_a_short_one() {
    for size in [(1280, 720), FULL_HD, (3440, 1440)] {
        let first_letter = |title: &str| {
            let mut hud = beginning(PracticeStage::Over, title, "");
            let all = hud.quads(&driving(), Phase::Running, 60.0, size);
            hud.set_practice(None);
            let others = hud.quads(&driving(), Phase::Running, 60.0, size);
            let is_same = |a: &Quad, b: &Quad| (a.x, a.y, a.w, a.h, a.u0, a.v0) == (b.x, b.y, b.w, b.h, b.u0, b.v0);
            let own: Vec<&Quad> = all.iter().filter(|quad| !others.iter().any(|other| is_same(quad, other))).collect();
            own[own.len() - title.chars().filter(|letter| *letter != ' ').count()].h
        };
        assert_eq!(first_letter("Slow"), first_letter("Slow enough. Now easier on the throttle as you turn."), "{size:?}");
    }
}

/// A notice too stays clear of all that belongs to an exercise, and that of the map.
#[test]
fn an_exercise_covers_nothing() {
    for share in SHARES {
        for size in usual_windows() {
            for stage in STAGES {
                for failure in [None, Some("Simulation failed")] {
                    let mut hud = practising(stage, failure);
                    hud.set_size(share);
                    let with = hud.quads(&driving(), Phase::Running, 60.0, size);
                    hud.set_notice(None);
                    let all = hud.quads(&driving(), Phase::Running, 60.0, size);
                    let practice = hud.practice.take();
                    let others = hud.quads(&driving(), Phase::Running, 60.0, size);
                    assert!(with.len() > all.len() && all.len() > others.len() + 100);
                    assert!(!with[all.len()..].iter().any(|a| all.iter().any(|b| meet(a, b))), "{share} {size:?} {practice:?}");
                    let is_same = |a: &Quad, b: &Quad| (a.x, a.y, a.w, a.h, a.u0, a.v0) == (b.x, b.y, b.w, b.h, b.u0, b.v0);
                    let own: Vec<&Quad> = all.iter().filter(|quad| !others.iter().any(|other| is_same(quad, other))).collect();
                    assert!(!own.iter().any(|a| others.iter().any(|b| meet(a, b))), "{share} {size:?} {practice:?}");
                }
            }
        }
    }
}

#[test]
fn a_lamp_goes_out_with_each_third_of_the_lead_in() {
    let all = [2_500, 1_667, 1_666, 834, 833, 1].map(|left| lit(left, 2_500));
    assert!(all == [3, 3, 2, 2, 1, 1] && lit(0, 2_500) == 0 && lit(5, 0) == 3);
}

/// At 16 pixels, as the other times at the top left. While driving, the best one stands there without a difference.
#[test]
fn an_attempt_is_told_apart_from_the_best_before_it() {
    let sheet = Sheet::new();
    let signs = |stage: PracticeStage, failure: Option<&'static str>, code: u8| {
        let shown = practising(stage, failure).quads(&driving(), Phase::Running, 60.0, FULL_HD);
        // Of the panel at the top left, without the list.
        places(&shown, &sheet, 13.0, code).into_iter().filter(|(x, y)| *x < 324.0 && *y < 244.0).count()
    };
    // The time by 0.250 less and the braking by 4 m more. The speeds are the same.
    assert!(signs(PracticeStage::Over, None, b'-') == 1 && signs(PracticeStage::Over, None, b'+') == 1);
    assert!(signs(PracticeStage::Over, Some("Too slow"), b'-') == 0);
    assert!(signs(STAGES[2], None, b'-') == 0 && signs(STAGES[2], None, b'+') == 0);
    assert!(braked_text(Braked::Never) == "-" && braked_text(Braked::After(84.4)) == "84 m");
}

/// Whether something of the display is in this part of a window of 1920x1080, by its left, top, right and bottom.
fn has_something_in(quads: &[Quad], [left, top, right, bottom]: [f32; 4]) -> bool {
    let area = Quad::plain(left, top, right - left, bottom - top, INK);
    quads.iter().any(|quad| meet(quad, &area))
}

/// Each switch takes away its own part, whose place stays empty, and nothing else.
#[test]
fn a_part_that_is_off_leaves_its_place_empty() {
    let times = [24.0, 24.0, 324.0, 244.0];
    let gap = [800.0, 24.0, 1120.0, 110.0];
    let map = [1600.0, 62.0, 1896.0, 340.0];
    let speed = [1524.0, 868.0, 1896.0, 1056.0];
    let tyres = [24.0, 868.0, 396.0, 1056.0];
    let table = [24.0, 330.0, 324.0, 642.0];
    let ping = [1670.0, 24.0, 1786.0, 48.0];
    let areas = [times, gap, map, speed, tyres, table, ping];
    let all = Parts::ALL;
    let without = [
        Parts { has_times: false, ..all },
        Parts { has_gap: false, ..all },
        Parts { has_map: false, ..all },
        Parts { has_speed: false, ..all },
        Parts { has_tyres: false, ..all },
        Parts { has_table: false, ..all },
        Parts { has_ping: false, ..all },
    ];
    for is_race in [false, true] {
        let mut hud = if is_race { in_a_race(Lights::None) } else { full() };
        hud.set_notice(None);
        let whole = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
        for i in 0..without.len() {
            hud.set_parts(without[i]);
            let shown = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
            // There is no ghost in a race.
            let is_there = i != 1 || !is_race;
            assert!(has_something_in(&whole, areas[i]) == is_there && !has_something_in(&shown, areas[i]), "{i} {is_race}");
            // The rest is as it was.
            assert!(shown.iter().all(|quad| whole.iter().any(|other| is_same(quad, other))));
            let gone = whole.iter().filter(|quad| !shown.iter().any(|other| is_same(quad, other)));
            let is_own = |quad: &Quad| (0..areas.len()).all(|j| j == i || !has_something_in(&[*quad], areas[j]));
            assert!(gone.into_iter().all(is_own), "{i} {is_race}");
        }
    }
}

const NO_PARTS: Parts = Parts { has_times: false, has_gap: false, has_map: false, has_speed: false, has_tyres: false, has_table: false, has_ping: false };

/// Flags, notices, the starting lights and a stalled engine stay, and so do an exercise's times.
#[test]
fn what_the_driver_must_not_miss_is_always_there() {
    let count = |hud: &mut Hud, snapshot: &Snapshot| {
        hud.set_parts(NO_PARTS);
        hud.set_style(&Style { is_mph: false, has_frame_rate: false, throttle: String::from("W") });
        hud.quads(snapshot, Phase::Running, 60.0, FULL_HD).len()
    };
    let mut hud = Hud::new(&car(), WHITE);
    assert!(count(&mut hud, &driving()) == 0);
    let mut stalled = driving();
    stalled.is_stalled = true;
    assert!(count(&mut hud, &stalled) > 10);
    hud.set_notice(Some(String::from(LONG)));
    assert!(count(&mut hud, &driving()) > 10);
    hud.set_banner(flag(BannerKind::Yellow, "Yellow: car in 300 m"));
    assert!(count(&mut hud, &driving()) > 10);
    let mut hud = Hud::new(&car(), WHITE);
    let mut view = running(Lights::Red(3));
    (view.is_beside_left, view.is_beside_right) = (false, false);
    hud.set_race_view(Some(view.clone()));
    let lights = count(&mut hud, &driving());
    assert!(lights >= LAMPS as usize);
    view.is_see_through = true;
    hud.set_race_view(Some(view));
    assert!(count(&mut hud, &driving()) > lights + 10);
    for stage in STAGES {
        assert!(has_something_in(&{ let mut hud = practising(stage, None); count(&mut hud, &driving()); hud.quads(&driving(), Phase::Running, 60.0, FULL_HD) }, [24.0, 24.0, 324.0, 110.0]));
    }
}

/// Without the gap to the ghost, its place is free for the mirror.
#[test]
fn the_mirror_takes_the_place_of_a_gap_that_is_off() {
    let mut hud = full();
    hud.set_mirror(true);
    assert!(hud.mirror(FULL_HD).is_none());
    hud.set_parts(Parts { has_gap: false, ..Parts::ALL });
    assert!(hud.mirror(FULL_HD).is_some());
}

/// All sizes stay in the window, whatever the number, and the display is as large as it says.
#[test]
fn the_display_has_the_size_that_is_set() {
    // The panel at the bottom right is 372 wide, with 24 beside it.
    for (share, really) in [(1.0, 1.0), (0.6, 0.6), (1.25, 1.25), (0.0, 0.6), (9.0, 1.25), (f64::NAN, 1.0), (f64::INFINITY, 1.0)] {
        let mut hud = full();
        hud.set_size(share);
        hud.set_mirror(true);
        let shown = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
        let panel = |by: f32| has_something_in(&shown, [1920.0 - 396.0 * really as f32 + by - 1.0, 1000.0, 1920.0 - 396.0 * really as f32 + by, 1010.0]);
        assert!(panel(3.0) && !panel(-3.0), "{share}");
        for size in WINDOWS {
            for quad in &hud.quads(&driving(), Phase::Running, 60.0, size) {
                assert!(is_fine(quad, size), "{share} {size:?}");
            }
        }
    }
    // Pages and viewers have their own.
    let (mut large, usual) = (full(), full());
    large.set_size(1.25);
    assert!(large.notice(FULL_HD, None).1 == usual.notice(FULL_HD, None).1);
}

/// All of them at one spot.
fn all_at(across: f64, down: f64, size: f64) -> Layout {
    Layout { spots: [Some(Spot { across, down, size }); PARTS] }
}

/// With each part that there is, and all of them in the window.
fn crowded(is_race: bool) -> Hud {
    let mut hud = if is_race { in_a_race(Lights::Red(3)) } else { full() };
    hud.set_mirror(true);
    hud.set_radar(Some(surrounded()));
    hud
}

/// It keeps the margins in the corners, in the middle, and with what no file should have.
#[test]
fn a_part_never_leaves_the_window_wherever_it_is_put() {
    let ends = [0.0, 50.0, 100.0];
    let mut layouts: Vec<Layout> = ends.iter().flat_map(|x| ends.map(|y| all_at(*x, y, 150.0))).collect();
    layouts.extend([(100.0, 100.0, 60.0), (-1e300, 1e300, 1e300), (f64::NAN, 0.0, 100.0), (0.0, f64::INFINITY, 100.0), (1.0, 1.0, f64::NAN)].map(|(x, y, size)| all_at(x, y, size)));
    for (i, layout) in layouts.into_iter().enumerate() {
        let mut huds = [crowded(false), crowded(true), practising(STAGES[i % 4], None)];
        for hud in &mut huds {
            hud.set_layout(layout);
            hud.set_size(SHARES[i % 3]);
            for size in WINDOWS {
                let (width, height) = (size.0 as f64, size.1 as f64);
                for part in Part::ALL {
                    let area = hud.area_of(part, size);
                    // To the margins, on whole pixels.
                    let margin = 24.0 * hud.window(size).1 - 0.501;
                    let is_inside = area.x >= margin && area.y >= margin && area.x + area.w <= width - margin && area.y + area.h <= height - margin;
                    assert!(is_inside, "{part:?} {size:?} {area:?}");
                }
                if let Some(image) = image_of(hud, size) {
                    assert!(is_fine(&image, size), "{size:?} {image:?}");
                }
                let shown = hud.quads(&driving(), Phase::Running, 60.0, size);
                assert!(shown.iter().chain(&hud.arrangement(&Part::ALL, &driving(), size)).all(|quad| is_fine(quad, size)), "{size:?}");
            }
        }
    }
}

/// What a part draws is where the page says that it is, wherever that may be. The times are left out: their strip isn't
/// always there.
#[test]
fn each_part_is_where_it_was_put() {
    for (across, down, percent) in [(0.0, 100.0, 100.0), (37.5, 62.5, 150.0), (100.0, 0.0, 60.0)] {
        let mut hud = crowded(false);
        hud.set_race(Race::NONE);
        hud.set_parts(NO_PARTS);
        hud.set_mirror(false);
        hud.set_radar(None);
        hud.set_style(&Style { is_mph: false, has_frame_rate: false, throttle: String::from("W") });
        hud.set_notice(None);
        hud.set_layout(all_at(across, down, percent));
        for (part, parts) in [
            (Part::Map, Parts { has_map: true, ..NO_PARTS }),
            (Part::Speed, Parts { has_speed: true, ..NO_PARTS }),
            (Part::Tyres, Parts { has_tyres: true, ..NO_PARTS }),
            (Part::Table, Parts { has_table: true, ..NO_PARTS }),
            (Part::Ping, Parts { has_ping: true, ..NO_PARTS }),
            (Part::Radar, NO_PARTS),
            (Part::Mirror, NO_PARTS),
        ] {
            hud.set_parts(parts);
            hud.set_radar(if part == Part::Radar { Some(surrounded()) } else { None });
            hud.set_mirror(part == Part::Mirror);
            let area = hud.area_of(part, FULL_HD);
            let (left, top, right, bottom) = (area.x as f32, area.y as f32, (area.x + area.w) as f32, (area.y + area.h) as f32);
            let shown = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
            let edge = |from: fn(&Quad) -> f32, least: fn(f32, f32) -> f32| shown.iter().map(from).reduce(least).unwrap();
            let edges = [
                edge(|quad| quad.x, f32::min) - left,
                edge(|quad| quad.y, f32::min) - top,
                edge(|quad| quad.x + quad.w, f32::max) - right,
                edge(|quad| quad.y + quad.h, f32::max) - bottom,
            ];
            assert!(edges.iter().all(|by| by.abs() <= 2.0), "{part:?} {edges:?}");
        }
    }
}

/// Whoever opens the page and changes nothing keeps their display. One that is taken as it is stays where it is.
#[test]
fn a_part_that_is_put_where_it_is_does_not_move() {
    for size in [(1280, 720), FULL_HD, (3440, 1440)] {
        let mut hud = crowded(false);
        for part in Part::ALL {
            hud.set_layout(Layout::USUAL);
            let (before, spot) = (hud.area_of(part, size), hud.spot_of(part, size));
            let mut layout = Layout::USUAL;
            layout.spots[part.index()] = Some(spot);
            hud.set_layout(layout);
            let after = hud.area_of(part, size);
            // To a tenth of a percent of the room. The radar is smaller below the mirror, and grows around its middle.
            let by = 0.0006 * size.0 as f64 + 1.0;
            let middle = |from: f64, length: f64| from + 0.5 * length;
            assert!(near(middle(before.x, before.w), middle(after.x, after.w), by), "{part:?} {size:?}");
            assert!(part == Part::Radar || near(before.y, after.y, by) && near(before.w, after.w, 1.0), "{part:?} {size:?} {before:?} {after:?}");
        }
    }
}

/// Flags, lights and the rest come after all that the driver can move, and look the same as without it.
#[test]
fn nothing_that_was_moved_covers_what_is_fixed() {
    for is_race in [false, true] {
        let mut hud = crowded(is_race);
        hud.set_banner(flag(BannerKind::Yellow, "Yellow: car in 300 m"));
        hud.set_layout(all_at(50.0, 0.0, 150.0));
        let mut stalled = driving();
        stalled.is_stalled = true;
        let all = hud.quads(&stalled, Phase::Running, 60.0, FULL_HD);
        hud.set_parts(Parts { has_gap: true, ..NO_PARTS });
        // Without a radar there would be arrows, and one without cars isn't seen.
        hud.set_radar(Some(quiet(Vec::new())));
        hud.set_mirror(false);
        let fixed = hud.quads(&stalled, Phase::Running, 60.0, FULL_HD);
        assert!(fixed.len() > 40 && all.len() > fixed.len() + 100);
        assert!(all[all.len() - fixed.len()..].iter().zip(&fixed).all(|(a, b)| is_same(a, b)), "{is_race}");
    }
}

/// A place that the mirror or the radar has left is free for the others, and a moved mirror is always there.
#[test]
fn the_middle_closes_up_behind_the_mirror_and_the_radar() {
    let away = Some(Spot { across: 0.0, down: 60.0, size: 100.0 });
    // Where the notice begins, and the radar.
    let look = |mirror: Option<Spot>, radar: Option<Spot>| {
        let mut hud = Hud::new(&car(), WHITE);
        hud.set_parts(NO_PARTS);
        hud.set_style(&Style { is_mph: false, has_frame_rate: false, throttle: String::from("W") });
        hud.set_mirror(true);
        hud.set_radar(Some(surrounded()));
        let mut layout = Layout::USUAL;
        layout.spots[Part::Mirror.index()] = mirror;
        layout.spots[Part::Radar.index()] = radar;
        hud.set_layout(layout);
        let bare = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD).len();
        hud.set_notice(Some(String::from("A word")));
        let shown = hud.quads(&driving(), Phase::Running, 60.0, FULL_HD);
        let mut stalled = driving();
        stalled.is_stalled = true;
        hud.set_notice(None);
        let message = hud.quads(&stalled, Phase::Running, 60.0, FULL_HD)[bare].y;
        (shown[bare].y, hud.area_of(Part::Radar, FULL_HD), message)
    };
    let (usual, moved_mirror, moved_radar, both) = (look(None, None), look(away, None), look(None, away), look(away, away));
    // Below the mirror, which ends at 154, or at the margin.
    assert!([usual.0, moved_mirror.0, moved_radar.0, both.0] == [162.0, 24.0, 162.0, 24.0]);
    // The radar is smaller below the mirror, and as large as without one if either has moved.
    assert!([usual.1.w, moved_mirror.1.w, moved_radar.1.w, both.1.w] == [238.0, 300.0, 300.0, 300.0]);
    assert!([usual.1.y, moved_mirror.1.y] == [162.0, 100.0]);
    // What stops the driver is below both, or below what is left.
    assert!(usual.2 > 400.0 && moved_mirror.2 > 400.0 && moved_radar.2 < 200.0 && both.2 < 200.0);
    // Neither the gap to the ghost nor the lights hide it any more.
    for is_race in [false, true] {
        let mut hud = crowded(is_race);
        assert!(hud.mirror(FULL_HD).is_none());
        let mut layout = Layout::USUAL;
        layout.spots[Part::Mirror.index()] = Some(Spot { across: 100.0, down: 100.0, size: 150.0 });
        hud.set_layout(layout);
        // With its frame it is 780 by 195.
        assert!(hud.mirror(FULL_HD) == Some([1920 - 24 - 780 + 5, 1080 - 24 - 195 + 5, 770, 185]));
        // Names stay clear of it there.
        hud.set_tags(vec![tag(1500.0, 950.0, 1.0)]);
        assert!(hud.quads(&driving(), Phase::Running, 60.0, FULL_HD).len() == { hud.set_tags(Vec::new()); hud.quads(&driving(), Phase::Running, 60.0, FULL_HD).len() });
        hud.set_mirror(false);
        assert!(hud.mirror(FULL_HD).is_none());
    }
}

/// The list grows upwards at the bottom, and the times stay where they are when a lap is done.
#[test]
fn parts_that_grow_stay_inside() {
    let mut hud = full();
    hud.set_layout(all_at(0.0, 100.0, 100.0));
    let heights = [2, 12, 40].map(|count| {
        hud.set_table(Some(crowd(count)));
        let area = hud.area_of(Part::Table, FULL_HD);
        assert!(area.y + area.h == 1056.0);
        area.h
    });
    assert!(heights[0] < heights[1] && heights[1] == heights[2]);
    let mut hud = Hud::new(&car(), WHITE);
    hud.set_layout(all_at(0.0, 100.0, 100.0));
    let mut place = |ticks: u64, last: Option<u64>| {
        hud.set_laps(Some(timed(ticks, last, last)), None);
        (hud.finished.is_some(), hud.area_of(Part::Times, FULL_HD))
    };
    let (before, after) = (place(100_000, None), place(10, Some(100_100)));
    assert!(!before.0 && after.0 && before.1 == after.1);
}

#[test]
fn a_pulled_part_snaps_to_the_margins_and_to_the_middle() {
    let hud = full();
    let spot = |x: f64, y: f64, snaps: bool| hud.spot_under(Part::Speed, (0.0, 0.0), (x, y), 100.0, snaps, FULL_HD);
    // 372 by 188: it begins between 24 and 1524, and between 24 and 868. The middle is at 774 and 446.
    let at = |across: f64, down: f64| Spot { across, down, size: 100.0 };
    assert!(spot(31.0, 861.0, true) == at(0.0, 100.0) && spot(781.0, 439.0, true) == at(50.0, 50.0));
    assert!(spot(33.0, 859.0, true) == at(0.6, 98.9) && spot(31.0, 861.0, false) == at(0.5, 99.2));
    assert!(spot(-1e300, 1e300, true) == at(0.0, 100.0) && spot(f64::NAN, f64::INFINITY, true) == at(0.0, 0.0));
}

/// The smallest one that is there, and what covers what.
#[test]
fn parts_are_told_apart_where_they_overlap() {
    let mut hud = crowded(false);
    let all = &Part::ALL;
    for size in [(1280, 720), FULL_HD, (3440, 1440)] {
        assert!(Part::ALL.iter().all(|part| hud.covering(all, *part, size).is_none()));
    }
    assert!(hud.part_at(all, 1710.0, 950.0, FULL_HD) == Some(Part::Speed) && hud.part_at(all, 960.0, 800.0, FULL_HD).is_none());
    let mut layout = Layout::USUAL;
    // Over the speed.
    layout.spots[Part::Mirror.index()] = Some(Spot { across: 100.0, down: 100.0, size: 150.0 });
    hud.set_layout(layout);
    assert!(hud.part_at(all, 1710.0, 950.0, FULL_HD) == Some(Part::Speed) && hud.part_at(all, 1300.0, 950.0, FULL_HD) == Some(Part::Mirror));
    for part in [Part::Speed, Part::Mirror] {
        assert!(hud.covering(all, part, FULL_HD) == Some((Part::Speed, Part::Mirror)));
    }
    assert!(hud.covering(&[Part::Speed, Part::Map], Part::Speed, FULL_HD).is_none());
}

/// The part that is moved is drawn over the page, and no longer below it. One without anything to show has its name.
#[test]
fn the_arranged_part_is_on_top() {
    let mut hud = full();
    let has_speed = |quads: &[Quad]| has_something_in(quads, [1600.0, 900.0, 1800.0, 1000.0]);
    let amber = |quads: &[Quad]| quads.iter().filter(|quad| quad.colour == AMBER && quad.h == 3.0).count();
    assert!(has_speed(&hud.quads(&driving(), Phase::Paused, 60.0, FULL_HD)));
    assert!(!has_speed(&hud.arrangement(&Part::ALL, &driving(), FULL_HD)));
    let arranged = Arranged { parts: &Part::ALL, chosen: Part::Speed, has_mirror: true, is_bare: false };
    hud.set_arranged(Some(arranged));
    assert!(!has_speed(&hud.quads(&driving(), Phase::Paused, 60.0, FULL_HD)));
    let shown = hud.arrangement(&Part::ALL, &driving(), FULL_HD);
    assert!(has_speed(&shown) && amber(&shown) == 2);
    let name = [100.0, 440.0, 250.0, 500.0];
    assert!(!has_something_in(&shown, name));
    hud.set_table(None);
    assert!(has_something_in(&hud.arrangement(&Part::ALL, &driving(), FULL_HD), name));
    // Without other cars there is no mirror, but the radar keeps clear of its frame.
    let (mirror, radar) = (hud.area_of(Part::Mirror, FULL_HD), hud.area_of(Part::Radar, FULL_HD));
    assert!(mirror.y + mirror.h <= radar.y);
    // The radar has made-up cars, also with nobody there, but only if it is on and the page has it.
    let has_radar = |hud: &Hud| has_something_in(&hud.quads(&driving(), Phase::Paused, 60.0, FULL_HD), [900.0, 200.0, 1000.0, 300.0]);
    assert!(!has_radar(&hud));
    hud.set_radar(Some(quiet(Vec::new())));
    assert!(has_radar(&hud));
    hud.set_arranged(Some(Arranged { parts: &[Part::Speed], ..arranged }));
    assert!(!has_radar(&hud));
    // Whoever wants no mirror has the radar where it is while driving.
    hud.set_arranged(Some(Arranged { has_mirror: false, ..arranged }));
    assert!(hud.area_of(Part::Radar, FULL_HD).y == 100.0);
    // Viewers have no display, so each part has its name.
    let map = [1700.0, 180.0, 1800.0, 230.0];
    let count = |hud: &Hud| hud.arrangement(&[Part::Map], &driving(), FULL_HD).iter().filter(|quad| has_something_in(&[**quad], map)).count();
    let without = count(&hud);
    hud.set_arranged(Some(Arranged { is_bare: true, ..arranged }));
    assert!(without == 0 && count(&hud) > 0);
}

/// The texts of the review's picture stay inside, and off the line and each other as long as there is room.
#[test]
fn a_sketch_keeps_its_place() {
    let hud = full();
    let stretch = |name: &str, to: f64, lost: Option<f64>| SketchStretch { name: String::from(name), to, lost, detail: String::from("104 km/h, first drive 110 km/h") };
    let bend: Vec<Vec3> = (0..100).map(|i| (0.02 * i as f64).sin_cos()).map(|(x, y)| vec3(100.0 * x, 100.0 * y, 0.0)).collect();
    let straight: Vec<Vec3> = (0..100).map(|i| vec3(i as f64, 0.0, 0.0)).collect();
    let sketch = |line: Vec<Vec3>| Sketch {
        line,
        stretches: vec![stretch("Kanzel", 0.4, Some(120.0)), stretch("Heimkehr", 0.8, Some(-40.0)), stretch("After Heimkehr", 1.0, None)],
        own: Some(0.1),
        other: Some(0.15),
        own_text: String::from("You braked after 40 m"),
        other_text: String::from("First drive, after 60 m"),
    };
    let place = canvas::area(1000.0, 60.0, 860.0, 900.0);
    for line in [bend, straight] {
        let quads = hud.sketch(&sketch(line.clone()), place, FULL_HD);
        assert!(quads.len() > 100);
        for quad in &quads {
            assert!(quad.x >= 999.9 && quad.x + quad.w <= 1860.1 && quad.y >= 59.9 && quad.y + quad.h <= 960.1, "{quad:?}");
        }
        let has = |colour: [f32; 4]| quads.iter().filter(|quad| quad.colour == colour).count() > 10;
        assert!(has(AMBER) && has(GREEN) && has(QUIET));
        assert!(hud.sketch(&sketch(line), canvas::area(0.0, 0.0, 200.0, 900.0), FULL_HD).is_empty());
    }
    assert!(hud.sketch(&sketch(Vec::new()), place, FULL_HD).is_empty());
    assert!([lost_text(123.0), lost_text(-40.0), lost_text(-4.0)] == ["+0.12 s", "-0.04 s", "0.00 s"]);
}

/// A page of the menu keeps its place while a notice comes and goes, if there is room beside it.
#[test]
fn a_notice_goes_beside_a_page_of_the_menu() {
    let hud = full();
    let size = (1920, 1080);
    let (from, to) = |quads: &[Quad]| -> (f32, f32) { (quads.iter().map(|quad| quad.x).fold(f32::MAX, f32::min), quads.iter().map(|quad| quad.x + quad.w).fold(0.0, f32::max)) }(&hud.notice(size, None).0);
    let place = |x: f64, y: f64, w: f64| Some(canvas::area(x, y, w, 600.0));
    // The pause on the left, and a review, which is wider.
    for wide in [620.0, 860.0] {
        let (quads, top, bottom) = hud.notice(size, place(96.0, 48.0, wide));
        assert!(top == 0.0 && bottom > 24.0 && quads.iter().all(|quad| quad.x as f64 >= 96.0 + wide && quad.x + quad.w <= 1920.0), "{wide}");
    }
    // A question in the middle begins below it, so both stay where they are.
    let (quads, top, _) = hud.notice(size, place(500.0, 400.0, 860.0));
    assert!(top == 0.0 && quads.iter().any(|quad| quad.x == from) && to > from);
    // Without room, the page makes way as before.
    assert!(hud.notice((1280, 960), place(64.0, 32.0, 900.0)).1 > 0.0);
}
