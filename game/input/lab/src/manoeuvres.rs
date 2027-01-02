//! What a driver does with the car, and the numbers that say how it went.

use crate::bench::{in_this_weather, pedal, throttle_here, Bench, KMH, Look};
use crate::driver::{Driver, moved};
use crate::report::{Report, name_of};
use crate::road::{is_usual_stick, weather, TestRoad, GRASS, GRAVEL, KERB};
use math::clamp;
use sim::Car;
use tb_types::{Source, DT};

const SOURCES: [Source; 2] = [Source::Gamepad, Source::Keyboard];
const SPEEDS: [f64; 4] = [30.0, 60.0, 100.0, 150.0];

/// The greatest steady turning at this speed, over all angles of the road wheels, and that angle in degrees.
fn best_turn(car: &Car, kmh: f64) -> (f64, f64) {
    let (mut best, mut at) = (0.0, 0.0);
    for half_degrees in 4..64 {
        let angle = 0.5 * half_degrees as f64;
        let mut bench = Bench::new(car, Source::Gamepad, kmh * KMH);
        let mut mean = 0.0;
        while bench.seconds() < 5.0 {
            bench.control.steering = angle / bench.lock() * bench.seconds().min(1.0);
            bench.control.throttle = bench.holding(kmh * KMH);
            bench.advance();
            if bench.seconds() > 4.0 {
                mean += bench.look().turning * DT;
            }
        }
        if mean > best {
            best = mean;
            at = angle;
        }
    }
    (best, at)
}

/// Where the stick ends up, in steady turns.
pub fn map(car: &Car, report: &mut Report) {
    report.title("map: steady turning in m/s^2 by stick, then the road wheels' angle in degrees");
    report.line("  km/h   stick 0.1    0.2    0.3    0.4    0.5    0.6    0.7    0.8    0.9    1.0     best at");
    for kmh in SPEEDS {
        let (mut turns, mut angles) = (format!("{kmh:6.0}        "), String::from("              "));
        let mut half = 0.0;
        for tenth in 1..11 {
            let (turning, angle) = steady(car, kmh, 0.1 * tenth as f64);
            turns.push_str(&format!("{turning:7.2}"));
            angles.push_str(&format!("{angle:7.1}"));
            if tenth == 5 {
                half = turning;
            }
        }
        let (best, at) = best_turn(car, kmh);
        report.line(&format!("{turns} {best:7.2}"));
        report.line(&format!("{angles} {at:7.1}"));
        // Another stick is chosen to feel otherwise.
        if !is_usual_stick() {
            continue;
        }
        let share = half / best;
        report.check(share > 0.25 && share < 0.8, &format!("{kmh:.0} km/h: half the stick gives {share:.2} of the best"));
        let (near, _) = steady(car, kmh, 0.85);
        // The rack of a racing car is slower: at 30 km/h its best turn needs nearly the whole lock, and with driven front
        // wheels, which turn in under power, all of it.
        let slow = if car.powertrain.is_front_driven { 0.76 } else { garage::expected(car, 0.93, 0.82) };
        let least = if kmh > 40.0 { 0.93 } else { slow };
        report.check(near > least * best, &format!("{kmh:.0} km/h: 0.85 of the stick gives {:.2} of it", near / best));
    }
}

fn steady(car: &Car, kmh: f64, stick: f64) -> (f64, f64) {
    let mut bench = Bench::new(car, Source::Gamepad, kmh * KMH);
    let mut mean = 0.0;
    while bench.seconds() < 5.0 {
        bench.raw.steering = moved(bench.raw.steering, stick);
        bench.raw.throttle = bench.holding(kmh * KMH);
        bench.step();
        if bench.seconds() > 4.0 {
            mean += bench.look().turning * DT;
        }
    }
    (mean, bench.look().steering)
}

