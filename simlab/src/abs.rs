//! ABS: full stops on every ground, with the bare car beside them. The limits are what the control unit reached while it
//! was made, with a little room. A limiter that sees the tyres' true slip needs 1 to 4% less road on even ground.

use crate::aided::{DAMP, DRY, GRASS, GRAVEL, KERB, Line, Patch, Trip, pedals};
use crate::drive::{Driver, rolling, speed, standing_on, yaw_rate};
use crate::estimate::{Estimate, KMH};
use crate::report::Report;
use math::{UP, Vec3, vec3};
use sim::Car;
use tb_types::{Aids, ControlInput, DT, Ground, Road, Segment, Surface, Weather};

const ABS: Aids = Aids { has_abs: true, has_traction_control: false };
/// In m/s. ABS has let go below.
const NEARLY: f64 = 10.0 * KMH;
/// How much longer than the best possible stop one with ABS may be, from a speed where the air presses hard on a car. It's
/// the same for every car. The roadster needs 1.2% more than the best, the GT3 car 4.3% and the touring car 2.7%.
const ROOM: f64 = 1.10;
/// A stop with ABS in the rain takes at most this share of one with locked wheels.
const LEFT_BY_ABS: f64 = 0.8;
/// In third gear.
const START: f64 = 100.0 * KMH;

pub fn abs(car: &Car, report: &mut Report) {
    straight(car, report);
    rain(car, report);
    split(car, report);
    turning(car, report);
    changes(car, report);
    slopes(car, report);
    lifts(car, report);
}

fn full(_: &Trip<Patch>) -> ControlInput {
    pedals(0.0, 0.0, 1.0)
}

/// As a driver who shifts down while braking.
fn shifting(trip: &Trip<Patch>) -> ControlInput {
    let speed = trip.speed();
    let shift_down = if speed < 9.0 { 2 } else if speed < 17.0 { 1 } else { 0 };
    ControlInput { shift_down, ..full(trip) }
}

fn straight(car: &Car, report: &mut Report) {
    report.title("abs: a full pedal in a straight line, without steering");
    let cases = [
        ("asphalt, in neutral, to rest", DRY, 100.0, 0, 0.2, 36.0),
        ("asphalt", DRY, 100.0, 3, NEARLY, 35.5),
        ("asphalt, from 200 km/h", DRY, 200.0, 5, NEARLY, 135.0),
        ("a kerb", KERB, 100.0, 3, NEARLY, 37.0),
        ("damp asphalt", DAMP, 100.0, 3, NEARLY, 46.5),
        ("grass", GRASS, 100.0, 3, NEARLY, 80.0),
        ("grass, in neutral", GRASS, 100.0, 0, NEARLY, 80.0),
        ("gravel", GRAVEL, 100.0, 3, NEARLY, 45.0),
        ("gravel, from 50 km/h", GRAVEL, 50.0, 2, NEARLY, 11.4),
    ];
    // Downforce is worth most of the grip there and nothing at the end of the stop, and each car has its own.
    let best = Estimate::of(car).best_stop(250.0 * KMH, NEARLY);
    report.note(&format!("asphalt, from 250 km/h: {best:.1} m at best, by hand"));
    let fastest = [("asphalt, from 250 km/h", DRY, 250.0, 6, NEARLY, ROOM * best)];
    let (mut locked, mut lost, mut swing) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (name, surface, kmh, gear, to, limit) in cases.iter().chain(&fastest).copied() {
        let stop = |aids: Aids| {
            let mut trip = Trip::new(car, Patch::of(surface), rolling(car, kmh * KMH, gear), aids);
            trip.brake_to(to, full);
            trip
        };
        let (bare, aided) = (stop(Aids::NONE), stop(ABS));
        report.note(&format!("{name}: {:.1} m with locked wheels", bare.distance));
        report.of("ABS").at_most(name, aided.distance, bare.distance.min(limit), "m");
        locked = locked.max(aided.locked);
        lost = lost.max(aided.lost);
        let swings = swings(car, Patch::of(surface), kmh, gear);
        report.note(&format!("{name}: the deceleration swings by {swings:.2} m/s^2"));
        swing = swing.max(swings);
    }
    for (name, surface, limit) in [("asphalt, shifting down", DRY, 35.5), ("grass, shifting down", GRASS, 80.0)] {
        let mut trip = Trip::new(car, Patch::of(surface), rolling(car, START, 3), ABS);
        trip.brake_to(NEARLY, shifting);
        report.at_most(name, trip.distance, limit, "m");
        report.count("  its gear at the end", trip.state.powertrain.gear.unsigned_abs() as u64, 1);
        locked = locked.max(trip.locked);
    }
    report.at_most("longest that a wheel stood", locked, 0.05, "s");
    report.at_most("greatest error of the control unit's speed", lost, 1.0, "m/s");
    // Twice as strong braking may swing by twice as much.
    report.at_most("greatest swing of the deceleration", swing, garage::expected(car, 0.5, 1.0), "m/s^2");
}

