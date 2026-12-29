//! What matters on a track: bends that follow each other, braking into a hairpin, the way out of a corner, kerbs, and
//! what lies beside the asphalt.

use crate::bench::{in_this_weather, pedal, throttle_here, Bench, KMH};
use crate::driver::{moved, Driver};
use crate::manoeuvres::Loosening;
use crate::report::{name_of, Report};
use crate::road::{weather, TestRoad, GRASS, GRAVEL, KERB};
use sim::Car;
use tb_types::{Aids, Source, Surface, SurfaceKind, DT};

const SOURCES: [Source; 2] = [Source::Gamepad, Source::Keyboard];

/// Moves the thumb towards `hand`, or presses the key.
fn steer(bench: &mut Bench, hand: f64) {
    bench.raw.steering = match bench.raw.source {
        Source::Keyboard => hand,
        _ => moved(bench.raw.steering, hand),
    };
}

fn pedals(bench: &mut Bench, throttle: f64, brake: f64) {
    match bench.raw.source {
        Source::Keyboard => {
            bench.raw.throttle = if throttle > bench.control.throttle { 1.0 } else { 0.0 };
            bench.raw.brake = brake;
        }
        _ => {
            bench.raw.throttle = moved(bench.raw.throttle, throttle);
            bench.raw.brake = moved(bench.raw.brake, brake);
        }
    }
}

/// As `swerve`, with each side held for longer and shorter. It gives the furthest that the tail gets.
pub fn flick(car: &Car, report: &mut Report) {
    const HOLDS: [f64; 6] = [0.3, 0.45, 0.6, 0.8, 1.0, 1.5];
    report.title("flick: the whole stick or key to the left, to the right, and hands off. Tail in degrees, by s on each side");
    report.line("  km/h  source      0.3   0.45    0.6    0.8    1.0    1.5");
    for kmh in [60.0, 80.0, 100.0, 130.0, 150.0] {
        for source in SOURCES {
            let mut row = format!("{kmh:6.0}  {}", name_of(source));
            let mut worst = 0.0_f64;
            for held in HOLDS {
                let mut bench = Bench::new(car, source, kmh * KMH);
                let mut tail = 0.0_f64;
                while bench.seconds() < 2.0 * held + 2.5 {
                    let now = bench.seconds();
                    let hand = if now < held { 1.0 } else if now < 2.0 * held { -1.0 } else { 0.0 };
                    steer(&mut bench, hand);
                    // The foot stays where it was. One that held the speed would floor the pedal in a slide.
                    bench.raw.throttle = if bench.control.throttle < CRUISING { 1.0 } else { 0.0 };
                    if source == Source::Gamepad {
                        bench.raw.throttle = CRUISING;
                    }
                    bench.step();
                    tail = tail.max(bench.look().tail.abs());
                }
                worst = worst.max(tail);
                row.push_str(&format!("{tail:7.1}"));
            }
            report.line(&row);
            let label = format!("{kmh:.0} km/h {}: the tail stays below {MOST_TAIL} degrees", name_of(source));
            report.check(worst < MOST_TAIL, &label);
        }
    }
}

const MOST_TAIL: f64 = 15.0;
/// The throttle that about holds 130 km/h.
const CRUISING: f64 = 0.25;

