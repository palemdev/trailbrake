use super::*;

mod rubber;
mod water;

const RADIUS: f64 = 0.3;
const LOAD: f64 = 2500.0;
const REST: TyreState = TyreState { slip_ratio: 0.0, slip_tangent: 0.0 };

fn tyre() -> MagicFormula {
    MagicFormula {
        grip_forward: 1.2,
        grip_left: 1.15,
        load_sensitivity: 0.08,
        nominal_load: 2500.0,
        stiffness_forward: 24.0,
        stiffness_left: 20.0,
        shape_forward: 1.55,
        shape_left: 1.4,
        curvature_forward: 0.0,
        curvature_left: -0.2,
        camber_thrust: 1.0,
        trail: 0.03,
        relaxation_forward: 0.25,
        relaxation_left: 0.4,
        rolling_resistance: 0.012,
    }
}

fn rolling(speed: f64, slip_ratio: f64, slip_tangent: f64) -> TyreInput {
    TyreInput {
        load: LOAD,
        forward: speed,
        left: -slip_tangent * speed.abs(),
        spin: (speed + slip_ratio * speed.abs()) / RADIUS,
        radius: RADIUS,
        camber: 0.0,
        dt: 0.001,
    }
}

/// The force once the slip has caught up.
fn settled<T: TyreModel>(tyre: &T, input: &TyreInput) -> TyreOutput {
    let mut state = REST;
    for _ in 0..2000 {
        tyre.step(&mut state, input);
    }
    tyre.step(&mut state, input)
}