/// The whole stick or a key, at once and held for 4 s.
pub fn full(car: &Car, report: &mut Report) {
    report.title("full: the whole stick or key at once, held for 4 s");
    report.line("  km/h  source    wheels deg  front slip  rear slip  tail  to 8 m/s^2  yaw peak/steady deg/s  steady m/s^2  of best");
    for kmh in SPEEDS {
        let (best, _) = best_turn(car, kmh);
        for source in SOURCES {
            let mut bench = Bench::new(car, source, kmh * KMH);
            let (mut front, mut rear, mut tail, mut yaw) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
            let (mut until, mut turning, mut steady_yaw) = (0.0, 0.0, 0.0);
            while bench.seconds() < 4.0 {
                bench.raw.steering = if source == Source::Gamepad { moved(bench.raw.steering, 1.0) } else { 1.0 };
                bench.raw.throttle = bench.holding(kmh * KMH);
                bench.step();
                let now = bench.look();
                front = front.max(now.front_slip.abs());
                rear = rear.max(now.rear_slip.abs());
                tail = tail.max(now.tail.abs());
                yaw = yaw.max(now.yaw_rate);
                if until == 0.0 && now.turning > 8.0 {
                    until = bench.seconds();
                }
                if bench.seconds() > 3.0 {
                    turning += now.turning * DT;
                    steady_yaw += now.yaw_rate * DT;
                }
            }
            let time = if until > 0.0 { format!("{until:.2} s") } else { String::from("never ") };
            report.line(&format!(
                "{kmh:6.0}  {}  {:10.1}  {front:10.1}  {rear:9.1}  {tail:4.1}  {time:>10}  {yaw:14.0}/{steady_yaw:<6.0}  {turning:12.2}  {:7.2}",
                name_of(source), bench.look().steering, turning / best,
            ));
            let label = format!("{kmh:.0} km/h {}: no spin, and {:.2} of the best turn", name_of(source), turning / best);
            // A slick loses more grip than a road tyre when it is turned too far.
            let dry = garage::expected(car, 0.8, 0.77);
            // On a wet road the best angle is smaller, and a slow car's lock lets the stick go further past it.
            let least = if weather().is_wet() { 0.75 } else { dry };
            report.check(!bench.has_fault && tail < 15.0 && turning > least * best, &label);
        }
    }
}

/// One lane to the left, 3.5 m, with a driver who looks 1.2 s ahead.
pub fn lane_change(car: &Car, report: &mut Report) {
    const LANE: f64 = 3.5;
    const AHEAD: f64 = 1.2;
    /// Turning in m/s^2 for each metre that they would miss it by.
    const GAIN: f64 = 2.5;
    /// Degrees of the road wheels for each m/s^2 at 100 km/h.
    const PER_TURNING: f64 = 0.33;
    report.title("lane change at 100 km/h, 3.5 m to the left");
    report.line("  source    front slip  rear slip  tail  peak m/s^2  arrives  overshoot m  off at the end m");
    let hardest = 6.0 * sim::info_in(car, weather()).grip_left.at(100.0 * KMH);
    for source in SOURCES {
        let mut bench = Bench::new(car, source, 100.0 * KMH);
        let mut driver = Driver::new(0.15);
        let (mut front, mut rear, mut tail, mut peak, mut most) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        let mut away = 0.0;
        while bench.seconds() < 7.0 {
            let old = driver.look(&bench);
            let speed = 100.0 * KMH;
            let miss = LANE - old.y - AHEAD * speed * (old.heading - old.tail).to_radians();
            driver.steer(&mut bench, PER_TURNING * clamp(GAIN * miss, -hardest, hardest));
            let pedal = bench.holding(speed);
            driver.throttle(&mut bench, pedal);
            bench.step();
            let now = bench.look();
            front = front.max(now.front_slip.abs());
            rear = rear.max(now.rear_slip.abs());
            tail = tail.max(now.tail.abs());
            peak = peak.max(now.turning.abs());
            most = most.max(now.y);
            if (now.y - LANE).abs() > 0.4 {
                away = bench.seconds();
            }
        }
        let (over, off) = ((most - LANE).max(0.0), bench.look().y - LANE);
        report.line(&format!(
            "  {}  {front:10.1}  {rear:9.1}  {tail:4.1}  {peak:10.1}  {away:5.2} s  {over:11.2}  {off:16.2}",
            name_of(source)
        ));
        let fits = !bench.has_fault && tail < 6.0 && over < 0.6 && off.abs() < 0.4 && away < 4.0;
        report.check(fits, &format!("{}: gets there without a slide", name_of(source)));
    }
}