/// One bend to the left and one to the right, as hard as the car can.
pub fn bends(car: &Car, report: &mut Report) {
    /// How long each one is held, in s, and over what part at its end the turning is measured.
    const HELD: f64 = 3.5;
    const MEASURED: f64 = 1.0;
    report.title("bends: 3.5 s to the left and 3.5 s to the right, a key or 0.85 of the stick");
    report.line("  km/h  source    first m/s^2  second m/s^2  tail  to 6 m/s^2 the other way  second front slip");
    for kmh in [50.0, 60.0, 80.0, 100.0, 130.0] {
        for source in SOURCES {
            let size = if source == Source::Keyboard { 1.0 } else { 0.85 };
            let mut bench = Bench::new(car, source, kmh * KMH);
            let (mut first, mut second, mut tail, mut changed, mut slip) = (0.0, 0.0, 0.0_f64, 0.0, 0.0);
            while bench.seconds() < 2.0 * HELD {
                let is_first = bench.seconds() < HELD;
                steer(&mut bench, if is_first { size } else { -size });
                bench.raw.throttle = bench.holding(kmh * KMH);
                bench.step();
                let now = bench.look();
                tail = tail.max(now.tail.abs());
                if is_first && bench.seconds() > HELD - MEASURED {
                    first += now.turning * DT / MEASURED;
                } else if bench.seconds() > 2.0 * HELD - MEASURED {
                    second -= now.turning * DT / MEASURED;
                    slip -= now.front_slip * DT / MEASURED;
                }
                if changed == 0.0 && now.turning < -6.0 {
                    changed = bench.seconds() - HELD;
                }
            }
            report.line(&format!(
                "{kmh:6.0}  {}  {first:11.2}  {second:12.2}  {tail:4.1}  {changed:23.2} s  {slip:17.1}",
                name_of(source)
            ));
            let label = format!("{kmh:.0} km/h {}", name_of(source));
            report.check(second > 0.97 * first, &format!("{label}: the second bend grips like the first"));
            report.check(!bench.has_fault && tail < 12.0, &format!("{label}: no slide between them"));
        }
    }
}

/// How a driver takes a hairpin.
#[derive(Clone, Copy)]
struct Approach {
    source: Source,
    aids: Aids,
    /// Of the road along x, as in `TestRoad`.
    climb: f64,
    /// Where they brake from, where they turn in, and what they want to be down to in the turn, in km/h.
    from: f64,
    turn_in: f64,
    least: f64,
    /// How much of the brakes they take into the turn. They let go of it as they steer.
    share: f64,
}

/// What came of it. Angles are in degrees and speeds in km/h.
struct Round {
    tail: f64,
    /// The lowest slip ratios.
    front: f64,
    rear: f64,
    slowest: f64,
    /// After how many seconds the nose had come round by 150 degrees, or 0.
    turned: f64,
    out: f64,
    has_fault: bool,
}

/// Hard on the brakes, into the turn with them, off them bit by bit, and out once the nose has come round by 150
/// degrees. The driver steers and brakes by feel and never answers a slide.
fn round(car: &Car, approach: &Approach) -> Round {
    let Approach { source, share, .. } = *approach;
    let [from, turn_in, least] = [approach.from, approach.turn_in, approach.least].map(|kmh| in_this_weather(car, kmh));
    // A key can only be let go sooner, which is what these shares mean there.
    let until = turn_in - (turn_in - least) * share;
    let mut bench = Bench::on(car, TestRoad::uphill(approach.climb), source, from * KMH, highest_gear(car, from));
    bench.raw.aids = approach.aids;
    // Before the turn, a driver with ABS leaves the slip to it.
    let straight = if source == Source::Keyboard || approach.aids.has_abs { 1.0 } else { pedal(car, 0.9, 0.0) };
    let (mut tail, mut front, mut rear, mut slowest) = (0.0_f64, 0.0_f64, 0.0_f64, 1e9_f64);
    let (mut begun, mut turned) = (0.0, 0.0);
    while bench.seconds() < 14.0 && (turned == 0.0 || bench.seconds() < turned + begun + 1.5) {
        let now = bench.look();
        let kmh = now.speed / KMH;
        if begun == 0.0 && kmh < turn_in {
            begun = bench.seconds();
            // Down by three gears.
            bench.raw.shift_down = 2;
        }
        let heading = if now.heading < -30.0 { now.heading + 360.0 } else { now.heading };
        let is_out = turned > 0.0;
        let brake = if begun == 0.0 {
            straight
        } else if is_out || kmh < until || slowest < until {
            0.0
        } else if source == Source::Keyboard {
            1.0
        } else {
            // The thumb goes out as the finger comes back.
            pedal(car, 0.9, 0.0) * share * (1.0 - bench.raw.steering) + pedal(car, 0.2, 0.0) * share
        };
        let hand = if begun == 0.0 || is_out {
            0.0
        } else if source == Source::Keyboard {
            1.0
        } else {
            0.85
        };
        steer(&mut bench, hand);
        let throttle = if is_out { 0.6 } else if brake == 0.0 { bench.holding(least * KMH) } else { 0.0 };
        pedals(&mut bench, throttle, brake);
        bench.step();
        let now = bench.look();
        slowest = if begun > 0.0 { slowest.min(now.speed / KMH) } else { slowest };
        tail = tail.max(now.tail.abs());
        if now.speed > 3.0 {
            front = front.min(now.front_drag);
            // The stiff rear of a car with driven front wheels lifts the inner one. The brakes stop it in the air, and it
            // spins up again within 0.1 s of coming down, so only the outer one, on the right, tells.
            rear = rear.min(if car.powertrain.is_front_driven { bench.state.tyres[3].slip_ratio } else { now.rear_drag });
        }
        if turned == 0.0 && begun > 0.0 && heading > 150.0 {
            turned = bench.seconds() - begun;
        }
        if tail > 90.0 {
            break;
        }
    }
    Round { tail, front, rear, slowest, turned, out: bench.look().speed / KMH, has_fault: bench.has_fault }
}

