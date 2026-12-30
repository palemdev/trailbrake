//! Against numbers that were worked out by hand. How the driver does in the real car is what `lap TRACK check` tests.

use math::{vec3, Quat, Vec3, FORWARD, LEFT, UP, ZERO};
use tb_types::{AidsReport, AxleInfo, Body, CarInfo, ControlInput, Ribs, Snapshot, SurfaceKind, Wheel, DT, GRAVITY};

use super::line::curvature;
use super::profile::{profile, Spot};
use super::*;

mod practised;
mod window;

const PI: f64 = std::f64::consts::PI;
const LEVEL: Slope = Slope { along: 0.0, sin: 0.0, cos: 1.0, dip: 0.0 };

#[track_caller]
fn assert_near(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} isn't {b}");
}

/// A car of 1000 kg that turns with 9 m/s^2, brakes with 10 and pushes with 4, at any speed and without any drag. A
/// turn at the limit leaves nothing of the other two.
fn limits() -> Limits {
    let row = Row { turn: 9.0, brake: 10.0, push: 4.0, resistance: 0.0, downforce: 0.0 };
    let mut left = Vec::new();
    for i in 0..41 {
        let used = i as f64 / 40.0;
        left.push((1.0 - used * used).sqrt());
    }
    let gear = |up_speed: f64, open: f64| Gear { up_speed, open: vec![open; 111], closed: vec![-500.0; 111], mass: 1000.0 };
    Limits {
        length: 3.96,
        width: 1.74,
        mass: 1000.0,
        yaw_inertia: 1500.0,
        rows: vec![row; 111],
        brake_left: left.clone(),
        push_left: left,
        gears: vec![gear(20.0, 9000.0), gear(40.0, 6000.0), gear(100.0, 5000.0)],
        shift_time: 0.0,
        brake_force: 15_000.0,
        front_grip: 1.0,
    }
}

/// A square with straights of 200 m and corners of 60 m, 12 m wide, to the left. It begins with a straight.
fn square() -> Course {
    let corner = 0.5 * PI * 60.0;
    Course::new(4.0 * (200.0 + corner), |distance| {
        let side = (distance / (200.0 + corner)).floor();
        let along = distance - side * (200.0 + corner);
        let turn = if along < 200.0 { 0.0 } else { (along - 200.0) / 60.0 };
        let (sin, cos) = elementary::sin_cos(turn);
        // From the middle of the square, whose half is 160 m.
        let own = if along < 200.0 {
            vec3(along - 100.0, -160.0, 0.0)
        } else {
            vec3(100.0 + 60.0 * sin, -100.0 - 60.0 * cos, 0.0)
        };
        let (forward, turned) = (vec3(cos, sin, 0.0), Quat::about(UP, 0.5 * PI * side));
        Station {
            distance,
            position: turned.rotate(own),
            forward: turned.rotate(forward),
            left: turned.rotate(UP.cross(forward)),
            width_left: 6.0,
            width_right: 6.0,
        }
    })
}

/// Round a circle to the left, with a line along its middle.
fn ring(radius: f64) -> (Course, Plan) {
    let course = Course::new(2.0 * PI * radius, |distance| {
        let (sin, cos) = elementary::sin_cos(distance / radius);
        Station {
            distance,
            position: vec3(radius * sin, -radius * cos, 0.0),
            forward: vec3(cos, sin, 0.0),
            left: vec3(-sin, cos, 0.0),
            width_left: 6.0,
            width_right: 6.0,
        }
    });
    let offsets = vec![0.0; course.stations.len()];
    let plan = Plan::along(&course, &limits(), &offsets, 1.0);
    (course, plan)
}

#[test]
fn a_course_has_even_stations() {
    let course = square();
    // 1177 m by 3.5 m is 336, and the nearest multiple of 64 is 320.
    assert!(course.stations.len() == 320);
    assert_near(course.length, 1176.99, 0.01);
    assert_near(course.stations[1].distance, 1176.99 / 320.0, 1e-3);
}

