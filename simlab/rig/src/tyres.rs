//! Sweeps of the tyres in the dry, next to published ones.

use crate::bench::{DEGREE, LOAD, RADIUS, SPEED, UNSTRESSED, greatest, settled, slipping, tangent};
use crate::chart::{Chart, Series, Stroke};
use crate::published::{BOOK, Fit, TNO};
use crate::report::{Report, shown};
use sim::Car;
use tb_types::DT;
use tyre::{MagicFormula, TyreInput, TyreModel, TyreState};

const FRONT: usize = 0;
const REAR: usize = 1;
const BOOK_COLOUR: usize = 2;
const TNO_COLOUR: usize = 3;

pub fn run(car: &Car, report: &mut Report) {
    let tyres = [("front", &car.front_tyre), ("rear", &car.rear_tyre)];
    for (name, tyre) in tyres {
        report.title(&format!("tyre: {name}, {} N, {} m/s", shown(LOAD), shown(SPEED)));
        forward(tyre, report);
        left(tyre, report);
        trail(tyre, report);
        signs(tyre, report);
        with_load(tyre, report);
        together(tyre, report);
        lean(tyre, report);
        relaxation(tyre, report);
        slow(tyre, report);
    }
    plots(car, report);
    against_published(car, report);
    conditions(car, report);
}

/// Heat, cold and wear take grip, and leave the rest of the tyre alone.
fn conditions(car: &Car, report: &mut Report) {
    report.title("tyre: front, cold, hot and worn");
    let warm = &car.front_tyre;
    for tyres in ["warm", "cold", "hot", "worn"] {
        let Some(fitted) = garage::fitted(car, tyres) else {
            report.holds(tyres, false, "no such tyres");
            continue;
        };
        let share = car.rubber.grip_of(&fitted.new_tyres()[FRONT]);
        report.within(&format!("{tyres}: share of the grip"), share, 0.8, 1.0, "");
        let tyre = warm.with_grip(share, 0.0);
        let (_, forward) = greatest(400, 0.001, |slip| push(&tyre, slip, LOAD));
        let (_, left) = greatest(250, 0.1, |degrees| turn(&tyre, tangent(degrees), LOAD));
        report.near(&format!("{tyres}: peak friction forward"), forward, share * warm.grip_forward, 0.1, "");
        report.near(&format!("{tyres}: peak friction sideways"), left, share * warm.grip_left, 0.1, "");
        report.near(&format!("{tyres}: stiffness forward"), push(&tyre, 0.001, LOAD) / 0.001, warm.stiffness_forward, 0.5, "");
        report.near(&format!("{tyres}: stiffness sideways"), turn(&tyre, 0.001, LOAD) / 0.001, warm.stiffness_left, 0.5, "");
        relaxation(&tyre, report);
    }
}

/// The force over the load.
fn push(tyre: &MagicFormula, slip_ratio: f64, load: f64) -> f64 {
    settled(tyre, &TyreInput { load, ..slipping(SPEED, slip_ratio, 0.0) }).forward / load
}

fn turn(tyre: &MagicFormula, slip_tangent: f64, load: f64) -> f64 {
    settled(tyre, &TyreInput { load, ..slipping(SPEED, 0.0, slip_tangent) }).left / load
}

/// Bounds are the two published tyres' values with some room: 0.135 to 0.158, 0.67 to 0.72 at full slide.
fn forward(tyre: &MagicFormula, report: &mut Report) {
    let (at, most) = greatest(400, 0.001, |slip| push(tyre, slip, LOAD));
    report.near("forward: peak friction", most, tyre.grip_forward, 0.1, "");
    report.within("forward: slip ratio of the peak", at, 0.10, 0.17, "");
    report.within("forward: left at a slip of 1", push(tyre, 1.0, LOAD) / most, 0.62, 0.80, "of the peak");
    let slope = push(tyre, 0.001, LOAD) / 0.001;
    report.near("forward: stiffness over load", slope, tyre.stiffness_forward, 0.5, "");
}

/// The published ones have their peaks at 8 and 14.5 degrees, and lose 3 to 11% until the wheel stands across.
fn left(tyre: &MagicFormula, report: &mut Report) {
    let (at, most) = greatest(250, 0.1, |degrees| turn(tyre, tangent(degrees), LOAD));
    report.near("sideways: peak friction", most, tyre.grip_left, 0.1, "");
    report.within("sideways: slip angle of the peak", at, 7.0, 15.0, "degrees");
    report.within("sideways: left at 45 degrees", turn(tyre, 1.0, LOAD) / most, 0.85, 0.98, "of the peak");
    let slope = turn(tyre, 0.001, LOAD) / 0.001;
    report.near("sideways: stiffness over load", slope, tyre.stiffness_left, 0.5, "");
}