struct Slide {
    is_caught: bool,
    tail: f64,
    /// The furthest that the car swung to the other side.
    back: f64,
    counter: f64,
    /// Until it was over.
    seconds: f64,
    has_fault: bool,
}

/// The angle at which the front wheels point to where the car goes, for as long as it slides or turns.
fn catching(driver: &Driver, old: &Look, reaction: f64) -> f64 {
    /// From the centre of mass to the front axle, in m.
    const FRONT: f64 = 1.245;
    // They see where it is heading, and make up for a part of their delay.
    let tail = old.tail + 0.7 * reaction * driver.tail_rate();
    let is_out = old.tail.abs() > 4.0 || old.yaw_rate.abs() > 20.0;
    if is_out { (FRONT * old.yaw_rate / old.speed.max(3.0)) - tail } else { 0.0 }
}

/// What brings the tail out of a tight bend, and what a driver does with the throttle to get it back. Full throttle does it
/// with driven rear wheels, and lifting ends it. With driven front wheels nothing slides under power. There a light knock
/// at the tail does it once the driver has lifted, and full throttle pulls the car straight.
#[derive(Clone, Copy)]
pub struct Loosening {
    /// The throttle that lets the tail out, and the one that brings it back.
    pub loose: f64,
    pub calm: f64,
    /// What the knock adds to the car's turning, in rad/s.
    knock: f64,
}

impl Loosening {
    /// `knock` is for a car with driven front wheels only.
    pub fn of(car: &Car, knock: f64) -> Loosening {
        if car.powertrain.is_front_driven {
            Loosening { loose: 0.0, calm: 1.0, knock }
        } else {
            Loosening { loose: throttle_here(car, 50.0), calm: 0.0, knock: 0.0 }
        }
    }

    /// Once, when the slide is to begin.
    pub fn hit(&self, bench: &mut Bench) {
        if self.knock > 0.0 {
            bench.state.chassis.angular_velocity.z += self.knock;
        }
    }
}

/// So far out in degrees, a driver sees the tail and answers.
const SEEN: f64 = 6.0;

/// From a tight left turn, with the throttle that lets the tail out, until the driver sees it. Then they use the other one
/// and point the front wheels to where the car goes, or don't.
fn slide(car: &Car, source: Source, gear: usize, kmh: f64, angle: f64, reaction: f64, answers: bool) -> Slide {
    const START: f64 = 1.5;
    let kmh = in_this_weather(car, kmh);
    let mut bench = Bench::in_gear(car, source, kmh * KMH, gear);
    let mut driver = Driver::new(reaction);
    let mut result = Slide { is_caught: false, tail: 0.0, back: 0.0, counter: 0.0, seconds: 0.0, has_fault: false };
    let loosening = Loosening::of(car, 1.0);
    let (mut has_seen, mut has_started) = (false, false);
    while bench.seconds() < 8.0 {
        let old = driver.look(&bench);
        if !has_started && bench.seconds() > START {
            has_started = true;
            loosening.hit(&mut bench);
        }
        has_seen = has_seen || (has_started && old.tail > SEEN);
        if has_seen && answers {
            let angle = catching(&driver, &old, reaction);
            driver.steer(&mut bench, angle);
            driver.throttle(&mut bench, loosening.calm);
        } else {
            // The hands stay where they are once it begins.
            if !has_started {
                driver.steer(&mut bench, angle);
            } else if source == Source::Keyboard {
                bench.raw.steering = 1.0;
            }
            let pedal = if has_started { loosening.loose } else { bench.holding(kmh * KMH) };
            driver.throttle(&mut bench, pedal);
        }
        bench.step();
        let now = bench.look();
        if has_started {
            result.tail = result.tail.max(now.tail);
            result.back = result.back.max(-now.tail);
            result.counter = result.counter.max(-now.steering);
            if now.tail.abs() > 5.0 || now.yaw_rate.abs() > 20.0 {
                result.seconds = bench.seconds() - START;
            }
        }
        if now.tail.abs() > 90.0 {
            return result;
        }
    }
    result.has_fault = bench.has_fault;
    result.is_caught = !bench.has_fault && result.seconds < 5.5;
    result
}

