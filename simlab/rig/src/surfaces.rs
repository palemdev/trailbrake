//! The tyres on kerbs, grass and gravel, and the car on them.

use crate::bench::{DEGREE, LOAD, SPEED, greatest, on, settled, slipping, tangent};
use crate::chart::{Chart, Series, Stroke};
use crate::drive::{Run, rolling, speed};
use crate::report::Report;
use math::UP;
use sim::Car;
use tb_types::{ControlInput, Plane, Surface, SurfaceKind};

/// What the numbers of a track should be, with what they rest on:
/// - A kerb is painted concrete, which has a little less grip than asphalt in the dry.
/// - Grass: tyres that slide on dry grass have 0.36 to 0.38 (Cenek and others, Frictional characteristics of roadside
///   grass types), and a field has a rolling resistance of 0.1 when soft and 0.05 when firm.
/// - Gravel: a gravel road peaks at 0.60 and slides at 0.55 (Wong), and an escape bed slows a coasting car by 0.205 to
///   0.294 g and a braked one by 0.77 to 0.82 g (Ambroz and others, Sustainability 2020, 12, 1761).
pub const KERB: Surface = Surface { kind: SurfaceKind::Kerb, grip: 0.95, rolling_resistance: 0.0, water: 0.0 };
pub const GRASS: Surface = Surface { kind: SurfaceKind::Grass, grip: 0.4, rolling_resistance: 0.06, water: 0.0 };
pub const GRAVEL: Surface = Surface { kind: SurfaceKind::Gravel, grip: 0.6, rolling_resistance: 0.23, water: 0.0 };

const GROUNDS: [(&str, Surface); 4] =
    [("asphalt", Surface::ASPHALT), ("kerb", KERB), ("grass", GRASS), ("gravel", GRAVEL)];

pub fn run(car: &Car, report: &mut Report) {
    curves(car, report);
    report.title("ground: the car leaves the road at 25 m/s, in neutral");
    let mut coasting = Vec::new();
    let mut braking = Vec::new();
    for (i, (name, surface)) in GROUNDS.into_iter().enumerate() {
        let (coast, line) = slow_down(car, surface, 0.0, Series::new(name, Stroke::Line(i)), report);
        coasting.push(line);
        let (brake, line) = slow_down(car, surface, 1.0, Series::new(name, Stroke::Line(i)), report);
        braking.push(line);
        // In g, the lowest and the highest that has been measured on such ground, or that follows from the tyres.
        let (rolls, locks) = match surface.kind {
            SurfaceKind::Gravel => ((0.205, 0.294), (0.77, 0.82)),
            SurfaceKind::Grass => ((0.06, 0.12), (0.34, 0.42)),
            _ => ((0.013, 0.05), (0.70, 0.95)),
        };
        report.within(&format!("{name}: rolling"), coast, rolls.0, rolls.1, "g");
        report.within(&format!("{name}: wheels locked"), brake, locks.0, locks.1, "g");
    }
    let title = "Only gravel stops a car that rolls into it";
    report.plot(&Chart::new("ground_rolling", title, "time, s", "speed, m/s", coasting));
    let title = "With locked wheels, gravel stops the car as asphalt does, and grass takes twice as far";
    report.plot(&Chart::new("ground_locked", title, "time, s", "speed, m/s", braking));
    crawl_out(car, report);
}