fn near(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

#[test]
fn parameters_are_checked() {
    assert!(tyre().is_valid());
    assert!(!MagicFormula { relaxation_left: 0.0, ..tyre() }.is_valid());
    assert!(!MagicFormula { grip_forward: f64::NAN, ..tyre() }.is_valid());
    assert!(!MagicFormula { curvature_left: 1.5, ..tyre() }.is_valid());
}

#[test]
fn forces_have_the_documented_signs() {
    let drive = settled(&tyre(), &rolling(20.0, 0.03, 0.0));
    let brake = settled(&tyre(), &rolling(20.0, -0.03, 0.0));
    assert!(drive.forward > 1000.0 && drive.left == 0.0 && brake.forward < -1000.0);
    // The wheel points to the left of where it goes, as in a left turn.
    let turn = settled(&tyre(), &rolling(20.0, 0.0, 0.05));
    assert!(turn.left > 1000.0 && turn.forward.abs() < 1e-9 && turn.aligning < -20.0);
    // Its top leans to the left.
    let lean = settled(&tyre(), &TyreInput { camber: 0.05, ..rolling(20.0, 0.0, 0.0) });
    assert!(near(lean.left, 1.0 * 0.05 * LOAD, 2.0) && near(lean.aligning, 0.0, 1e-9));
}

#[test]
fn rolling_resistance_is_a_limit_at_any_speed() {
    for speed in [-20.0, 0.0, 1e-6, 20.0] {
        assert!(near(settled(&tyre(), &rolling(speed, 0.0, 0.0)).rolling, 0.012 * LOAD * RADIUS, 1e-9));
    }
}

#[test]
fn small_slip_has_the_given_stiffness() {
    let forward = settled(&tyre(), &rolling(20.0, 0.001, 0.0)).forward;
    let left = settled(&tyre(), &rolling(20.0, 0.0, 0.001));
    assert!(near(forward, 24.0 * LOAD * 0.001, 0.2));
    assert!(near(left.left, 20.0 * LOAD * 0.001, 0.2));
    assert!(near(left.aligning, -0.03 * left.left, 0.01));
}

#[test]
fn force_rises_to_the_grip_and_falls_after() {
    let mut peak: f64 = 0.0;
    let mut peak_slip = 0.0;
    let mut before = 0.0;
    for i in 1..200 {
        let slip = i as f64 * 0.005;
        let force = settled(&tyre(), &rolling(30.0, slip, 0.0)).forward;
        assert!(if slip < 0.08 { force > before } else { slip < 0.14 || force < before });
        before = force;
        if force > peak {
            peak = force;
            peak_slip = slip;
        }
    }
    assert!(near(peak, 1.2 * LOAD, 1.0), "{peak}");
    // Where C atan(B k) is a quarter turn.
    let expected = (std::f64::consts::FRAC_PI_2 / 1.55).tan() * 1.55 * 1.2 / 24.0;
    assert!(near(peak_slip, expected, 0.005), "{peak_slip} {expected}");
    assert!(before > 0.6 * peak && before < 0.9 * peak);
}

#[test]
fn aligning_moment_fades_before_the_side_force_does() {
    let mut best_moment = (0.0, 0.0);
    let mut best_force = (0.0, 0.0);
    for i in 1..100 {
        let slip = i as f64 * 0.005;
        let out = settled(&tyre(), &rolling(30.0, 0.0, slip));
        if -out.aligning > best_moment.0 {
            best_moment = (-out.aligning, slip);
        }
        if out.left > best_force.0 {
            best_force = (out.left, slip);
        }
    }
    assert!(near(best_force.0, 1.15 * LOAD, 1.0));
    assert!(best_moment.1 < 0.6 * best_force.1, "{best_moment:?} {best_force:?}");
}

#[test]
fn mirrored_slip_gives_mirrored_force() {
    let lean = 0.04;
    let a = settled(&tyre(), &TyreInput { camber: lean, ..rolling(15.0, 0.05, 0.08) });
    let b = settled(&tyre(), &TyreInput { camber: -lean, ..rolling(15.0, 0.05, -0.08) });
    assert!(a.left == -b.left && a.aligning == -b.aligning && a.forward == b.forward);
    // Backwards, the wheel pushes the other way and still turns itself to where it goes.
    let forwards = settled(&tyre(), &rolling(15.0, 0.05, 0.03));
    let backwards = settled(&tyre(), &rolling(-15.0, -0.05, 0.03));
    assert!(near(backwards.forward, -forwards.forward, 1e-6));
    assert!(near(backwards.left, forwards.left, 1e-6) && near(backwards.aligning, -forwards.aligning, 1e-6));
}

#[test]
fn combined_force_stays_in_the_ellipse() {
    let mut greatest: f64 = 0.0;
    for i in 0..21 {
        for j in 0..21 {
            for camber in [-0.1, 0.0, 0.1] {
                let slips = rolling(25.0, (i as f64 - 10.0) * 0.05, (j as f64 - 10.0) * 0.05);
                let out = settled(&tyre(), &TyreInput { camber, ..slips });
                let x = out.forward / (1.2 * LOAD);
                let y = out.left / (1.15 * LOAD);
                greatest = greatest.max(x * x + y * y);
            }
        }
    }
    assert!(greatest <= 1.0 + 1e-9 && greatest > 0.98, "{greatest}");
    // Braking costs side force.
    let free = settled(&tyre(), &rolling(25.0, 0.0, 0.1));
    let braked = settled(&tyre(), &rolling(25.0, -0.15, 0.1));
    assert!(braked.left < 0.7 * free.left && braked.left > 0.0);
}

#[test]
fn friction_falls_with_load() {
    let double = TyreInput { load: 2.0 * LOAD, ..rolling(25.0, 0.113, 0.0) };
    let mut peak: f64 = 0.0;
    for i in 1..60 {
        let spin = (25.0 + i as f64 * 0.1) / RADIUS;
        peak = peak.max(settled(&tyre(), &TyreInput { spin, ..double }).forward);
    }
    assert!(near(peak, 1.2 * 0.92 * 2.0 * LOAD, 3.0), "{peak}");
}

#[test]
fn slip_builds_up_over_the_relaxation_length() {
    for speed in [5.0, 40.0] {
        let input = TyreInput { dt: 1e-5, ..rolling(speed, 0.0, 0.01) };
        let mut state = REST;
        let steps = (0.4 / speed / 1e-5) as usize;
        for _ in 0..steps {
            tyre().step(&mut state, &input);
        }
        assert!(near(state.slip_tangent / 0.01, 1.0 - (-1.0f64).exp(), 0.01));
    }
}

#[test]
fn no_load_gives_no_force_and_forgets_slip() {
    let mut state = TyreState { slip_ratio: -1.0, slip_tangent: 0.5 };
    let air = TyreInput { load: 0.0, camber: 0.1, ..rolling(0.0, 0.0, 0.0) };
    for _ in 0..500 {
        assert_eq!(tyre().step(&mut state, &air), NO_FORCE);
    }
    assert!(state.slip_ratio.abs() < 1e-3 && state.slip_tangent.abs() < 1e-2);
}

#[test]
fn any_finite_input_gives_finite_output() {
    let values = [0.0, -0.0, 1e-300, -1e-12, 1.0, -3.0, 1e6, -1e300, f64::MAX];
    for a in values {
        for b in values {
            for c in values {
                let input = TyreInput { load: a, forward: b, left: c, spin: a, radius: b, camber: c, dt: a };
                for grip in [1.2, 0.0] {
                    let mut state = TyreState { slip_ratio: b, slip_tangent: a };
                    let model = MagicFormula { grip_forward: grip, grip_left: grip, ..tyre() };
                    let out = model.step(&mut state, &input);
                    assert!(out.forward.is_finite() && out.left.is_finite());
                    assert!(out.aligning.is_finite() && out.rolling.is_finite());
                    assert!(state.slip_ratio.is_finite() && state.slip_tangent.is_finite());
                }
            }
        }
    }
}

/// A quarter of the car as a block on one wheel that the brake holds still.
#[derive(Clone, Copy)]
struct Block {
    tyre: TyreState,
    forward: f64,
    left: f64,
    x: f64,
    y: f64,
}

const PARKED: Block = Block { tyre: REST, forward: 0.0, left: 0.0, x: 0.0, y: 0.0 };

/// `pull` is a force along each axis. Returns the tyre's forces.
fn slide(block: &mut Block, pull: (f64, f64), dt: f64) -> TyreOutput {
    let mass = LOAD / 9.81;
    let still = TyreInput { spin: 0.0, forward: block.forward, left: block.left, dt, ..rolling(0.0, 0.0, 0.0) };
    let out = tyre().step(&mut block.tyre, &still);
    block.forward += dt * (out.forward + pull.0) / mass;
    block.left += dt * (out.left + pull.1) / mass;
    block.x += dt * block.forward;
    block.y += dt * block.left;
    out
}

#[test]
fn braked_wheel_stands_on_a_slope() {
    for pull in [(-0.0995 * LOAD, 0.0), (0.0, 0.0995 * LOAD), (0.6 * LOAD, -0.6 * LOAD)] {
        let mut block = PARKED;
        for _ in 0..5_000 {
            slide(&mut block, pull, 0.001);
        }
        let held = block;
        for _ in 0..60_000 {
            slide(&mut block, pull, 0.001);
        }
        assert!((block.x - held.x).abs() < 1e-6 && (block.y - held.y).abs() < 1e-6);
        assert!(block.forward.abs() < 1e-9 && block.left.abs() < 1e-9);
        assert!(block.x.abs() < 0.02 && block.y.abs() < 0.02, "{} {}", block.x, block.y);
    }
}

#[test]
fn locked_wheel_slides_to_a_halt() {
    let mut block = Block { forward: 20.0, left: 2.0, ..PARKED };
    let mut time = 0.0;
    let mut least: f64 = 0.0;
    let mut farthest: f64 = 0.0;
    while time < 6.0 {
        slide(&mut block, (0.0, 0.0), 0.001);
        time += 0.001;
        least = least.min(block.forward);
        farthest = farthest.max(block.x);
    }
    // Between the distances at full grip and at 60% of it.
    let ideal = 20.0 * 20.0 / (2.0 * 9.81 * 1.2);
    assert!(block.x > ideal && block.x < ideal / 0.6, "{}", block.x);
    // A linear spring of the tyre's stiffness would throw it back at 0.38 m/s. It is still in the end.
    assert!(least > -0.5 && farthest - block.x < 0.03, "{least} {}", farthest - block.x);
    assert!( block.forward.abs() < 1e-6 && block.left.abs() < 1e-6);
}

#[test]
fn slope_too_steep_for_the_grip_lets_go() {
    let mut block = PARKED;
    for _ in 0..2_000 {
        slide(&mut block, (1.3 * LOAD, 0.0), 0.001);
    }
    assert!(block.forward > 1.0);
}

/// One step of a wheel's spin, with rolling resistance as the friction that it is.
fn spun(spin: f64, out: &TyreOutput, inertia: f64) -> f64 {
    let free = spin - 0.001 * RADIUS * out.forward / inertia;
    let most = 0.001 * out.rolling / inertia;
    free - clamp(free, -most, most)
}

#[test]
fn free_wheel_rolls_up_to_speed_and_stops() {
    let mut state = REST;
    let mut spin = 0.0;
    let turn = |state: &mut TyreState, spin: f64, speed: f64| {
        let out = tyre().step(state, &TyreInput { forward: speed, spin, ..rolling(speed, 0.0, 0.0) });
        spun(spin, &out, 1.0)
    };
    for _ in 0..1_000 {
        spin = turn(&mut state, spin, 10.0);
    }
    assert!(near(spin * RADIUS, 10.0, 0.05));
    for _ in 0..1_000 {
        spin = turn(&mut state, spin, 0.0);
    }
    assert!(spin.abs() < 1e-6);
}

#[test]
fn heavily_loaded_light_wheel_stays_stable() {
    for speed in [0.0, 0.5, 2.0, 5.0, 70.0] {
        let mut state = REST;
        let mut spin = (speed + 0.2) / RADIUS;
        for _ in 0..3_000 {
            let input = TyreInput { load: 10_000.0, forward: speed, spin, ..rolling(speed, 0.0, 0.0) };
            let out = tyre().step(&mut state, &input);
            spin = spun(spin, &out, 0.9);
        }
        assert!(near(spin * RADIUS, speed, 0.01 + 0.002 * speed), "{speed}: {}", spin * RADIUS);
    }
}

/// Where a tyre pushes hardest, by trying every slip.
#[test]
fn the_peak_is_where_the_force_is() {
    let mut other = tyre();
    other.shape_forward = 1.7;
    other.curvature_forward = -2.0;
    for tyre in [tyre(), other] {
        let peak = tyre.peak();
        for load in [1000.0, LOAD, 6000.0] {
            let (mut best, mut most) = (0.0, 0.0);
            for i in 1..500 {
                let slip = 0.001 * i as f64;
                let input = TyreInput { load, ..rolling(20.0, slip, 0.0) };
                let force = settled(&tyre, &input).forward;
                if force > most {
                    (best, most) = (slip, force);
                }
            }
            let (ratio, _) = tyre.peak_slips(&peak, load);
            assert!(near(ratio, best, 0.0011));
            assert!(near(tyre.grip_used(&peak, &TyreState { slip_ratio: -ratio, slip_tangent: 0.0 }, load), 1.0, 1e-9));
        }
    }
}

#[test]
fn grip_is_used_by_both_slips_together() {
    // The roadster's front tyre, whose file says that the most force comes at a slip ratio of 0.12 and at 9.5 degrees.
    let mut tyre = tyre();
    tyre.grip_forward = 1.15;
    tyre.grip_left = 1.10;
    tyre.stiffness_left = 15.0;
    tyre.shape_forward = 1.6;
    tyre.shape_left = 1.35;
    tyre.curvature_forward = 0.1;
    tyre.curvature_left = -1.0;
    let peak = tyre.peak();
    let used = |slip_ratio: f64, slip_tangent: f64| tyre.grip_used(&peak, &TyreState { slip_ratio, slip_tangent }, 2304.0);
    assert!(near(used(0.12, 0.0), 1.0, 0.03) && near(used(-0.12, 0.0), 1.0, 0.03));
    assert!(near(used(0.0, 0.1673), 1.0, 0.03) && used(0.0, 0.0) == 0.0);
    // Both at once are a longer way from the middle.
    assert!(near(used(0.12, 0.1673), 1.414, 0.04));
}

/// The trail is the cosine of 1.35 atan(x), where x is the slip in the formula's unit: 20 / (1.4 * 1.15) = 12.42 times
/// the tangent. So it ends at x = tan(90 / 1.35 degrees) = 2.318, which is a tangent of 0.1866. The side force has its
/// peak at x = 1.912, where 1.35 atan(x) is 84.2 degrees and the cosine is 0.1006.
#[test]
fn trail_is_nearly_gone_at_the_peak() {
    let tyre = tyre();
    let (_, peak) = tyre.peak_slips(&tyre.peak(), LOAD);
    assert!(near(peak, 1.912 / 12.42, 1e-4), "{peak}");
    for i in 1..400 {
        let slip = 0.001 * i as f64;
        let out = settled(&tyre, &rolling(30.0, 0.0, slip));
        assert!(if slip < 0.186 { out.aligning < 0.0 } else { slip < 0.188 || out.aligning == 0.0 }, "{slip}: {out:?}");
    }
    let out = settled(&tyre, &rolling(30.0, 0.0, peak));
    assert!(near(-out.aligning / out.left, 0.1006 * 0.03, 1e-5), "{out:?}");
    // Braking hard takes the lever arm too, since it also uses up the grip.
    let braked = settled(&tyre, &rolling(30.0, -0.2, 0.05));
    assert!(braked.left > 300.0 && braked.aligning == 0.0, "{braked:?}");
}

/// A bed of gravel: 0.6 of the grip, and 0.23 more rolling resistance.
fn on_gravel() -> MagicFormula {
    MagicFormula { grip_forward: 0.72, grip_left: 0.69, rolling_resistance: 0.242, ..tyre() }
}

const WEDGE: f64 = (0.242 - 0.03) * LOAD;

#[test]
fn loose_ground_needs_more_slip() {
    let (hard, loose) = (tyre(), on_gravel());
    // The peak lies at the grip divided by the stiffness, so at 0.6 / 0.2 times the slip.
    let (a, b) = (hard.peak_slips(&hard.peak(), LOAD), loose.peak_slips(&loose.peak(), LOAD));
    assert!(near(b.0, 3.0 * a.0, 1e-9) && near(b.1, 3.0 * a.1, 1e-9));
    let small = settled(&loose, &rolling(20.0, 0.001, 0.0)).forward;
    // The wedge is at 20 of 20.5 parts.
    assert!(near(small, 0.2 * 24.0 * LOAD * 0.001 - WEDGE * 20.0 / 20.5, 0.1), "{small}");
    // Half way between hard and loose, 0.4 of the stiffness is gone. A gravel road is nearly hard.
    let grass = MagicFormula { rolling_resistance: 0.055, ..hard };
    assert!(near(grass.peak_slips(&hard.peak(), LOAD).0, a.0 / 0.6, 1e-9));
    let road = MagicFormula { rolling_resistance: 0.03, ..hard };
    assert_eq!(road.peak_slips(&hard.peak(), LOAD), a);
}

#[test]
fn gravel_slows_a_rolling_wheel_by_its_rolling_resistance() {
    for speed in [30.0, 10.0, -10.0] {
        let mut state = REST;
        let mut spin = speed / RADIUS;
        let mut force = 0.0;
        for _ in 0..3_000 {
            let out = on_gravel().step(&mut state, &TyreInput { spin, ..rolling(speed, 0.0, 0.0) });
            spin = spun(spin, &out, 1.0);
            force = out.forward;
        }
        assert!(near(force * speed.signum(), -0.242 * LOAD, 1.0), "{speed}: {force}");
        // It keeps turning at nearly the speed of the ground.
        assert!(near(spin * RADIUS / speed, 1.0, 0.03), "{speed}: {}", spin * RADIUS);
    }
}

#[test]
fn gravel_stops_a_locked_wheel_harder_than_its_grip() {
    let still = TyreInput { spin: 0.0, ..rolling(20.0, 0.0, 0.0) };
    let out = settled(&on_gravel(), &still);
    // At a slip of 1 the curve is at sin(1.55 atan(24 * 0.2 / (1.55 * 0.72))) = 0.873 of its peak, past it.
    assert!(near(-out.forward, 0.873 * 0.72 * LOAD + WEDGE * 20.0 / 20.5, 2.0), "{}", out.forward);
    // Sideways the wedge is there too.
    let across = settled(&on_gravel(), &TyreInput { forward: 0.0, left: 20.0, spin: 0.0, ..still });
    assert!(-across.left > 0.75 * 0.69 * LOAD + WEDGE * 20.0 / 20.5 && near(across.forward, 0.0, 1e-9));
    // At rest it is gone.
    let rest = settled(&on_gravel(), &rolling(0.0, 0.0, 0.0));
    assert!(rest.forward == 0.0 && rest.left == 0.0);
}

/// Numbers from 0 to 1 that look random and are the same each time.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 40) as f64 / 16777216.0
    }

    /// From `-size` to `size`, and often exactly 0.
    fn around(&mut self, size: f64) -> f64 {
        if self.next() < 0.2 { 0.0 } else { size * (2.0 * self.next() - 1.0) }
    }
}