pub fn slides(car: &Car, report: &mut Report) {
    let how = if car.powertrain.is_front_driven { "lifting, and a knock at the tail," } else { "full throttle" };
    report.title(&format!("slide: {how} in second gear out of a tight left turn, then countersteer"));
    report.line("  In first gear, if second doesn't bring the tail of a calm car with long ratios out.");
    report.line("  km/h  source    reaction s  result   tail deg  back deg  countersteer deg  over after");
    for (kmh, angle) in [(45.0, 12.0), (55.0, 10.0)] {
        for source in SOURCES {
            let gear = if slide(car, source, 2, kmh, angle, 0.0, false).tail > SEEN { 2 } else { 1 };
            for reaction in [0.0, 0.15, 0.2, 0.25, 0.3] {
                let answers = reaction > 0.0;
                let seen = slide(car, source, gear, kmh, angle, reaction, answers);
                let shown = if answers { format!("{reaction:10.2}") } else { String::from("      none") };
                report.line(&format!(
                    "{kmh:6.0}  {}  {shown}  {}  {:8.0}  {:8.0}  {:16.0}  {:8.1} s",
                    name_of(source),
                    if seen.is_caught { "caught" } else { "spins " },
                    seen.tail, seen.back, seen.counter, seen.seconds,
                ));
                let label = format!("{kmh:.0} km/h {}", name_of(source));
                if !answers {
                    report.check(!seen.is_caught, &format!("{label}: spins if nobody steers"));
                } else if reaction <= 0.2 {
                    report.check(seen.is_caught, &format!("{label}: caught after {reaction} s"));
                }
            }
        }
    }
    if car.powertrain.is_front_driven {
        lift(car, report);
    }
}

/// Off the throttle in the middle of a bend, with the hands still. The nose has to turn in, and the tail to stay.
fn lift(car: &Car, report: &mut Report) {
    const START: f64 = 2.5;
    report.line("  km/h  the throttle shut in a bend: turning before m/s^2  most after  tail");
    for kmh in [60.0, 100.0, 150.0] {
        let mut bench = Bench::new(car, Source::Gamepad, kmh * KMH);
        let (mut before, mut most, mut tail) = (0.0, 0.0_f64, 0.0_f64);
        while bench.seconds() < START + 2.0 {
            let has_lifted = bench.seconds() > START;
            bench.raw.steering = moved(bench.raw.steering, 0.8);
            let pedal = if has_lifted { 0.0 } else { bench.holding(kmh * KMH) };
            bench.raw.throttle = moved(bench.raw.throttle, pedal);
            bench.step();
            let now = bench.look();
            if has_lifted {
                most = most.max(now.turning);
                tail = tail.max(now.tail.abs());
            } else {
                before = now.turning;
            }
        }
        report.line(&format!("{kmh:6.0}  {before:50.3}  {most:10.3}  {tail:4.1}"));
        report.check(!bench.has_fault && most > 1.03 * before, &format!("{kmh:.0} km/h: the nose turns in when the driver lifts"));
        report.check(tail < 10.0, &format!("{kmh:.0} km/h: lifting doesn't bring the tail round"));
    }
}