const MOST_TAIL_ON_BRAKES: f64 = 20.0;

pub fn hairpin(car: &Car, report: &mut Report) {
    report.title("hairpin: from 140 km/h into a turn of 150 degrees, turning in at 80 km/h and braking down to 50 km/h");
    report.line("  source    brakes in the turn  tail  furthest slip ratio front  rear  slowest km/h  turned after  out at km/h");
    for source in SOURCES {
        for share in [0.0, 0.4, 0.7, 1.0] {
            let approach = Approach { source, aids: Aids::NONE, climb: 0.0, from: 140.0, turn_in: 80.0, least: 50.0, share };
            let Round { tail, front, rear, slowest, turned, out, has_fault } = round(car, &approach);
            let time = if turned > 0.0 { format!("{turned:.2} s") } else { String::from("never") };
            report.line(&format!(
                "  {}  {share:18.1}  {tail:4.0}  {front:25.2}  {rear:4.2}  {slowest:12.0}  {time:>12}  {out:11.0}",
                name_of(source),
            ));
            let label = format!("{}, {share} of the brakes", name_of(source));
            // A trigger does what the finger does, so a wheel locks if the driver asks for too much.
            let has_locked = source == Source::Keyboard && (front < -0.3 || rear < -0.3);
            let holds = !has_fault && turned > 0.0 && tail < MOST_TAIL_ON_BRAKES && !has_locked;
            report.check(holds, &format!("hairpin with the {label}: round without a spin or a locked wheel"));
        }
    }
}

const ABS: Aids = Aids { has_abs: true, has_traction_control: false };

/// How a car brakes into a bend: with which aids and their name, how the road climbs and what it is called, and the speed
/// in km/h up to which the roadster shouldn't spin.
const WAYS: [(Aids, &str, f64, &str, f64); 4] = [
    (Aids::NONE, "none", 0.0, "level   ", 80.0),
    (Aids::NONE, "none", -0.08, "downhill", 75.0),
    (ABS, "ABS ", 0.0, "level   ", 100.0),
    (ABS, "ABS ", -0.08, "downhill", 90.0),
];

/// The furthest that the tail comes out with any share of the brakes, whether something failed, and whether the car came
/// round each time, if only in a spin.
fn worst_tail(car: &Car, source: Source, aids: Aids, climb: f64, turn_in: f64) -> (f64, bool, bool) {
    let (mut worst, mut has_fault, mut is_round) = (0.0_f64, false, true);
    for share in [0.3, 0.5, 0.6, 0.7, 0.8, 0.9] {
        let approach = Approach { source, aids, climb, from: turn_in + 60.0, turn_in, least: turn_in - 30.0, share };
        let result = round(car, &approach);
        worst = worst.max(result.tail);
        has_fault = has_fault || result.has_fault;
        is_round = is_round && (result.turned > 0.0 || result.tail > SPUN);
    }
    (worst, has_fault, is_round)
}