#[test]
fn a_broken_course_gives_a_plan_of_finite_numbers() {
    let nan = vec3(f64::NAN, 0.0, f64::INFINITY);
    let course = Course::new(f64::NAN, |_| Station {
        distance: f64::NAN,
        position: nan,
        forward: nan,
        left: ZERO,
        width_left: f64::NAN,
        width_right: -3.0,
    });
    let plan = Plan::new(&course, &limits(), &Style { rounds: 1, ..Style::FAST });
    assert!(plan.time.is_finite());
    for mark in &plan.marks {
        assert!(mark.position.is_finite() && mark.speed.is_finite() && mark.acceleration.is_finite());
    }
}

#[test]
fn curvature_is_one_by_the_radius() {
    let on = |angle: f64| {
        let (sin, cos) = elementary::sin_cos(angle);
        vec3(50.0 * cos, 50.0 * sin, angle)
    };
    assert_near(curvature(on(0.1), on(0.2), on(0.35)), 0.02, 1e-12);
    assert_near(curvature(on(0.35), on(0.2), on(0.1)), -0.02, 1e-12);
    assert_near(curvature(ZERO, FORWARD, vec3(5.0, 0.0, 0.0)), 0.0, 1e-15);
    assert_near(curvature(ZERO, ZERO, ZERO), 0.0, 0.0);
}

/// The widest arc through a corner of 90 degrees touches the outside before it, the inside in its middle and the
/// outside again. With 60 m in the middle and 5 m to each side it has a radius of 55 + 10 / (1 - cos 45) = 89.1 m. The
/// line's bend grows and falls evenly instead, so it is tighter than that in the middle, but still wider than the 65 m of
/// the outside.
#[test]
fn the_racing_line_uses_the_whole_width() {
    let course = square();
    let offsets = racing_line(&course, 1.0);
    let (mut low, mut high, mut tightest) = (0.0_f64, 0.0_f64, 0.0_f64);
    let count = offsets.len();
    let at = |i: usize| course.stations[i % count].position + course.stations[i % count].left * offsets[i % count];
    for i in 0..count {
        assert!(offsets[i] >= -5.0 && offsets[i] <= 5.0);
        (low, high) = (low.min(offsets[i]), high.max(offsets[i]));
        tightest = tightest.max(curvature(at(i), at(i + 3), at(i + 6)));
    }
    assert!(low < -4.9 && high > 4.9);
    assert!(tightest < 1.0 / 65.0 && tightest > 1.0 / 89.2, "{}", 1.0 / tightest);
    // The inside is touched in the middle of the corner, 200 + 47 m from the start.
    let middle = (247.1 / course.length * count as f64).round() as usize;
    assert!(offsets[middle] > 4.9);
}

/// A lane along the outside of a corner bends less in all, also if it may only use a half of the road. It stays in its room
/// and at both ends as it is, and what is outside of its room comes no further out.
#[test]
fn a_stretch_is_evened_out() {
    let course = square();
    let (count, own) = (course.stations.len(), 110);
    let first = (60.0 / course.length * count as f64) as usize;
    let given = vec![-4.0; own];
    let bent = |offsets: &[f64]| {
        let at = |k: usize| course.stations[(first + k) % count].position + course.stations[(first + k) % count].left * offsets[k];
        (1..own - 1).map(|k| curvature(at(k - 1), at(k), at(k + 1)).powi(2)).sum::<f64>()
    };
    let even = |rooms: &[(f64, f64)]| {
        let (mut offsets, mut points) = (given.clone(), Vec::with_capacity(own));
        let place = points.as_ptr();
        even_out(&course, first, rooms, &mut offsets, &mut points, 20, 6);
        assert!(points.as_ptr() == place, "it asked for memory");
        offsets
    };
    let free = even(&vec![(-5.0, 5.0); own]);
    assert!(bent(&free) < 0.8 * bent(&given));
    assert!(free[..20] == given[..20] && free[own - 16..] == given[own - 16..]);
    assert!(free.iter().all(|offset| *offset >= -5.0 && *offset <= 5.0));
    // Only a half is its room.
    let half = even(&vec![(-5.0, 0.0); own]);
    assert!(bent(&half) < 0.95 * bent(&given) && half.iter().all(|offset| *offset >= -5.0 && *offset <= 0.0));
    let other = even(&vec![(0.0, 5.0); own]);
    assert!(other != given && other.iter().all(|offset| *offset >= -4.0 && *offset <= 5.0));
    // With too few rooms or an empty course it does nothing and never panics.
    assert!(even(&[(-5.0, 5.0); 3]) == given);
    let empty = Course { length: 0.0, stations: Vec::new() };
    even_out(&empty, 0, &[], &mut [], &mut Vec::new(), 0, 1);
}