/// The published tyres lose their trail at 7.2 and 14.4 degrees, near the peaks of their side forces.
fn trail(tyre: &MagicFormula, report: &mut Report) {
    let trail = |degrees: f64| {
        let out = settled(tyre, &slipping(SPEED, 0.0, tangent(degrees)));
        -out.aligning / out.left
    };
    let (_, peak) = tyre.peak_slips(&tyre.peak(), LOAD);
    report.near("trail without slip", trail(0.05), tyre.trail, 1.0, "m");
    let left = trail(elementary::atan(peak) / DEGREE) / tyre.trail;
    report.at_most("trail at the peak of the side force", left, 0.2, "of that");
    let mut end = 0.0;
    while end < 40.0 && trail(end + 0.1) > 0.0 {
        end += 0.1;
    }
    report.within("the trail ends at", end, 7.2, 14.4, "degrees");
    let (at, _) = greatest(200, 0.1, |degrees| trail(degrees.max(0.1)) * turn(tyre, tangent(degrees), LOAD));
    report.within("most aligning moment at", at, 2.5, 5.0, "degrees");
}

fn signs(tyre: &MagicFormula, report: &mut Report) {
    let mut worst = 0.0f64;
    for i in 0..21 {
        for j in 0..21 {
            let (ratio, side) = (0.05 * i as f64, 0.05 * j as f64);
            let a = settled(tyre, &slipping(SPEED, ratio, side));
            let b = settled(tyre, &slipping(SPEED, ratio, -side));
            let c = settled(tyre, &slipping(SPEED, -ratio, side));
            worst = worst.max((a.left + b.left).abs()).max((a.aligning + b.aligning).abs());
            worst = worst.max((a.forward - b.forward).abs()).max((a.forward + c.forward).abs());
        }
    }
    report.at_most("difference between mirrored slips", worst, 1e-6, "N");
}

fn with_load(tyre: &MagicFormula, report: &mut Report) {
    let peak = |load: f64| greatest(60, 0.005, |slip| push(tyre, slip, load)).1;
    let expected = 1.0 - tyre.load_sensitivity * LOAD / tyre.nominal_load;
    report.near("friction at twice the load", peak(2.0 * LOAD) / peak(LOAD), expected, 0.5, "of that at one");
    let mut before = 0.0;
    let mut always_more = true;
    for i in 1..33 {
        let load = 250.0 * i as f64;
        let force = peak(load) * load;
        always_more = always_more && force > before;
        before = force;
    }
    report.holds("more load gives more force", always_more, "up to 8000 N");
}

/// Both slips at once, from full braking to full drive.
fn together(tyre: &MagicFormula, report: &mut Report) {
    let mut most = 0.0f64;
    let mut least_edge = f64::MAX;
    for i in 0..41 {
        for j in 0..41 {
            let (ratio, side) = (-1.0 + 0.05 * i as f64, -1.0 + 0.05 * j as f64);
            let out = settled(tyre, &slipping(SPEED, ratio, side));
            let (x, y) = (out.forward / (tyre.grip_forward * LOAD), out.left / (tyre.grip_left * LOAD));
            let share = (x * x + y * y).sqrt();
            most = most.max(share);
            if ratio.abs().max(side.abs()) > 0.12 {
                least_edge = least_edge.min(share);
            }
        }
    }
    report.within("greatest force, both slips together", most, 0.98, 1.0 + 1e-9, "of the ellipse");
    report.at_most("least of it beyond the peak", 0.6 - least_edge, 0.0, "below 0.6");
    let free = turn(tyre, tangent(5.0), LOAD);
    let braked = settled(tyre, &slipping(SPEED, -1.0, tangent(5.0))).left / LOAD;
    report.at_most("side force of a locked wheel at 5 degrees", braked / free, 0.1, "of a rolling one's");
}

fn lean(tyre: &MagicFormula, report: &mut Report) {
    let leaning = TyreInput { camber: 2.0 * DEGREE, ..slipping(SPEED, 0.0, 0.0) };
    let force = settled(tyre, &leaning).left;
    report.near("side force of 2 degrees of camber", force, tyre.camber_thrust * 2.0 * DEGREE * LOAD, 2.0, "N");
}