/// With its tail this far out, nobody holds a car.
const SPUN: f64 = 45.0;

/// Whether a racing car spins on the brakes, for `lab all`. It isn't meant to at any speed, so three tell, and `trail`
/// would drive 17. A spin at speeds between these only, so within 105 to 135 or 145 to 175 km/h, isn't found here.
/// `check_setups` runs `trail`, and lets the GT3 car spin by stick from some speeds on.
pub fn trail_of_racing_car(car: &Car, report: &mut Report) {
    const SPEEDS: [f64; 3] = [100.0, 140.0, 180.0];
    report.title("trail: braking into a turn of 150 degrees at three speeds, with the worst share of the brakes");
    report.line("  aids  road      source    tail at 100 km/h   140   180");
    for (aids, aids_name, climb, road_name, _) in WAYS {
        for source in SOURCES {
            let (mut tails, mut holds, mut gets_round) = (String::new(), true, true);
            for turn_in in SPEEDS {
                let (tail, has_fault, is_round) = worst_tail(car, source, aids, climb, turn_in);
                tails.push_str(&format!("{tail:6.1}"));
                holds = holds && tail <= SPUN && !has_fault;
                gets_round = gets_round && is_round;
            }
            report.line(&format!("  {aids_name}  {road_name}  {}  {:10}{tails}", name_of(source), ""));
            let label = format!("{} {}, {}", aids_name.trim_end(), road_name.trim_end(), name_of(source).trim_end());
            report.check(holds, &format!("trail with {label}: no spin at 100, 140 and 180 km/h"));
            report.check(gets_round, &format!("trail with {label}: gets round"));
        }
    }
}

/// Turning in faster and faster with some of the brakes, until the car spins. How fast that is tells a loose setup from a
/// calm one, and every car spins at last, since nobody answers the slide.
pub fn trail(car: &Car, report: &mut Report) {
    // With downforce a car doesn't slide at the speeds that tell road cars apart.
    let (slowest, looks_at) = (garage::expected(car, 75.0, 100.0), garage::expected(car, 80.0, 140.0));
    let fastest = garage::expected(car, 120.0, 180.0);
    report.title("trail: braking into a turn of 150 degrees, faster and faster until the car spins, with the worst share of the brakes");
    report.line(&format!("  aids  road      source    spins at km/h  tail at {looks_at:.0} km/h  tail at the last speed before"));
    for (aids, aids_name, climb, road_name, least) in WAYS {
        for source in SOURCES {
            let (mut turn_in, mut looked, mut last, mut has_spun, mut has_fault) = (slowest, 0.0, 0.0, false, false);
            let mut gets_round = true;
            while !has_spun && turn_in <= fastest {
                let (worst, fails, is_round) = worst_tail(car, source, aids, climb, turn_in);
                has_fault = has_fault || fails;
                gets_round = gets_round && is_round;
                if turn_in == looks_at {
                    looked = worst;
                }
                if worst > SPUN {
                    has_spun = true;
                } else {
                    last = worst;
                    turn_in += 5.0;
                }
            }
            report.line(&format!("  {aids_name}  {road_name}  {}  {turn_in:13.0}  {looked:15.1}  {last:29.1}", name_of(source)));
            let label = format!("{} {}, {}", aids_name.trim_end(), road_name.trim_end(), name_of(source).trim_end());
            report.check(!has_fault && turn_in > least, &format!("trail with {label}: no spin up to {least:.0} km/h"));
            // A car that hardly turns doesn't spin either.
            report.check(gets_round, &format!("trail with {label}: gets round"));
        }
    }
}

/// The one that `Bench::new` takes.
fn highest_gear(car: &Car, kmh: f64) -> usize {
    Bench::new(car, Source::Gamepad, kmh * KMH).state.powertrain.gear as usize
}