/// What the ground takes from a wheel that starts unstressed can go into the tyre's spring and come back from there, but
/// no more than that can come back.
#[test]
fn no_motion_draws_energy_from_the_ground() {
    let mut dice = Dice(1);
    for run in 0..200 {
        let model = if run % 2 == 0 { tyre() } else { on_gravel() };
        let size = [0.05, 1.0, 10.0, 60.0][run / 2 % 4];
        let mut state = REST;
        let mut now = rolling(0.0, 0.0, 0.0);
        let mut goal = now;
        let (mut taken, mut least) = (0.0f64, 0.0f64);
        for i in 0..5_000 {
            if i % 100 == 0 {
                let slide = dice.around(size);
                goal.forward = dice.around(size);
                goal.left = dice.around(0.5 * size);
                goal.spin = if dice.next() < 0.2 { 0.0 } else { (goal.forward + slide) / RADIUS };
            }
            now.forward += 0.05 * (goal.forward - now.forward);
            now.left += 0.05 * (goal.left - now.left);
            now.spin += 0.05 * (goal.spin - now.spin);
            let out = model.step(&mut state, &now);
            let slide = now.spin * RADIUS - now.forward;
            taken += 0.001 * (out.forward * slide - out.left * now.left + out.rolling * now.spin.abs());
            least = least.min(taken);
        }
        assert!(least > -0.05, "run {run} at {size} m/s gives {least} J");
        assert!(taken > 0.0);
    }
}

/// Forces between neighbouring points of a sweep through zero speed differ by no more than the damping and the spring of
/// the tyre allow.
#[test]
fn forces_have_no_jump_around_zero_speed() {
    for model in [tyre(), on_gravel()] {
        for (lean, slide) in [(0.0, 0.0), (0.05, 0.02), (0.0, 0.3)] {
            let mut state = REST;
            let mut before: Option<TyreOutput> = None;
            for i in -2000..2000 {
                let speed = 0.001 * i as f64;
                let input = TyreInput { forward: speed, left: slide, spin: 0.98 * speed / RADIUS, camber: lean, ..rolling(0.0, 0.0, 0.0) };
                let out = model.step(&mut state, &input);
                if let Some(old) = before {
                    let step = (out.forward - old.forward).abs().max((out.left - old.left).abs());
                    // By then the slip has caught up with the start.
                    let is_settled = i > -1000;
                    assert!(!is_settled || step < 40.0, "{speed}: {step}");
                    assert!(!is_settled || (out.aligning - old.aligning).abs() < 0.5, "{speed}: {old:?} {out:?}");
                }
                before = Some(out);
            }
        }
    }
}