/// The distance over which a small slip gets to 1 - 1/e of its force.
fn relaxation(tyre: &MagicFormula, report: &mut Report) {
    for speed in [8.0, 40.0] {
        let mut lengths = [0.0; 2];
        for (i, (ratio, side)) in [(0.005, 0.0), (0.0, 0.005)].into_iter().enumerate() {
            let input = TyreInput { dt: 0.0001, ..slipping(speed, ratio, side) };
            let goal = settled(tyre, &slipping(speed, ratio, side));
            let goal = 0.6321 * (goal.forward + goal.left);
            let mut state = UNSTRESSED;
            let mut steps = 0;
            while steps < 100_000 {
                let out = tyre.step(&mut state, &input);
                steps += 1;
                if out.forward + out.left >= goal {
                    break;
                }
            }
            lengths[i] = steps as f64 * 0.0001 * speed;
        }
        let at = format!("at {speed} m/s");
        report.near(&format!("relaxation length forward {at}"), lengths[0], tyre.relaxation_forward, 3.0, "m");
        report.near(&format!("relaxation length sideways {at}"), lengths[1], tyre.relaxation_left, 3.0, "m");
    }
}

/// A quarter of the car on a wheel that the brake holds still.
struct Block {
    tyre: TyreState,
    speed: f64,
    place: f64,
    force: f64,
}

impl Block {
    fn new(speed: f64) -> Block {
        Block { tyre: UNSTRESSED, speed, place: 0.0, force: 0.0 }
    }

    /// `pull` is in N.
    fn step(&mut self, tyre: &MagicFormula, pull: f64) {
        let input = TyreInput { forward: self.speed, spin: 0.0, ..slipping(0.0, 0.0, 0.0) };
        self.force = tyre.step(&mut self.tyre, &input).forward;
        self.speed += DT * (self.force + pull) * 9.81 / LOAD;
        self.place += DT * self.speed;
    }
}

fn slow(tyre: &MagicFormula, report: &mut Report) {
    // From 3 m/s to rest.
    let mut block = Block::new(3.0);
    let (mut back, mut farthest) = (0.0f64, 0.0f64);
    for _ in 0..4_000 {
        block.step(tyre, 0.0);
        back = back.min(block.speed);
        farthest = farthest.max(block.place);
    }
    report.at_most("locked wheel's swing back after its halt", farthest - block.place, 0.03, "m");
    report.at_most("its fastest", -back, 0.5, "m/s");
    report.at_most("speed 3 s later", block.speed.abs(), 1e-6, "m/s");
    // Half of the grip pulls at it for a minute.
    let mut block = Block::new(0.0);
    for _ in 0..5_000 {
        block.step(tyre, 0.5 * LOAD);
    }
    let held = block.place;
    for _ in 0..60_000 {
        block.step(tyre, 0.5 * LOAD);
    }
    report.at_most("creep in 60 s against half the grip", (block.place - held).abs(), 1e-6, "m");

    // A swing of the wheel's spin and of the hub through zero, both ways.
    let mut state = UNSTRESSED;
    let mut before = tyre.step(&mut state, &slipping(0.0, 0.0, 0.0));
    let mut jump = 0.0f64;
    for i in 0..40_000 {
        let time = i as f64 * DT;
        let sway = elementary::sin(time);
        let input = TyreInput {
            forward: 1.5 * sway,
            left: 0.4 * elementary::sin(1.7 * time),
            spin: 2.0 * elementary::sin(1.3 * time) / RADIUS,
            ..slipping(0.0, 0.0, 0.0)
        };
        let out = tyre.step(&mut state, &input);
        jump = jump.max((out.forward - before.forward).abs()).max((out.left - before.left).abs());
        before = out;
    }
    // The spring of 24 * 2500 / 0.15 = 400 N/mm, at up to 3.5 mm in a step.
    report.at_most("greatest change of force in 1 ms near rest", jump / LOAD, 0.2, "of the load");
}

fn curve(name: &str, stroke: Stroke, range: (f64, f64), count: i32, value: impl Fn(f64) -> f64) -> Series {
    let mut series = Series::new(name, stroke);
    for i in 0..count + 1 {
        let x = range.0 + (range.1 - range.0) * i as f64 / count as f64;
        series.add(x, value(x));
    }
    series
}