/// Out of a corner in second gear. The driver opens the throttle over a time and the steering with it.
pub fn exit(car: &Car, report: &mut Report) {
    const START: f64 = 2.0;
    report.title("exit: out of a tight left turn in second gear, throttle and steering opened together");
    report.line("  km/h  source    opened over s  tail  rear slip  speed after 3 s km/h");
    for kmh in [45.0, 55.0].map(|kmh| in_this_weather(car, kmh)) {
        for source in SOURCES {
            for over in [0.5, 1.0, 1.5] {
                let mut bench = Bench::in_gear(car, source, kmh * KMH, 2);
                let (mut tail, mut rear) = (0.0_f64, 0.0_f64);
                while bench.seconds() < START + 3.0 {
                    let share = math::clamp((bench.seconds() - START) / over, 0.0, 1.0);
                    let hand = if source == Source::Gamepad {
                        0.7 * (1.0 - share)
                    } else if bench.look().steering > 12.0 * (1.0 - share) {
                        0.0
                    } else {
                        1.0
                    };
                    steer(&mut bench, hand);
                    let holding = bench.holding(kmh * KMH);
                    pedals(&mut bench, holding.max(share * throttle_here(car, kmh)), 0.0);
                    bench.step();
                    let now = bench.look();
                    if bench.seconds() > START {
                        tail = tail.max(now.tail);
                        rear = rear.max(now.rear_slip.abs());
                    }
                }
                let end = bench.look().speed / KMH;
                report.line(&format!("{kmh:6.0}  {}  {over:13.1}  {tail:4.0}  {rear:9.1}  {end:20.0}", name_of(source)));
                let label = format!("{kmh:.0} km/h {}, opened over {over} s", name_of(source));
                report.check(!bench.has_fault && (over < 1.0 || tail < 15.0), &format!("exit at {label}: no spin"));
            }
        }
    }
}

/// The same in the wet with traction control, and with the foot or the key all the way down, as one who doesn't think of the
/// weather drives.
pub fn floored(car: &Car, report: &mut Report) {
    const START: f64 = 2.0;
    report.title("floored: out of a tight left turn in second gear, all of the throttle at once, with traction control");
    report.line("  km/h  source    tail  speed after 3 s km/h");
    for kmh in [45.0, 55.0].map(|kmh| in_this_weather(car, kmh)) {
        for source in SOURCES {
            let mut bench = Bench::in_gear(car, source, kmh * KMH, 2);
            bench.raw.aids = Aids { has_abs: false, has_traction_control: true };
            let mut tail = 0.0_f64;
            while bench.seconds() < START + 3.0 {
                let is_out = bench.seconds() > START;
                steer(&mut bench, if source == Source::Gamepad { 0.7 } else { 1.0 });
                let throttle = if is_out { 1.0 } else { bench.holding(kmh * KMH) };
                pedals(&mut bench, throttle, 0.0);
                bench.step();
                tail = tail.max(bench.look().tail.abs());
            }
            report.line(&format!("{kmh:6.0}  {}  {tail:4.1}  {:20.0}", name_of(source), bench.look().speed / KMH));
            let label = format!("floored at {kmh:.0} km/h, {}: no slide", name_of(source).trim_end());
            report.check(!bench.has_fault && tail < 15.0, &label);
        }
    }
}