/// On rain tyres. The faster the car, the less it grips, so ABS sees the grip grow for the whole stop. A drive through a pool
/// takes most of it away at once.
fn rain(car: &Car, report: &mut Report) {
    report.title("abs: a full pedal in the rain, on rain tyres");
    let car = &car.for_weather(Weather::Rain);
    let water = Weather::Rain.water();
    let (mut locked, mut lost) = (0.0_f64, 0.0_f64);
    let in_rain = |surface: Surface| Patch { weather: Weather::Rain, ..Patch::of(surface) };
    let cases = [
        ("asphalt in the rain", Surface { water, ..DRY }),
        ("a kerb in the rain", Surface { water, grip: 0.8 * KERB.grip, ..KERB }),
        ("grass in the rain", Surface { grip: 0.55 * GRASS.grip, ..GRASS }),
    ];
    for (name, surface) in cases {
        let stop = |aids: Aids| {
            let mut trip = Trip::new(car, in_rain(surface), rolling(car, START, 3), aids);
            trip.brake_to(NEARLY, full);
            trip
        };
        let (bare, aided) = (stop(Aids::NONE), stop(ABS));
        report.at_most(name, aided.distance, LEFT_BY_ABS * bare.distance, "m");
        locked = locked.max(aided.locked);
        lost = lost.max(aided.lost);
    }
    // From 2 mm of water onto the wet road beside it.
    let pool = Patch { until: 15.0, beyond: Surface { water, ..DRY }, ..in_rain(Surface { water: water + 1.5, ..DRY }) };
    let mut trip = Trip::new(car, pool, rolling(car, START, 3), ABS);
    trip.brake_to(NEARLY, full);
    report.note(&format!("out of a pool of 15 m: {:.1} m", trip.distance));
    report.at_most("longest that a wheel stood", locked.max(trip.locked), 0.05, "s");
    report.at_most("greatest error of the control unit's speed", lost.max(trip.lost), 1.0, "m/s");

    // The road spins a wheel up again more slowly in the wet, so what tells is a foot that leaves the pedal.
    let after = |aids: Aids, brake: f64| {
        let mut trip = Trip::new(car, in_rain(Surface { water, ..DRY }), rolling(car, START, 3), Aids::NONE);
        trip.brake_to(80.0 * KMH, full);
        trip.aids = aids;
        rolls_after_with(&mut trip, brake)
    };
    let (by_abs, by_foot) = (after(ABS, 1.0), after(Aids::NONE, 0.0));
    report.note(&format!("locked wheels all roll {by_foot:.2} s after the foot leaves the pedal"));
    report.at_most("switched on with locked wheels: all roll after", by_abs / by_foot, 1.5, "times that");
    let normal = vec3(0.1, 0.0, 1.0).normalized_or(UP);
    let ground = Patch { normal, ..in_rain(Surface { water, ..DRY }) };
    let ((bare, _), (aided, down)) = (on_slope(car, ground, Aids::NONE), on_slope(car, ground, ABS));
    report.at_most("downhill by 10%, to rest", aided, LEFT_BY_ABS * bare, "m");
    report.at_most("  greatest error of the speed", down.lost, 1.5, "m/s");
}