fn plots(car: &Car, report: &mut Report) {
    let (front, rear) = (&car.front_tyre, &car.rear_tyre);
    let all = |ours: &dyn Fn(&MagicFormula, f64) -> f64, theirs: &dyn Fn(&Fit, f64) -> f64, range: (f64, f64)| {
        vec![
            curve("roadster, front", Stroke::Line(FRONT), range, 200, |x| ours(front, x)),
            curve("roadster, rear", Stroke::Line(REAR), range, 200, |x| ours(rear, x)),
            curve(BOOK.name, Stroke::Dashed(BOOK_COLOUR), range, 200, |x| theirs(&BOOK, x)),
            curve(TNO.name, Stroke::Dashed(TNO_COLOUR), range, 200, |x| theirs(&TNO, x)),
        ]
    };
    let forward = all(&|tyre, slip| push(tyre, slip, LOAD), &|fit, slip| fit.forward(slip, LOAD), (-1.0, 1.0));
    let title = "Forward force at 2500 N: our peak comes a little early";
    report.plot(&Chart::new("tyre_forward", title, "slip ratio", "force / load", forward));
    let left = all(
        &|tyre, angle| turn(tyre, tangent(angle), LOAD),
        &|fit, angle| fit.left(tangent(angle), LOAD),
        (-30.0, 30.0),
    );
    let title = "Side force at 2500 N: our tyres hold a little more than the published ones";
    report.plot(&Chart::new("tyre_left", title, "slip angle, degrees", "force / load", left));
    let moment = all(
        &|tyre, angle| -settled(tyre, &slipping(SPEED, 0.0, tangent(angle))).aligning,
        &|fit, angle| LOAD * fit.left(tangent(angle), LOAD) * fit.trail(tangent(angle), LOAD),
        (0.0, 25.0),
    );
    let title = "Aligning moment at 2500 N ends between the published tyres' angles, but starts higher";
    report.plot(&Chart::new("tyre_aligning", title, "slip angle, degrees", "aligning moment, N m", moment));

    let range = (500.0, 7000.0);
    let friction = |tyre: &MagicFormula, load: f64| greatest(60, 0.005, |slip| push(tyre, slip, load)).1;
    let theirs = |fit: &Fit, load: f64| greatest(60, 0.005, |slip| fit.forward(slip, load)).1;
    let sensitivity = vec![
        curve("roadster, front", Stroke::Line(FRONT), range, 26, |load| friction(front, load)),
        curve("roadster, rear", Stroke::Line(REAR), range, 26, |load| friction(rear, load)),
        curve(BOOK.name, Stroke::Dashed(BOOK_COLOUR), range, 26, |load| theirs(&BOOK, load)),
        curve(TNO.name, Stroke::Dashed(TNO_COLOUR), range, 26, |load| theirs(&TNO, load)),
    ];
    let title = "Peak friction forward falls with load";
    report.plot(&Chart::new("tyre_load", title, "load, N", "peak friction", sensitivity));

    let mut ellipse = Vec::new();
    for (i, angle) in [2.0, 5.0, 10.0].into_iter().enumerate() {
        let mut series = Series::new(&format!("{angle} degrees"), Stroke::Line(i));
        for j in 0..401 {
            // Closer together around 0, where the forces change fastest.
            let share = -1.0 + j as f64 / 200.0;
            let out = settled(front, &slipping(SPEED, share * share * share, tangent(angle)));
            series.add(out.forward / LOAD, out.left / LOAD);
        }
        ellipse.push(series);
    }
    let mut edge = Series::new("friction ellipse", Stroke::Rule);
    for i in 0..101 {
        let (sin, cos) = elementary::sin_cos(std::f64::consts::PI * i as f64 / 100.0);
        edge.add(front.grip_forward * cos, front.grip_left * sin);
    }
    ellipse.push(edge);
    let title = "Front tyre from locked to spinning, at three slip angles";
    report.plot(&Chart::new("tyre_ellipse", title, "forward force / load", "side force / load", ellipse));

    let mut leaning = Vec::new();
    for (i, camber) in [-4.0, 0.0, 4.0].into_iter().enumerate() {
        leaning.push(curve(&format!("camber {camber} degrees"), Stroke::Line(i), (-12.0, 12.0), 120, |angle| {
            let input = TyreInput { camber: camber * DEGREE, ..slipping(SPEED, 0.0, tangent(angle)) };
            settled(front, &input).left / LOAD
        }));
    }
    let title = "Camber moves the front tyre's side force, and doesn't add to its peak";
    report.plot(&Chart::new("tyre_camber", title, "slip angle, degrees", "side force / load", leaning));

    report.plot(&building_up(front));
    report.plot(&stopping(front));
}