/// A slide out of a tight turn, and a driver who only knows that a key is down or up: with the throttle that calms the car,
/// they hold the key against the slide once they see the tail 6 degrees out, and let go once they see it come back.
pub fn catch(car: &Car, report: &mut Report) {
    const START: f64 = 1.5;
    // With twice the power the tail comes out so quickly that a driver who takes longer is too late.
    let slowest = garage::expected(car, 0.3, 0.25);
    // One press is a rough answer, so it gets a lighter knock than the driver of `slide`, who steers all the time.
    let loosening = Loosening::of(car, 0.8);
    let (calming, staying) = if loosening.calm > 0.0 { ("opens ", "lifted") } else { ("lifts ", "stays ") };
    report.title("catch: a slide in second gear, caught by one press of the key against it");
    report.line("  km/h  reaction s  foot    result  tail deg  back deg  countersteer deg  over after");
    for kmh in [45.0, 55.0, 70.0].map(|kmh| in_this_weather(car, kmh)) {
        for (reaction, calms) in [(0.15, true), (0.2, true), (0.25, true), (0.3, true), (0.5, true), (0.2, false)] {
            let mut bench = Bench::in_gear(car, Source::Keyboard, kmh * KMH, 2);
            let mut driver = Driver::new(reaction);
            let (mut tail, mut back, mut counter, mut over) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0);
            let (mut has_seen, mut has_let_go, mut has_started) = (false, false, false);
            while bench.seconds() < 8.0 && tail < 90.0 && back < 90.0 {
                let old = driver.look(&bench);
                if !has_started && bench.seconds() > START {
                    has_started = true;
                    loosening.hit(&mut bench);
                }
                has_seen = has_seen || (has_started && old.tail > 6.0);
                has_let_go = has_let_go || (has_seen && old.tail > 6.0 && driver.tail_rate() < -20.0);
                let is_late = old.tail < 2.0;
                steer(&mut bench, if !has_seen { 1.0 } else if has_let_go || is_late { 0.0 } else { -1.0 });
                let holding = if has_started { loosening.loose } else { bench.holding(kmh * KMH) };
                pedals(&mut bench, if has_seen && calms { loosening.calm } else { holding }, 0.0);
                bench.step();
                let now = bench.look();
                if has_started {
                    tail = tail.max(now.tail);
                    back = back.max(-now.tail);
                    counter = counter.max(-now.steering);
                    if now.tail.abs() > 5.0 || now.yaw_rate.abs() > 20.0 {
                        over = bench.seconds() - START;
                    }
                }
            }
            let is_caught = !bench.has_fault && over < 5.0 && tail < 90.0 && back < 90.0;
            report.line(&format!(
                "{kmh:6.0}  {reaction:10.2}  {}  {}  {tail:8.0}  {back:8.0}  {counter:16.0}  {over:8.1} s",
                if calms { calming } else { staying },
                if is_caught { "caught" } else { "spins " },
            ));
            let label = format!("{kmh:.0} km/h, one press after {reaction} s");
            if !calms && car.powertrain.is_front_driven {
                // The key alone is enough at low speeds, and the throttle only ends it sooner.
            } else if !calms {
                report.check(!is_caught, &format!("{label}, with the foot down: not caught"));
            } else if reaction <= slowest {
                report.check(is_caught && back < 15.0, &format!("{label}: caught, without a swing back"));
            }
        }
    }
}

/// How far the car gets from `kmh` to 10 km/h, the lowest slip ratios on the way, and how far it turned.
fn stopped(car: &Car, road: TestRoad, source: Source, kmh: f64, pedal: f64) -> (f64, f64, f64, f64) {
    let gear = if kmh > 120.0 { 5 } else { 3 };
    let mut bench = Bench::on(car, road, source, kmh * KMH, gear);
    let (mut front, mut rear) = (0.0_f64, 0.0_f64);
    while bench.state.chassis.velocity.length() > 10.0 * KMH && bench.seconds() < 20.0 {
        pedals(&mut bench, 0.0, pedal);
        bench.step();
        let now = bench.look();
        front = front.min(now.front_drag);
        rear = rear.min(now.rear_drag);
    }
    (bench.look().x, front, rear, bench.look().heading)
}