/// How far the deceleration gets from its average over 0.2 s, once the car has dived and before it is slow. The average is
/// corrected for lagging behind: braking gets steadily weaker as a car with downforce slows down, which is no swing.
fn swings(car: &Car, road: Patch, kmh: f64, gear: usize) -> f64 {
    let mut trip = Trip::new(car, road, rolling(car, kmh * KMH, gear), ABS);
    let (mut last, mut average, mut slower, mut most) = (trip.speed(), f64::NAN, f64::NAN, 0.0_f64);
    while trip.speed() > 5.0 && trip.step(full(&trip)) {
        let slowing = (last - trip.speed()) / DT;
        last = trip.speed();
        if trip.seconds > 0.4 {
            average = if average.is_nan() { slowing } else { average + DT / 0.2 * (slowing - average) };
            slower = if slower.is_nan() { slowing } else { slower + DT / 0.2 * (average - slower) };
        }
        if trip.seconds > 0.6 {
            most = most.max((slowing - (2.0 * average - slower)).abs());
        }
    }
    most
}

/// One side is on grass or gravel, for the whole stop.
fn split(car: &Car, report: &mut Report) {
    report.title("abs: the left wheels on grass or gravel");
    let stop = |road: Patch, kmh: f64, pedal: f64, aids: Aids, is_steered: bool| {
        let gear = if kmh > 120.0 { 5 } else { 3 };
        let mut trip = Trip::new(car, road, rolling(car, kmh * KMH, gear), aids);
        let mut first = 0.0;
        while trip.speed() > NEARLY && trip.seconds < 30.0 {
            let hand = if is_steered { trip.steer(&Line::STRAIGHT) } else { 0.0 };
            if !trip.step(pedals(hand, 0.0, pedal)) {
                break;
            }
            if trip.seconds < 1.0 {
                first = trip.turned;
            }
        }
        (trip, first)
    };
    let grass = Patch::split(GRASS);
    let (bare, _) = stop(grass, 100.0, 1.0, Aids::NONE, false);
    let (hands_off, first) = stop(grass, 100.0, 1.0, ABS, false);
    let other_side = Patch { left: DRY, right: GRASS, ..grass };
    let (mirrored, _) = stop(other_side, 100.0, 1.0, ABS, false);
    report.of("ABS").at_most("grass, hands off", hands_off.distance, bare.distance, "m");
    report.of("ABS").at_most("  turned in the first second", first, 10.0, "deg");
    report.near("  the same on the other side", mirrored.distance, hands_off.distance, 0.01, "m");
    // Half a pedal is harder than a full one: the better side brakes all it is asked to, and the other can't.
    let (mut turned, mut aside, mut off) = (0.0_f64, 0.0_f64, 0.0_f64);
    for kmh in [60.0, 100.0, 140.0] {
        for pedal in [0.2, 0.35, 0.5, 0.7, 1.0] {
            let (steered, _) = stop(grass, kmh, pedal, ABS, true);
            turned = turned.max(steered.turned);
            aside = aside.max(steered.aside);
            off = off.max(stop(grass, kmh, pedal, ABS, false).0.turned);
        }
    }
    report.at_most("grass, 15 stops, hands off: most turned", off, 30.0, "deg");
    report.of("ABS").at_most("grass, 15 stops, steered: most turned", turned, 15.0, "deg");
    report.of("ABS").at_most("  furthest aside", aside, 1.5, "m");
    let (steered, _) = stop(grass, 100.0, 1.0, ABS, true);
    report.at_most("grass, steered", steered.distance, 52.0, "m");
    let (gravel, _) = stop(Patch::split(GRAVEL), 100.0, 1.0, ABS, true);
    report.at_most("gravel, steered", gravel.distance, 44.0, "m");
    report.at_most("  furthest aside", gravel.aside, 1.0, "m");
}