/// Both pedals to the floor, or a key held.
pub fn brake(car: &Car, report: &mut Report) {
    report.title("brake: 100 km/h to rest");
    report.line("  source and pedal  distance m  time s  pedal after 0.1 s  0.3 s    end  front slip ratio  rear");
    let mut distances = [0.0; 3];
    // The trigger just below where the front wheels lock is what a good driver does.
    for (i, (source, pedal)) in
        [(Source::Gamepad, 0.68), (Source::Keyboard, 1.0), (Source::Gamepad, 1.0)].into_iter().enumerate()
    {
        let mut bench = Bench::new(car, source, 100.0 * KMH);
        let (mut front, mut rear, mut early, mut later) = (0.0_f64, 0.0_f64, 0.0, 0.0);
        while bench.look().speed > 0.1 && bench.seconds() < 10.0 {
            bench.raw.brake = if source == Source::Gamepad { moved(bench.raw.brake, pedal) } else { pedal };
            bench.step();
            let now = bench.look();
            // Slip means little at a walking pace.
            if now.speed > 3.0 {
                front = front.min(now.front_drag);
                rear = rear.min(now.rear_drag);
            }
            if bench.ticks == 100 {
                early = bench.control.brake;
            }
            if bench.ticks == 300 {
                later = bench.control.brake;
            }
        }
        distances[i] = bench.look().x;
        report.line(&format!(
            "  {} {pedal:5.2}  {:12.1}  {:6.2}  {early:17.2}  {later:5.2}  {:5.2}  {front:16.2}  {rear:4.2}",
            name_of(source), distances[i], bench.seconds(), bench.control.brake,
        ));
        if source == Source::Keyboard {
            report.check(!bench.has_fault && front > -0.15 && rear > -0.15, "a key doesn't lock a wheel");
        }
    }
    report.check(distances[1] < 1.15 * distances[0], "a key needs at most 15% more road than a good trigger");
    report.check(distances[1] < distances[2], "a key stops the car sooner than locked wheels");
}

/// The whole stick or key to the left, to the right, and then hands off. Cars without stability control are known to
/// spin at that.
pub fn swerve(car: &Car, report: &mut Report) {
    /// How long each side is held, in s.
    const HELD: f64 = 0.6;
    report.title("swerve: the whole stick or key to the left and then to the right, 0.6 s each, then hands off");
    report.line("  km/h  source    wheels deg  front slip  rear slip  tail  tail 2 s after");
    for kmh in [60.0, 80.0, 100.0, 130.0, 150.0] {
        for source in SOURCES {
            let mut bench = Bench::new(car, source, kmh * KMH);
            let (mut wheels, mut front, mut rear, mut tail) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
            while bench.seconds() < 2.0 * HELD + 2.0 {
                let hand = if bench.seconds() < HELD {
                    1.0
                } else if bench.seconds() < 2.0 * HELD {
                    -1.0
                } else {
                    0.0
                };
                bench.raw.steering = if source == Source::Gamepad { moved(bench.raw.steering, hand) } else { hand };
                bench.raw.throttle = bench.holding(kmh * KMH);
                bench.step();
                let now = bench.look();
                wheels = wheels.max(now.steering.abs());
                front = front.max(now.front_slip.abs());
                rear = rear.max(now.rear_slip.abs());
                tail = tail.max(now.tail.abs());
            }
            let end = bench.look().tail.abs();
            report.line(&format!(
                "{kmh:6.0}  {}  {wheels:10.1}  {front:10.1}  {rear:9.1}  {tail:4.1}  {end:14.2}",
                name_of(source),
            ));
            let calms = !bench.has_fault && tail < 15.0 && end < 0.5 && bench.look().steering == 0.0;
            report.check(calms, &format!("{kmh:.0} km/h {}: the car comes back by itself", name_of(source)));
        }
    }
}