/// Braking on what isn't asphalt, and at speeds with downforce.
pub fn ground(car: &Car, report: &mut Report) {
    report.title("ground: braking to 10 km/h, with the best trigger, with a key, and with the wheels locked");
    report.line("  ground       km/h  best trigger  distance m    key m  front slip ratio  rear  turned deg  locked m");
    let split = TestRoad::beside(0.0, 0.0, GRASS);
    for (name, road, kmh) in [
        ("asphalt    ", TestRoad::FLAT, 60.0),
        ("asphalt    ", TestRoad::FLAT, 100.0),
        ("asphalt    ", TestRoad::FLAT, 200.0),
        ("kerb       ", TestRoad::of(KERB), 100.0),
        ("damp       ", TestRoad::of(Surface { grip: 0.75, ..Surface::ASPHALT }), 100.0),
        ("grass      ", TestRoad::of(GRASS), 100.0),
        ("gravel     ", TestRoad::of(GRAVEL), 50.0),
        ("gravel     ", TestRoad::of(GRAVEL), 100.0),
        ("gravel     ", TestRoad::of(GRAVEL), 160.0),
        ("left grass ", split, 60.0),
        ("left grass ", split, 100.0),
        ("left grass ", split, 140.0),
        ("left gravel", TestRoad::beside(0.0, 0.0, GRAVEL), 100.0),
    ] {
        let (mut best, mut at) = (1e9, 0.0);
        for step in 5..21 {
            let pedal = 0.05 * step as f64;
            let (distance, _, _, turned) = stopped(car, road, Source::Gamepad, kmh, pedal);
            // A car that turns round isn't braked well.
            if distance < best && turned.abs() < 10.0 {
                best = distance;
                at = pedal;
            }
        }
        let (key, front, rear, turned) = stopped(car, road, Source::Keyboard, kmh, 1.0);
        let (locked, ..) = stopped(car, road, Source::Gamepad, kmh, 1.0);
        report.line(&format!(
            "  {name}  {kmh:4.0}  {at:12.2}  {best:10.1}  {key:7.1}  {front:16.2}  {rear:4.2}  {turned:10.1}  {locked:8.1}"
        ));
        // On two kinds of ground, the front wheel on the worse one may lock, or the car would hardly brake.
        let is_split = road.strip.is_some();
        // On wet grass, the front wheels are past the best slip before a finger could feel it, and the car stops no worse.
        let is_soaked = weather().is_wet() && road.surface.kind == SurfaceKind::Grass;
        let rolls = (is_split || front > if is_soaked { -0.7 } else { -0.4 }) && rear > -0.4;
        report.check(rolls, &format!("{name} {kmh:.0} km/h: a key doesn't lock a wheel"));
        report.check(key < 1.2 * best, &format!("{name} {kmh:.0} km/h: a key needs at most 20% more road"));
        report.check(turned.abs() < 10.0, &format!("{name} {kmh:.0} km/h: a key brakes straight"));
    }
}

/// The left wheels run onto a kerb that is 4 cm high, and off it.
pub fn kerb(car: &Car, report: &mut Report) {
    report.title("kerb: the left wheels on a kerb 4 cm high, hands on the wheel as before and foot on the throttle");
    report.line("  km/h  source    steering  tail  most yaw deg/s  back at y m");
    for kmh in [80.0, 130.0] {
        for source in SOURCES {
            for hand in [0.0, 1.0] {
                // The left wheels are at 0.75, and drift out to it.
                let road = TestRoad::beside(1.1, 0.04, KERB);
                let mut bench = Bench::on(car, road, source, kmh * KMH, 4);
                bench.state.chassis.velocity.y = 1.0;
                let (mut tail, mut yaw) = (0.0_f64, 0.0_f64);
                while bench.seconds() < 3.0 {
                    let steering = if bench.seconds() < 1.0 { 0.0 } else { hand };
                    steer(&mut bench, if source == Source::Gamepad { 0.6 * steering } else { steering });
                    bench.raw.throttle = bench.holding(kmh * KMH);
                    bench.step();
                    tail = tail.max(bench.look().tail.abs());
                    yaw = yaw.max(bench.look().yaw_rate.abs());
                }
                report.line(&format!(
                    "{kmh:6.0}  {}  {hand:8.1}  {tail:4.1}  {yaw:14.1}  {:11.1}",
                    name_of(source), bench.look().y,
                ));
                let label = format!("{kmh:.0} km/h {}, steering {hand}", name_of(source));
                report.check(!bench.has_fault && tail < 12.0, &format!("kerb at {label}: no slide"));
            }
        }
    }
}