/// What ABS is for: the car still goes where it is steered.
fn turning(car: &Car, report: &mut Report) {
    report.title("abs: a full pedal while turning");
    let bend = Line { aside: 0.0, begins: 30.0, radius: 60.0 };
    let in_bend = |aids: Aids| {
        let driver = Driver::new(car);
        let mut trip = Trip::new(car, Patch::of(DRY), rolling(car, 68.0 * KMH, 3), aids);
        trip.go_on(5.0, |trip| pedals(trip.steer(&bend), driver.hold(&trip.state, 68.0 * KMH), 0.0));
        trip.look_anew();
        let mut off = 0.0_f64;
        while trip.speed() > 20.0 * KMH && trip.seconds < 20.0 && trip.step(pedals(trip.steer(&bend), 0.0, 1.0)) {
            off = off.max(bend.at(trip.state.chassis.position).off.abs());
        }
        (trip, off)
    };
    let ((bare, bare_off), (aided, off)) = (in_bend(Aids::NONE), in_bend(ABS));
    report.note(&format!("a 60 m bend from 68 km/h: {bare_off:.2} m off the line and {:.1} m with locked wheels", bare.distance));
    report.of("ABS").at_most("60 m bend: off the line", off, 1.0, "m");
    report.at_most("  to 20 km/h", aided.distance, 17.5, "m");
    report.at_most("  most that it slid", aided.slid, 5.0, "deg");

    // Slicks stop from 80 km/h before the gate. From 95 km/h it is as far into the stop as for the roadster.
    let kmh = garage::expected(car, 80.0, 95.0);
    let across = Line { aside: 3.0, begins: 0.0, radius: 0.0 };
    let changing = |aids: Aids, line: &Line| {
        let mut trip = Trip::new(car, Patch::of(DRY), rolling(car, kmh * KMH, 3), aids);
        let mut at_gate = f64::NAN;
        while trip.speed() > NEARLY && trip.step(pedals(trip.steer(line), 0.0, 1.0)) {
            if at_gate.is_nan() && trip.state.chassis.position.x > 20.0 {
                at_gate = trip.state.chassis.position.y;
            }
        }
        (trip, at_gate)
    };
    let ((_, bare_gate), (aided, gate)) = (changing(Aids::NONE, &across), changing(ABS, &across));
    let (straight, _) = changing(ABS, &Line::STRAIGHT);
    report.note(&format!("3 m to the left from {kmh:.0} km/h: with locked wheels, {bare_gate:.2} m after 20 m"));
    report.of("ABS").at_least("change of lane: aside after 20 m", gate, 1.9, "m");
    report.at_most("  the stop, against a straight one", aided.distance / straight.distance, 1.3, "times");
}

/// Two humps in the way, each 6 cm high and 1 m long, the second one only for the left wheels.
struct Humps;

impl Road for Humps {
    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        let along = point.x - 20.0;
        let is_there = (along > 0.0 && along < 1.0) || (along > 12.0 && along < 13.0 && point.y > 0.0);
        Ground::even(vec3(point.x, point.y, if is_there { 0.06 } else { 0.0 }), UP, DRY)
    }
}