#[test]
fn a_track_that_is_too_narrow_is_driven_in_its_middle() {
    let mut course = square();
    for station in &mut course.stations {
        (station.width_left, station.width_right) = (1.0, 0.5);
    }
    for offset in racing_line(&course, 1.5) {
        assert_near(offset, 0.25, 1e-12);
    }
}

#[test]
fn a_circle_is_driven_at_an_even_speed() {
    let (_, plan) = ring(100.0);
    // sqrt(9 * 100) = 30 m/s, and 628.3 m of it take 20.94 s.
    for mark in &plan.marks {
        assert_near(mark.speed, 30.0, 0.01);
        assert_near(mark.bend, 0.01, 1e-6);
        assert_near(mark.acceleration, 0.0, 0.01);
    }
    assert_near(plan.time, 20.944, 0.01);
}

fn straight_with_a_corner(grip: f64) -> Vec<Spot> {
    let mut spots = vec![Spot { spacing: 10.0, bend: 0.0, slope: LEVEL, grip }; 60];
    spots[30].bend = -1.0 / 40.0;
    spots
}

#[test]
fn speeds_follow_brakes_and_engine() {
    let found = profile(&limits(), &straight_with_a_corner(1.0));
    let squared = |i: usize| found.speeds[i % 60] * found.speeds[i % 60];
    // 9 * 40 in the corner, which leaves nothing for the 10 m before it and after it.
    for i in [29, 30, 31] {
        assert_near(squared(i), 360.0, 0.1);
    }
    // Then 2 * 10 * 10 more for each spot before it, and 2 * 4 * 10 after it.
    assert_near(squared(28), 560.0, 0.1);
    assert_near(squared(20), 360.0 + 9.0 * 200.0, 0.1);
    assert_near(squared(32), 440.0, 0.1);
    assert_near(squared(50), 360.0 + 19.0 * 80.0, 0.1);
    // Both meet where 200 * (29 - i) is 80 * (i + 60 - 31), at 12.4.
    assert_near(squared(12), 360.0 + 80.0 * 41.0, 0.1);
    assert_near(squared(13), 360.0 + 200.0 * 16.0, 0.1);
}

#[test]
fn less_grip_slows_all_of_it_down() {
    let found = profile(&limits(), &straight_with_a_corner(0.5));
    assert_near(found.speeds[30] * found.speeds[30], 180.0, 0.1);
    assert_near(found.speeds[28] * found.speeds[28], 280.0, 0.1);
    assert_near(found.speeds[32] * found.speeds[32], 220.0, 0.1);
}

#[test]
fn a_shift_takes_the_push_for_its_time() {
    let mut slow = limits();
    slow.shift_time = 0.4;
    let spots = straight_with_a_corner(1.0);
    let (without, with) = (profile(&limits(), &spots), profile(&slow, &spots));
    // One leaves the corner in first gear at 19 m/s, and the shift comes at 20 m/s and then at 40 m/s. Each costs
    // 4 * 0.4 = 1.6 m/s that takes a while to come back.
    assert!(with.time > without.time + 0.05 && with.time < without.time + 1.0);
    // What the car loses while it shifts mustn't bring the old gear back, or it never gets beyond that shift.
    for row in &mut slow.rows {
        row.resistance = 0.5;
    }
    let mut fastest = 0.0_f64;
    for speed in profile(&slow, &spots).speeds {
        fastest = fastest.max(speed);
    }
    assert!(fastest > 50.0, "{fastest}");
}