/// Force over distance after a sudden slip.
fn building_up(tyre: &MagicFormula) -> Chart {
    let mut series = Vec::new();
    for (i, (name, ratio, side)) in [("forward", 0.01, 0.0), ("sideways", 0.0, 0.01)].into_iter().enumerate() {
        for (speed, stroke) in [(8.0, Stroke::Line(i)), (40.0, Stroke::Dashed(i))] {
            let end = settled(tyre, &slipping(speed, ratio, side));
            let input = TyreInput { dt: 0.0001, ..slipping(speed, ratio, side) };
            let mut line = Series::new(&format!("{name}, {speed} m/s"), stroke);
            let mut state = UNSTRESSED;
            line.add(0.0, 0.0);
            let count = (2.0 / speed / 0.0001) as i32;
            for step in 1..count + 1 {
                let out = tyre.step(&mut state, &input);
                if step % (count / 100).max(1) == 0 {
                    line.add(step as f64 * 0.0001 * speed, (out.forward + out.left) / (end.forward + end.left));
                }
            }
            series.push(line);
        }
    }
    let title = "Force builds up over a distance, whatever the speed";
    Chart::new("tyre_relaxation", title, "distance after a small slip, m", "share of the steady force", series)
}

/// A locked wheel from 3 m/s to rest.
fn stopping(tyre: &MagicFormula) -> Chart {
    let mut block = Block::new(3.0);
    let mut speed = Series::new("speed, m/s", Stroke::Line(0));
    let mut force = Series::new("force / load", Stroke::Line(1));
    for step in 0..800 {
        block.step(tyre, 0.0);
        if step % 2 == 0 {
            speed.add(step as f64 * DT, block.speed);
            force.add(step as f64 * DT, block.force / LOAD);
        }
    }
    let title = "A locked wheel slides to rest and stays there";
    Chart::new("tyre_stop", title, "time, s", "speed in m/s, or force / load", vec![speed, force])
}

/// Checks only that our numbers are near those of real tyres. The notes are for whoever tunes the car's data.
fn against_published(car: &Car, report: &mut Report) {
    report.title("tyre: against published 205/60 R15 tyres at 2500 N");
    let lines = [("roadster, front", &car.front_tyre), ("roadster, rear", &car.rear_tyre)];
    let mut rows = Vec::new();
    for (name, tyre) in lines {
        let out = settled(tyre, &slipping(SPEED, 0.0, 0.001));
        rows.push(row(name, |x| push(tyre, x, LOAD), |x| turn(tyre, x, LOAD), -out.aligning / out.left));
    }
    for fit in [&BOOK, &TNO] {
        rows.push(row(fit.name, |x| fit.forward(x, LOAD), |x| fit.left(x, LOAD), fit.trail(0.0, LOAD)));
    }
    report.note("tyre               forward: peak  at slip  stiffness | sideways: peak  at angle  stiffness | trail");
    for row in &rows {
        report.note(&row.text());
    }
    let heavy = |fit: &Fit| fit.stiffness_left(2.0 * LOAD) / fit.stiffness_left(LOAD);
    let (book, tno) = (shown(heavy(&BOOK)), shown(heavy(&TNO)));
    report.note(&format!("cornering stiffness at twice the load: ours x 2, Pacejka x {book}, TNO x {tno}"));
    for ours in &rows[..2] {
        // Between the lower and the higher published value, with a quarter more room to each side.
        for i in 0..ROW_NAMES.len() {
            let (a, b) = (rows[2].values[i], rows[3].values[i]);
            let name = format!("{}: {}", ours.name, ROW_NAMES[i]);
            report.within(&name, ours.values[i], 0.75 * a.min(b), 1.25 * a.max(b), "");
        }
    }
}

const ROW_NAMES: [&str; 6] = ["peak friction forward", "its slip", "stiffness forward", "peak friction sideways", "its angle", "stiffness sideways"];

struct Row {
    name: String,
    /// In the order of `ROW_NAMES`, and then the trail.
    values: [f64; 7],
}

impl Row {
    fn text(&self) -> String {
        let v = &self.values;
        format!(
            "{:<18} {:>14.3} {:>8.3} {:>10.1} | {:>14.3} {:>8.1} {:>10.1} | {:.4} m",
            self.name, v[0], v[1], v[2], v[3], v[4], v[5], v[6]
        )
    }
}

fn row(name: &str, forward: impl Fn(f64) -> f64, left: impl Fn(f64) -> f64, trail: f64) -> Row {
    let (slip, most) = greatest(400, 0.001, |x| forward(x));
    let (angle, most_left) = greatest(250, 0.1, |x| left(tangent(x)));
    let values = [most, slip, forward(0.001) / 0.001, most_left, angle, left(0.001) / 0.001, trail];
    Row { name: name.to_string(), values }
}