/// Where the control unit may lose the car's speed.
fn changes(car: &Car, report: &mut Report) {
    report.title("abs: when things change");
    let mut trip = Trip::new(car, Patch::of(DRY), rolling(car, START, 3), Aids::NONE);
    trip.brake_to(80.0 * KMH, full);
    trip.aids = ABS;
    report.at_most("switched on with locked wheels: all roll after", rolls_after(&mut trip), 0.2, "s");

    let mut state = rolling(car, 80.0 * KMH, 0);
    state.powertrain.wheel_spin = [0.0; 4];
    state.aids.is_awake = true;
    let mut trip = Trip::new(car, Patch::of(DRY), state, ABS);
    report.at_most("  if it takes the car to be standing", rolls_after(&mut trip), 1.0, "s");

    let mut trip = Trip::new(car, Patch { until: 30.0, ..Patch::of(GRASS) }, rolling(car, START, 3), ABS);
    while trip.state.chassis.position.x < 32.0 && trip.step(full(&trip)) {}
    let slowing = slowing_after(&mut trip, 0.3);
    let mut same = Trip::new(car, Patch::of(DRY), rolling(car, trip.speed() + 8.0, 3), ABS);
    let firm = slowing_after(&mut same, 0.5);
    report.at_least("from grass onto asphalt: braking after 0.3 s", slowing / firm, 0.9, "of asphalt's");

    // Half of the time the foot is nearly off the pedal, and then it presses all the way.
    let pumped = |low: f64| {
        let mut trip = Trip::new(car, Patch::of(DRY), rolling(car, START, 3), ABS);
        trip.brake_to(NEARLY, |trip| pedals(0.0, 0.0, if trip.seconds * 4.0 % 1.0 < 0.5 { 1.0 } else { low }));
        trip.distance
    };
    let (off, nearly_off) = (pumped(0.0), pumped(0.015));
    report.at_most("a pedal pumped four times a second", off, 66.0, "m");
    report.near("  with a foot that never quite lets go", nearly_off, off, 2.0, "m");

    let humps = |aids: Aids| {
        let mut trip = Trip::new(car, Humps, rolling(car, START, 3), aids);
        trip.brake_to(NEARLY, |_| pedals(0.0, 0.0, 1.0));
        trip
    };
    let (bare, aided) = (humps(Aids::NONE), humps(ABS));
    report.at_most("over humps, against locked wheels", aided.distance / bare.distance, 0.9, "times");
    report.at_most("  longest that a wheel stood", aided.locked, 0.2, "s");

    // Slicks and downforce stop a car before it has turned round, unless it is faster and spins harder. The touring car,
    // whose tail is light, goes on turning for longer. To be left with speed after about one whole turn, it has to begin
    // more slowly: from 1.75 to 2.25 rad/s it then slides straight on for 0.36 to 0.70 s, at 2.5 for 0.09, and from 2.75 on
    // not at all.
    let mut state = rolling(car, garage::expected(car, 110.0, 180.0) * KMH, 0);
    state.chassis.angular_velocity.z = if car.powertrain.is_front_driven { 2.0 } else { garage::expected(car, 2.5, 3.0) };
    let mut trip = Trip::new(car, Patch::of(DRY), state, ABS);
    let (mut turned, mut straight, mut locked) = (0.0, 0.0, 0.0);
    while trip.speed() > NEARLY && trip.seconds < 20.0 && trip.step(full(&trip)) {
        turned += yaw_rate(&trip.state).to_degrees() * DT;
        if trip.sideways().abs() < 20.0 && yaw_rate(&trip.state).abs() < 0.5 {
            straight += DT;
            locked += if trip.speed() > 5.0 && trip.slip(0) < -0.6 { DT } else { 0.0 };
        }
    }
    report.at_least("a spin with the pedal held: turned", turned, 270.0, "deg");
    report.at_least("  then slid straight on for", straight, 0.1, "s");
    report.at_most("  and of that with a locked wheel", locked, 0.05, "s");

    let mut most = 0.0_f64;
    for road in [Patch::of(DRY), Patch::of(GRASS), Patch::of(GRAVEL), Patch::split(GRASS)] {
        let stop = |tick: f64| {
            let mut trip = Trip::new(car, road, rolling(car, START, 3), ABS);
            trip.tick = tick;
            trip.brake_to(NEARLY, full);
            trip.distance
        };
        most = most.max((stop(0.5 * DT) / stop(DT) - 1.0).abs());
    }
    report.of("ABS").at_most("half the tick: most that a stop changes", 100.0 * most, 2.0, "%");
}

/// Seconds until every wheel has less than 0.3 of slip.
fn rolls_after(trip: &mut Trip<Patch>) -> f64 {
    rolls_after_with(trip, 1.0)
}

/// The same with this much of the pedal.
fn rolls_after_with(trip: &mut Trip<Patch>, brake: f64) -> f64 {
    let begun = trip.seconds;
    let mut is_locked = [true; 4];
    while trip.speed() > NEARLY && trip.step(pedals(0.0, 0.0, brake)) {
        for wheel in 0..4 {
            is_locked[wheel] = is_locked[wheel] && trip.slip(wheel) < -0.3;
        }
        if is_locked == [false; 4] {
            return trip.seconds - begun;
        }
    }
    f64::NAN
}

/// The deceleration in m/s^2 over 0.3 s, after `pause` with the full pedal.
fn slowing_after(trip: &mut Trip<Patch>, pause: f64) -> f64 {
    trip.go_on(trip.seconds + pause, full);
    let speed = trip.speed();
    trip.go_on(trip.seconds + 0.3, full);
    (speed - trip.speed()) / 0.3
}