#[test]
fn a_banked_bend_and_a_dip_press_the_car_down() {
    // Left is 10 degrees lower, so the surface carries g * tan(10) = 1.7298 m/s^2 of a left bend by itself, and then
    // presses with g / cos(10) = 9.9613.
    let lean = 10.0 * PI / 180.0;
    let (sin, cos) = elementary::sin_cos(lean);
    let slope = Slope::of(FORWARD, vec3(0.0, cos, -sin), 0.0);
    let (sideways, pressing) = slope.turned(1.7298 / 400.0, 20.0);
    assert_near(sideways, 0.0, 1e-3);
    assert_near(pressing, 9.9613, 1e-3);
    // 20 m/s through a dip of 100 m radius take 4 m/s^2 more, and over such a crest less.
    let (_, pressing) = Slope { dip: 0.01, ..LEVEL }.turned(0.0, 20.0);
    assert_near(pressing, GRAVITY + 4.0, 1e-12);
    let (_, pressing) = Slope { dip: -0.01, ..LEVEL }.turned(0.0, 20.0);
    assert_near(pressing, GRAVITY - 4.0, 1e-12);
    // Uphill by 6%.
    assert_near(Slope::of(vec3(0.8, 0.0, 0.6), LEFT, 0.0).along, -5.886, 1e-9);
}

#[test]
fn limits_are_read_between_their_rows_and_end_at_their_ends() {
    let mut own = limits();
    own.rows[10].turn = 8.0;
    assert_near(own.at(9.75).turn, 8.25, 1e-12);
    assert_near(own.at(1e9).turn, 9.0, 0.0);
    assert_near(own.at(-5.0).turn, 9.0, 0.0);
    assert!(own.at(f64::NAN).brake.is_finite());
    assert!(own.next_gear(1, 18.1) == 1 && own.next_gear(1, 17.9) == 0 && own.next_gear(0, 50.0) == 2);
    assert!(own.gear_at(19.9) == 0 && own.gear_at(20.1) == 1 && own.gear_at(300.0) == 2);
    assert!(own.forces(1, 30.0) == (6000.0, -500.0) && own.forces(9, 30.0) == (0.0, 0.0));
    let (brake, push) = own.left_in_turn(-2.0);
    assert!(brake == 0.0 && push == 0.0);
}

#[test]
fn the_search_makes_the_lap_quicker_and_stays_on_the_track() {
    let course = square();
    let plain = Plan::new(&course, &limits(), &Style { rounds: 0, ..Style::FAST });
    let quick = Plan::new(&course, &limits(), &Style::FAST);
    assert!(quick.time < plain.time);
    for mark in &quick.marks {
        assert!(mark.offset.abs() <= 6.0 - Style::FAST.from_middle(&limits()) + 1e-12);
    }
    // At the best 89 m of radius the corners take sqrt(9 * 89) = 28.3 m/s, and at the middle's 60 m 23.2 m/s.
    let mut slowest = f64::MAX;
    for mark in &quick.marks {
        slowest = slowest.min(mark.speed);
    }
    assert!(slowest > 25.0 && slowest < 28.4, "{slowest}");
}