fn curves(car: &Car, report: &mut Report) {
    report.title("ground: the front tyre on it");
    let tyre = &car.front_tyre;
    let push = |surface: &Surface, slip: f64| settled(&on(tyre, surface), &slipping(SPEED, slip, 0.0)).forward / LOAD;
    let turn = |surface: &Surface, angle: f64| {
        settled(&on(tyre, surface), &slipping(SPEED, 0.0, tangent(angle))).left / LOAD
    };
    let (mut forward, mut left) = (Vec::new(), Vec::new());
    let mut peaks = Vec::new();
    for (i, (name, surface)) in GROUNDS.into_iter().enumerate() {
        let (mut a, mut b) = (Series::new(name, Stroke::Line(i)), Series::new(name, Stroke::Line(i)));
        for j in 0..201 {
            let share = -1.0 + 0.01 * j as f64;
            a.add(share, push(&surface, share));
            b.add(45.0 * share, turn(&surface, 45.0 * share));
        }
        forward.push(a);
        left.push(b);
        let (slip, _) = greatest(200, 0.005, |slip| push(&surface, slip));
        let (angle, _) = greatest(180, 0.25, |angle| turn(&surface, angle));
        report.note(&format!("{name}: most force at a slip ratio of {slip:.3}, and at {angle:.1} degrees"));
        peaks.push((slip, angle));
    }
    // Asphalt's are at the grip over the stiffness, and a kerb has only less grip.
    report.near("kerb: slip of the peak", peaks[1].0 / peaks[0].0, 0.95, 5.0, "of asphalt's");
    report.within("grass: slip of the peak", peaks[2].0 / peaks[0].0, 1.0, 2.0, "of asphalt's");
    // Tavernini and others (2013) have it at 0.4 to 0.7 for gravel, on a firmer bed.
    report.within("gravel: slip ratio of the peak", peaks[3].0, 0.3, 0.7, "");
    // Beyond the tyre's own peak, the wedge of stones still adds to the force.
    let loose = on(tyre, &GRAVEL);
    let own = elementary::atan(loose.peak_slips(&loose.peak(), LOAD).1) / DEGREE;
    report.within("gravel: slip angle of the tyre's own peak", own, 15.0, 40.0, "degrees");
    let title = "Loose ground takes more slip for its peak; a spinning wheel loses what it digs";
    report.plot(&Chart::new("ground_forward", title, "slip ratio", "force / load", forward));
    let title = "Sideways, gravel pushes back more the farther the car slides across";
    report.plot(&Chart::new("ground_left", title, "slip angle, degrees", "force / load", left));
}

/// The mean deceleration in g from 20 to 10 m/s, and the speed over time.
fn slow_down(car: &Car, surface: Surface, brake: f64, mut line: Series, report: &mut Report) -> (f64, Series) {
    let mut run = Run::new(car, Plane { normal: UP, surface }, rolling(car, 25.0, 0));
    let input = ControlInput { brake, ..ControlInput::NONE };
    let shown_for = if brake > 0.0 { 8.0 } else { 20.0 };
    let (mut from, mut to) = (0.0, 0.0);
    while run.seconds() < 60.0 && run.step(&input) {
        let speed = speed(&run.state);
        if speed > 20.0 {
            from = run.seconds();
        }
        if speed > 10.0 {
            to = run.seconds();
        }
        if run.steps() % 50 == 0 && run.seconds() < shown_for {
            line.add(run.seconds(), speed);
        }
    }
    run.check_fault(report);
    if brake > 0.0 || surface.rolling_resistance > 0.03 {
        report.at_most("speed after 60 s", speed(&run.state).abs(), 1e-3, "m/s");
    }
    (math::divide_or(10.0 / 9.81, to - from, 0.0), line)
}

/// A car that has stopped in the gravel gets out, slowly.
fn crawl_out(car: &Car, report: &mut Report) {
    report.title("ground: full throttle from rest");
    for (name, surface, low, high) in [("grass", GRASS, 4.0, 12.0), ("gravel", GRAVEL, 0.5, 6.0)] {
        let mut run = Run::new(car, Plane { normal: UP, surface }, sim::initial(car));
        while run.seconds() < 5.0 && run.step(&ControlInput { throttle: 1.0, ..ControlInput::NONE }) {}
        run.check_fault(report);
        report.within(&format!("{name}: speed after 5 s"), speed(&run.state), low, high, "m/s");
    }
}