/// A driver who lets go of the brake for a moment and presses it again, as many do. The control unit has gone by its
/// accelerometer for a while by then, and mustn't take what it is off by for a slope. After 1.8 s it is off by most of what
/// it ever is. A foot that comes up much sooner finds a body that still dives.
///
/// Two other stops from the same speed show what isn't the lift's fault. One car goes on braking instead. If its pedal was
/// just too light for ABS, its control unit is off too, since it takes wheels that slip by some 5% for rolling ones. The
/// other car only begins to brake, so its weight has to come onto the front wheels first, as after a lift.
fn lifts(car: &Car, report: &mut Report) {
    report.title("abs: letting go for a moment after 1.8 s on the brake");
    let (mut longer, mut lost) = (0.0_f64, 0.0_f64);
    for (kmh, gear) in [(150.0, 4), (230.0, 6)] {
        for pedal in [0.7, 1.0] {
            for pause in [0.02, 0.1, 0.3] {
                let braking = || {
                    let mut trip = Trip::new(car, Patch::of(DRY), rolling(car, kmh * KMH, gear), ABS);
                    trip.go_on(1.8, |_| pedals(0.0, 0.0, pedal));
                    trip
                };
                let mut trip = braking();
                trip.go_on(1.8 + pause, |_| pedals(0.0, 0.0, 0.0));
                let mut held = braking();
                held.brake_to(trip.speed(), |_| pedals(0.0, 0.0, pedal));
                let mut fresh = Trip::new(car, Patch::of(DRY), rolling(car, trip.speed(), gear), ABS);
                for trip in [&mut trip, &mut held, &mut fresh] {
                    trip.look_anew();
                    trip.brake_to(NEARLY, full);
                }
                longer = longer.max(trip.distance - held.distance.max(fresh.distance));
                lost = lost.max(trip.lost - held.lost);
            }
        }
    }
    report.at_most("the stop after it, longer than without it", longer, 1.0, "m");
    report.at_most("  the control unit's speed: further off than without it", lost, 0.4, "m/s");
}

fn slopes(car: &Car, report: &mut Report) {
    report.title("abs: on a slope of 10%, from 100 km/h to rest, and then 60 s on the brake");
    for (name, tilt, limit) in [("uphill", -0.1, 33.8), ("downhill", 0.1, 39.5)] {
        let normal = vec3(tilt, 0.0, 1.0).normalized_or(UP);
        let ground = Patch { normal, ..Patch::of(DRY) };
        let (bare, _) = on_slope(car, ground, Aids::NONE);
        let (aided, mut trip) = on_slope(car, ground, ABS);
        report.note(&format!("{name}: {bare:.1} m with locked wheels"));
        report.at_most(name, aided, limit, "m");
        report.at_most("  greatest error of the speed", trip.lost, 1.0, "m/s");
        trip.go_on(trip.seconds + 2.0, full);
        let rest = trip.state.chassis.position;
        trip.go_on(trip.seconds + 60.0, full);
        report.of("ABS").at_most("  creeps", (trip.state.chassis.position - rest).length(), 0.01, "m");
        report.holds("  fault", !trip.has_fault, if trip.has_fault { "one" } else { "none" }, "none");
    }
}

/// The metres from 100 km/h to rest.
fn on_slope(car: &Car, ground: Patch, aids: Aids) -> (f64, Trip<'_, Patch>) {
    let mut state = rolling(car, START, 3);
    let standing = standing_on(car, ground.normal).chassis;
    state.chassis.position = standing.position;
    state.chassis.orientation = standing.orientation;
    state.chassis.velocity = standing.orientation.rotate(state.chassis.velocity);
    let mut trip = Trip::new(car, ground, state, aids);
    let driver = Driver::new(car);
    // A second to settle, which costs a little speed uphill.
    trip.go_on(1.0, |trip| pedals(0.0, driver.hold(&trip.state, START), 0.0));
    let share = START / speed(&trip.state);
    trip.look_anew();
    trip.brake_to(0.03, full);
    (trip.distance * share * share, trip)
}