#[test]
fn practice_gives_grip_where_there_is_some_left() {
    let (_, mut plan) = ring(100.0);
    let before = plan.clone();
    let count = plan.marks.len();
    plan.learn(&limits(), &vec![Feel { front: 0.35, rear: 0.2, error: 0.1 }; count], 1.0);
    // 0.06 for each whole share below 0.85.
    assert_near(plan.marks[5].grip, 1.03, 1e-9);
    assert!(plan.time < before.time);
    plan.learn(&limits(), &vec![Feel { front: 0.5, rear: 1.35, error: 0.1 }; count], 1.0);
    assert_near(plan.marks[5].grip, 1.0, 1e-9);
    // Half a metre more off the line than is fine costs 0.015, up to 13 marks before it.
    let mut feels = vec![Feel { front: 0.85, rear: 0.2, error: 0.1 }; count];
    feels[60].error = 0.85;
    plan.learn(&limits(), &feels, 1.0);
    assert_near(plan.marks[54].grip, 0.985, 1e-9);
    assert_near(plan.marks[70].grip, 1.0, 1e-9);
    // A lap of another length teaches nothing.
    let same = plan.clone();
    plan.learn(&limits(), &[Feel::NONE], 1.0);
    assert!(plan.marks == same.marks);
}

fn info() -> CarInfo {
    let axle = |position: f64| AxleInfo {
        position,
        track: 1.5,
        wheel_radius: 0.3,
        wheel_width: 0.2,
        load_at_rest: 2452.5,
        peak_slip_ratio: 0.12,
        peak_slip_tangent: 0.16,
        warm_from: 30.0,
        warm_to: 80.0,
    };
    CarInfo {
        front: axle(1.25),
        rear: axle(-1.25),
        is_front_driven: false,
        mass_height: 0.5,
        length: 3.96,
        width: 1.74,
        steering_lock: 0.5,
        turning_grip: 9.4,
        turning_grip_by_square: 0.0002,
        locking_pedal: 0.735,
        locking_pedal_by_square: 0.0,
        grip_left: tb_types::GripLeft::ALL,
        idle_speed: 90.0,
        speed_limit: 780.0,
        peak_torque: 200.0,
        cylinders: 4,
        shift_speeds: vec![700.0; 2],
        gear_ratios: vec![13.0, 9.0, 6.0],
    }
}

/// A car on a level road in second gear, at `position`, turned by `angle` to the left and driving where it points.
fn driving(position: Vec3, angle: f64, speed: f64) -> Snapshot {
    let orientation = Quat::about(UP, angle);
    let wheel = Wheel {
        centre: ZERO,
        steer: 0.0,
        lean: 0.0,
        angle: 0.0,
        spin: speed / 0.3,
        load: 2452.5,
        slip_ratio: 0.0,
        slip_tangent: 0.0,
        grip_used: 0.0,
        tread_temperature: 50.0,
        wear: 0.0,
        condition: 1.0,
        surface: SurfaceKind::Asphalt,
        ribs: Ribs::NONE,
        bumps: 0.0,
    };
    Snapshot {
        tick: 0,
        epoch: 0,
        fault: None,
        body: Body {
            position,
            velocity: orientation.rotate(vec3(speed, 0.0, 0.0)),
            orientation,
            angular_velocity: ZERO,
        },
        acceleration: vec3(0.0, 0.0, GRAVITY),
        wheels: [wheel; 4],
        engine_speed: 500.0,
        engine_torque: 0.0,
        is_stalled: false,
        gear: 2,
        next_gear: 2,
        control: ControlInput::NONE,
        aids: AidsReport::NONE,
        rack_force: 0.0,
        place: None,
        last_blow: None,
        wall_speed: 0.0,
    }
}

/// In the middle of the square's first straight.
const MIDDLE: Vec3 = Vec3 { x: 0.0, y: -160.0, z: 0.0 };

/// What the driver of the square's middle line does once hands and feet have had 0.4 s.
fn answer(snapshot: &Snapshot) -> (ControlInput, Driver) {
    let course = square();
    let plan = Plan::along(&course, &limits(), &vec![0.0; course.stations.len()], 1.0);
    let mut driver = Driver::new(&limits(), &info(), Hands::QUICK, DT);
    let mut input = ControlInput::NONE;
    for _ in 0..400 {
        input = driver.drive(&plan, snapshot);
    }
    (input, driver)
}