struct Feel {
    name: &'static str,
    road: TestRoad,
    kmh: f64,
    gear: usize,
    stick: f64,
    /// `None` holds the speed.
    throttle: Option<f64>,
    brake: f64,
    /// What each motor's greatest strength has to be within.
    low: (f64, f64),
    high: (f64, f64),
}

/// Whether full throttle in this gear brings the tail out, as `rumble` has it. A calm car with long ratios only slides in
/// first gear.
fn slides_on_power(car: &Car, gear: usize) -> bool {
    let mut bench = Bench::on(car, TestRoad::FLAT, Source::Gamepad, in_this_weather(car, 45.0) * KMH, gear);
    while bench.seconds() < 2.5 {
        bench.raw.steering = moved(bench.raw.steering, 0.8);
        bench.raw.throttle = moved(bench.raw.throttle, 1.0);
        bench.step();
        if bench.look().tail > SEEN {
            return true;
        }
    }
    false
}

/// The strengths of the motors, each time with the hands held still. A wall isn't here, since the tests make one up.
pub fn rumble(car: &Car, report: &mut Report) {
    const SILENT: (f64, f64) = (0.0, 0.0);
    report.title("rumble: with the hands held still, sampled like the game does it, every 0.05 s");
    report.line("  what                       km/h  stick  low motor: most  mean  changes/s   high motor: most  mean");
    let is_front = car.powertrain.is_front_driven;
    let flat = TestRoad::FLAT;
    // The left wheels run at 0.75 m.
    let beside = |surface, height| TestRoad::beside(0.3, height, surface);
    let ribbed = TestRoad { ribs: 0.008, ..beside(KERB, 0.0) };
    // Below the limiter in second gear, but close enough to come to it.
    let geared = car.powertrain.gear_ratios[1] * car.powertrain.final_ratio;
    let nearly = 0.9 * car.powertrain.speed_limit / geared * car.chassis.rear.tyre_radius / KMH;
    let row = |name, kmh, stick, brake, low, high| {
        Feel { name, road: flat, kmh, gear: 4, stick, throttle: None, brake, low, high }
    };
    let slide_gear = if is_front || slides_on_power(car, 2) { 2 } else { 1 };
    let rows = [
        row("straight on            ", 50.0, 0.0, 0.0, SILENT, SILENT),
        Feel { gear: 6, ..row("straight on, fast      ", 200.0, 0.0, 0.0, SILENT, SILENT) },
        row("a quick bend           ", 100.0, 0.5, 0.0, SILENT, SILENT),
        row("hard, 85% of the grip  ", 100.0, 0.7, 0.0, SILENT, SILENT),
        row("good braking           ", 100.0, 0.0, pedal(car, 0.8, 100.0 * KMH), SILENT, SILENT),
        row("front at its limit     ", 100.0, 0.9, 0.0, SILENT, (0.02, 0.2)),
        row("front far beyond it    ", 100.0, 1.0, 0.0, SILENT, (0.2, 0.35)),
        row("wheels locked          ", 100.0, 0.0, 1.0, (0.7, 0.95), (0.3, 0.4)),
        // Driven front wheels spin and run wide, and the tail stays.
        Feel { gear: slide_gear, throttle: Some(1.0), ..row("power slide            ", in_this_weather(car, 45.0), 0.8, 0.0, if is_front { SILENT } else { (0.8, 1.0) }, (0.2, 0.4)) },
        Feel { gear: 2, throttle: Some(1.0), ..row("at the limiter         ", nearly.max(85.0), 0.0, 0.0, SILENT, (0.05, 0.12)) },
        Feel { road: beside(KERB, 0.0), ..row("left on a smooth kerb  ", 60.0, 0.0, 0.0, (0.1, 0.17), (0.03, 0.09)) },
        Feel { road: ribbed, ..row("left wheels on ribs    ", 60.0, 0.0, 0.0, (0.3, 0.5), (0.1, 0.25)) },
        Feel { road: ribbed, ..row("the same, faster       ", 130.0, 0.0, 0.0, (0.25, 0.5), (0.1, 0.25)) },
        Feel { road: beside(GRASS, 0.0), ..row("left wheels on grass   ", 80.0, 0.0, 0.0, (0.1, 0.3), (0.05, 0.2)) },
        Feel { road: TestRoad::of(GRASS), ..row("on grass               ", 80.0, 0.0, 0.0, (0.25, 0.35), (0.1, 0.2)) },
        Feel { road: TestRoad::of(GRAVEL), ..row("in gravel              ", 80.0, 0.0, 0.0, (0.5, 0.65), (0.3, 0.4)) },
    ];
    for Feel { name, road, kmh, gear, stick, throttle, brake, low, high } in rows {
        let mut bench = Bench::on(car, road, Source::Gamepad, kmh * KMH, gear);
        let (mut most_low, mut most_high, mut sum_low, mut sum_high) = (0.0_f64, 0.0_f64, 0.0, 0.0);
        let (mut samples, mut changes, mut before) = (0.0, 0.0, 0.0_f64);
        while bench.seconds() < 2.5 {
            bench.raw.steering = moved(bench.raw.steering, stick);
            let holding = if brake > 0.0 { 0.0 } else { bench.holding(kmh * KMH) };
            bench.raw.throttle = moved(bench.raw.throttle, throttle.unwrap_or(holding));
            bench.raw.brake = moved(bench.raw.brake, brake);
            bench.step();
            if bench.seconds() > 0.5 && bench.ticks % 50 == 0 {
                let (now_low, now_high) = bench.rumble();
                most_low = most_low.max(now_low);
                most_high = most_high.max(now_high);
                sum_low += now_low;
                sum_high += now_high;
                changes += if (now_low - before).abs() > 0.05 { 1.0 } else { 0.0 };
                before = now_low;
                samples += 1.0;
            }
        }
        report.line(&format!(
            "  {name}  {kmh:6.0}  {stick:5.1}  {most_low:15.2}  {:4.2}  {:9.1}  {most_high:17.2}  {:4.2}",
            sum_low / samples, changes / 2.0, sum_high / samples,
        ));
        let fits = most_low >= low.0 && most_low <= low.1 && most_high >= high.0 && most_high <= high.1;
        // That row goes by a place of the usual stick.
        let is_elsewhere = !is_usual_stick() && name.starts_with("front at its limit");
        report.check(fits || is_elsewhere, &format!("{}: the motors fit", name.trim_end()));
    }
}