#[test]
fn the_driver_steers_back_to_the_line() {
    let (on, driver) = answer(&driving(MIDDLE, 0.0, 30.0));
    assert_near(on.steering, 0.0, 1e-9);
    assert_near(driver.error(), 0.0, 1e-9);
    let (left, driver) = answer(&driving(MIDDLE + LEFT, 0.0, 30.0));
    assert_near(driver.error(), 1.0, 1e-9);
    let (right, _) = answer(&driving(MIDDLE - LEFT, 0.0, 30.0));
    assert!(left.steering < -0.005);
    assert_near(left.steering, -right.steering, 1e-9);
    // The nose points to the left of the line.
    let (turned, _) = answer(&driving(MIDDLE, 0.05, 30.0));
    assert!(turned.steering < -0.01);
}

#[test]
fn the_driver_countersteers() {
    // The rear slides out to the right: the car turns left faster than it should and goes to the right of its nose.
    let mut sliding = driving(MIDDLE, 0.25, 30.0);
    sliding.body.velocity = vec3(30.0, 0.0, 0.0);
    sliding.body.angular_velocity = vec3(0.0, 0.0, 0.5);
    let (input, _) = answer(&sliding);
    // The front axle goes 0.25 - 1.25 * 0.5 / 30 = 0.23 rad to the right of the nose, and more than that is needed.
    assert!(input.steering < -0.46, "{}", input.steering);
}

#[test]
fn the_pedals_follow_the_plan() {
    let (slow, _) = answer(&driving(MIDDLE, 0.0, 10.0));
    assert!(slow.throttle == 1.0 && slow.brake == 0.0);
    let (fast, _) = answer(&driving(MIDDLE, 0.0, 60.0));
    assert!(fast.throttle == 0.0 && fast.brake == 1.0);
    // Wheels that slide ease both of them, and at 1.3 times the peak the brake is off.
    for (speed, used) in [(10.0, 1.2), (60.0, 1.3)] {
        let mut sliding = driving(MIDDLE, 0.0, speed);
        for wheel in &mut sliding.wheels {
            wheel.grip_used = used;
        }
        let (input, _) = answer(&sliding);
        assert_near(input.throttle, if speed < 30.0 { 0.05 / 0.3 } else { 0.0 }, 1e-9);
        assert_near(input.brake, 0.0, 1e-9);
    }
}

#[test]
fn hands_and_feet_take_their_time() {
    let course = square();
    let plan = Plan::along(&course, &limits(), &vec![0.0; course.stations.len()], 1.0);
    let mut driver = Driver::new(&limits(), &info(), Hands { steering: 2.0, pedal: 5.0 }, 0.01);
    let seen = driving(MIDDLE + LEFT * 6.0, 0.4, 10.0);
    let first = driver.drive(&plan, &seen);
    let second = driver.drive(&plan, &seen);
    assert_near(first.steering, -0.02, 1e-12);
    assert_near(second.steering, -0.04, 1e-12);
    assert_near(second.throttle.max(second.brake), 0.1, 1e-12);
}

#[test]
fn gears_are_shifted_once_each() {
    let mut fast = driving(MIDDLE, 0.0, 30.0);
    fast.engine_speed = 710.0;
    let course = square();
    let plan = Plan::along(&course, &limits(), &vec![0.0; course.stations.len()], 1.0);
    let mut driver = Driver::new(&limits(), &info(), Hands::QUICK, DT);
    assert!(driver.drive(&plan, &fast).shift_up == 1);
    // While the gear is on its way nothing more comes.
    fast.next_gear = 3;
    assert!(driver.drive(&plan, &fast).shift_up == 1);
    // Second gear is good down to 0.9 * 20 m/s.
    let (input, _) = answer(&driving(MIDDLE, 0.0, 19.0));
    assert!(input.shift_down == 0);
    let mut driver = Driver::new(&limits(), &info(), Hands::QUICK, DT);
    assert!(driver.drive(&plan, &driving(MIDDLE, 0.0, 17.0)).shift_down == 1);
    // With driven front wheels it stays in the higher gear at the start, and holds them straighter while they spin. With
    // driven rear ones it does what it always does.
    for is_front_driven in [true, false] {
        let mut driver = Driver::new(&limits(), &CarInfo { is_front_driven, ..info() }, Hands::QUICK, DT);
        for launch in [Launch::Clear, Launch::HeldUp] {
            driver.launch(launch);
            assert!((driver.drive(&plan, &driving(MIDDLE, 0.0, 17.0)).shift_down == 0) == is_front_driven);
        }
        driver.launch(Launch::Over);
        assert!(driver.drive(&plan, &driving(MIDDLE, 0.0, 17.0)).shift_down > 0);
    }
    let steered_at = |offset: f64, heading: f64, is_front_driven: bool, launch: Launch| {
        let mut driver = Driver::new(&limits(), &CarInfo { is_front_driven, ..info() }, Hands::QUICK, DT);
        driver.launch(launch);
        let mut spinning = driving(MIDDLE + LEFT * offset, heading, 10.0);
        (spinning.wheels[0].grip_used, spinning.wheels[1].grip_used) = (1.4, 1.4);
        (0..1000).fold(0.0, |_, _| driver.drive(&plan, &spinning).steering)
    };
    let steered = |is_front_driven: bool, launch: Launch| steered_at(-4.0, 0.3, is_front_driven, launch);
    assert!(steered(true, Launch::Clear).abs() < 0.5 * steered(true, Launch::Over).abs());
    assert!(steered(true, Launch::HeldUp) == steered(true, Launch::Over));
    assert!(steered(false, Launch::Clear) == steered(false, Launch::Over));
    // One that is about to shoot past its line steers in full, to either side.
    assert!(steered_at(1.0, 0.3, true, Launch::Clear) == steered_at(1.0, 0.3, true, Launch::Over));
    assert!(steered_at(-1.0, -0.3, true, Launch::Clear) == steered_at(-1.0, -0.3, true, Launch::Over));
    // Driven wheels that turn faster than the road keep the gear, and which these are is the car's own.
    let mut spinning = driving(MIDDLE, 0.0, 17.0);
    for wheel in 0..2 {
        spinning.wheels[wheel].spin *= 1.2;
    }
    for is_front_driven in [true, false] {
        let mut driver = Driver::new(&limits(), &CarInfo { is_front_driven, ..info() }, Hands::QUICK, DT);
        assert!((driver.drive(&plan, &spinning).shift_down == 0) == is_front_driven);
        // The same for the throttle, which it takes back for driven wheels that slide.
        let mut sliding = driving(MIDDLE, 0.0, 10.0);
        sliding.wheels[0].grip_used = 1.6;
        sliding.wheels[1].grip_used = 1.6;
        let mut throttle = 0.0;
        for _ in 0..1000 {
            throttle = driver.drive(&plan, &sliding).throttle;
        }
        assert!(if is_front_driven { throttle < 0.2 } else { throttle > 0.5 });
        // Front wheels at their peak still have to steer, so they get less of it than rear ones.
        let axle = if is_front_driven { 0 } else { 2 };
        let mut full = driving(MIDDLE, 0.0, 10.0);
        (full.wheels[axle].grip_used, full.wheels[axle + 1].grip_used) = (1.0, 1.0);
        let throttle = (0..1000).fold(0.0, |_, _| driver.drive(&plan, &full).throttle);
        assert!(if is_front_driven { throttle < 0.3 } else { throttle > 0.8 });
    }
}