/// The mouse, whose wheel stays where it was put.
pub fn mouse(car: &Car, report: &mut Report) {
    report.title("mouse: steady turning in m/s^2 and the road wheels in degrees, by how far the mouse is from straight ahead");
    report.line("  km/h   share 0.1    0.2    0.4    0.6    0.8    1.0");
    for kmh in SPEEDS {
        let (mut turns, mut angles) = (format!("{kmh:6.0}        "), String::from("              "));
        let mut before = 0.0;
        for tenth in [1, 2, 4, 6, 8, 10] {
            let share = 0.1 * tenth as f64;
            let mut bench = Bench::new(car, Source::Mouse, kmh * KMH);
            let mut mean = 0.0;
            while bench.seconds() < 5.0 {
                bench.raw.steering = moved(bench.raw.steering, share);
                bench.raw.throttle = if bench.control.throttle < bench.holding(kmh * KMH) { 1.0 } else { 0.0 };
                bench.step();
                if bench.seconds() > 4.0 {
                    mean += bench.look().turning * DT;
                }
            }
            turns.push_str(&format!("{mean:7.2}"));
            angles.push_str(&format!("{:7.1}", bench.look().steering));
            if tenth <= 6 {
                report.check(mean > before, &format!("{kmh:.0} km/h: the mouse turns more at {share:.1}"));
            }
            before = mean;
        }
        report.line(&turns);
        report.line(&angles);
    }
}