#[test]
fn a_lost_driver_goes_back_and_a_stuck_one_backs_off() {
    let (_, driver) = answer(&driving(MIDDLE - LEFT * 12.0, 0.0, 20.0));
    assert!(driver.mode() == Mode::Returning);
    let (_, driver) = answer(&driving(MIDDLE, 2.0, 5.0));
    assert!(driver.mode() == Mode::Returning);
    let course = square();
    let plan = Plan::along(&course, &limits(), &vec![0.0; course.stations.len()], 1.0);
    let mut driver = Driver::new(&limits(), &info(), Hands::QUICK, DT);
    let mut standing = driving(MIDDLE, 0.0, 0.0);
    let mut modes = Vec::new();
    for _ in 0..4500 {
        let input = driver.drive(&plan, &standing);
        // It waits for reverse on its brakes, and never on the throttle.
        assert!(driver.mode() != Mode::Reversing || modes.len() < 1600 || (input.brake == 0.5 && input.throttle == 0.0));
        modes.push(driver.mode());
    }
    assert!(modes[1400] == Mode::Racing && modes[1600] == Mode::Reversing);
    // Another epoch is another life.
    standing.epoch = 1;
    driver.drive(&plan, &standing);
    assert!(driver.mode() == Mode::Racing);
}

#[test]
fn no_snapshot_makes_the_driver_panic() {
    let mut broken = driving(vec3(f64::NAN, 1e300, 0.0), f64::NAN, f64::INFINITY);
    broken.gear = i32::MIN;
    broken.engine_speed = f64::NAN;
    broken.wheels[2].load = f64::NAN;
    let (_, _) = answer(&broken);
    broken.gear = i32::MAX;
    broken.next_gear = i32::MAX;
    let (_, _) = answer(&broken);
    let empty = Plan { marks: Vec::new(), time: 0.0 };
    let mut driver = Driver::new(&limits(), &info(), Hands::QUICK, DT);
    assert!(driver.drive(&empty, &broken) == ControlInput::NONE);
}

/// A car with two wheels, whose tyres give force by their slip as the driver believes they do.
struct Bicycle {
    seen: Snapshot,
}

impl Bicycle {
    fn step(&mut self, input: &ControlInput) {
        let body = self.seen.body;
        let own = body.orientation.inverse().rotate(body.velocity);
        let turning = body.angular_velocity.z;
        let force = |slip: f64| {
            let share = (slip.abs() / 0.16).min(1.0);
            4905.0 * (1.0 - (1.0 - share) * (1.0 - share)) * math::sign(slip)
        };
        let front = force(0.5 * input.steering - elementary::atan2(own.y + 1.25 * turning, own.x));
        let rear = force(-elementary::atan2(own.y - 1.25 * turning, own.x));
        let along = 6.0 * input.throttle - 15.0 * input.brake;
        let push = body.orientation.rotate(vec3(along, (front + rear) / 1000.0, 0.0));
        self.seen.body.velocity += push * DT;
        self.seen.body.angular_velocity.z += 1.25 * (front - rear) / 1500.0 * DT;
        self.seen.body.position += self.seen.body.velocity * DT;
        self.seen.body.orientation = body.orientation.advanced(self.seen.body.angular_velocity, DT);
        self.seen.tick += 1;
    }
}

#[test]
fn the_driver_follows_a_circle_and_comes_back_to_it() {
    let (_, mut plan) = ring(100.0);
    // 25 m/s takes 6.25 of the 9.81 m/s^2.
    for mark in &mut plan.marks {
        mark.speed = 25.0;
    }
    let mut car = Bicycle { seen: driving(vec3(0.0, -103.0, 0.0), 0.0, 22.0) };
    let mut driver = Driver::new(&limits(), &info(), Hands::QUICK, DT);
    let mut worst = 0.0_f64;
    for tick in 0..10_000 {
        let input = driver.drive(&plan, &car.seen);
        car.step(&input);
        if tick > 5000 {
            worst = worst.max(driver.error().abs());
        }
    }
    assert!(driver.mode() == Mode::Racing);
    assert!(worst < 0.25, "{worst}");
    assert_near(car.seen.body.velocity.length(), 25.0, 0.3);
}

#[test]
fn equal_arguments_give_equal_plans() {
    let course = square();
    let plan = || Plan::new(&course, &limits(), &Style { rounds: 2, ..Style::FAST });
    let (one, other) = (plan(), plan());
    assert!(one.time == other.time && one.marks == other.marks);
    assert!(one.nearest(MIDDLE) == other.nearest(MIDDLE));
}
