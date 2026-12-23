//! Numbers here are worked out by hand unless it says otherwise.

use super::*;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const ODD: [f64; 11] =
    [0.0, -0.0, 1.0, -1.0, 5e-324, 1e-300, 1e300, -1.7976931348623157e308, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn close(a: Vec3, b: Vec3, limit: f64) -> bool {
    (a - b).length() < limit
}

/// Marsaglia's xorshift, so that a failure repeats.
struct Random(u64);

impl Random {
    /// From -1 to 1.
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }

    fn vector(&mut self) -> Vec3 {
        vec3(self.next(), self.next(), self.next())
    }

    fn turn(&mut self) -> Quat {
        Quat::about(self.vector().normalized_or(UP), PI * self.next())
    }
}

#[test]
fn holds_to_a_range() {
    assert!(clamp(3.0, 0.0, 1.0) == 1.0 && clamp(-3.0, 0.0, 1.0) == 0.0 && clamp(0.3, 0.0, 1.0) == 0.3);
    assert!(clamp(f64::NAN, 0.5, 1.0) == 0.5 && clamp(f64::INFINITY, 0.5, 1.0) == 1.0);
    assert!(clamp_finite(f64::NAN, -1.0, 1.0) == 0.0 && clamp_finite(f64::INFINITY, -1.0, 1.0) == 0.0);
    assert!(clamp_finite(-7.0, -1.0, 1.0) == -1.0);
    assert!(is_within(1.0, 0.0, 1.0) && !is_within(1.1, 0.0, 1.0) && !is_within(f64::NAN, 0.0, 1.0));
    assert!(sign(-3.0) == -1.0 && sign(0.0) == 0.0 && sign(f64::NAN) == 0.0);
    assert!(divide_or(1.0, 4.0, 9.0) == 0.25 && divide_or(1.0, 0.0, 9.0) == 9.0 && divide_or(1.0, f64::NAN, 9.0) == 9.0);
}

#[test]
fn blends_and_steps() {
    assert!(blend(2.0, 6.0, 0.25) == 3.0 && blend(2.0, 6.0, 2.0) == 10.0);
    assert!(smooth_step(1.0, 3.0, 0.0) == 0.0 && smooth_step(1.0, 3.0, 2.0) == 0.5 && smooth_step(1.0, 3.0, 9.0) == 1.0);
    assert!(smooth_step(1.0, 3.0, f64::NAN) == 0.0);
    assert!(toward(0.0, 1.0, 0.25) == 0.25 && toward(0.9, 1.0, 0.25) == 1.0 && toward(0.0, -1.0, 0.25) == -0.25);
    assert!(toward(f64::NAN, 1.0, 0.25) == 1.0);
}

#[test]
fn wraps_angles() {
    assert!(wrap_half(0.3) == 0.3 && near(wrap_half(PI + 0.3), 0.3 - PI) && near(wrap_half(-PI - 0.3), PI - 0.3));
    assert!(near(wrap_half(100.0 * TAU + 1.0), 1.0) && near(wrap_half(-100.0 * TAU - 1.0), -1.0));
    assert!(wrap_turn(0.0) == 0.0 && wrap_turn(TAU) == 0.0 && wrap_turn(-1e-20) == 0.0);
    assert!(near(wrap_turn(TAU + 0.5), 0.5) && near(wrap_turn(-0.5), TAU - 0.5) && near(wrap_turn(-9.0 * TAU - 1.0), TAU - 1.0));
    // Across the wrap, forwards and backwards, and then without it.
    assert!(near(blend_angle(TAU - 0.1, 0.3, 0.5), TAU + 0.1) && near(blend_angle(0.3, TAU - 0.1, 0.5), 0.1));
    assert!(near(blend_angle(3.0, -3.0, 0.5), PI) && near(blend_angle(1.0, 1.4, 0.25), 1.1));
    for x in ODD {
        let (half, turn) = (wrap_half(x), wrap_turn(x));
        assert!(half.is_nan() == !x.is_finite() && turn.is_nan() == !x.is_finite());
        assert!(!x.is_finite() || (half.abs() <= PI && turn >= 0.0 && turn < TAU));
    }
}

#[test]
fn gives_unit_vectors_or_the_fallback() {
    assert!(vec3(0.0, 3.0, 4.0).normalized_or(UP) == vec3(0.0, 0.6000000000000001, 0.8));
    for v in [ZERO, vec3(1e-10, 0.0, 0.0), vec3(1e200, 0.0, 0.0), vec3(f64::NAN, 1.0, 1.0), vec3(f64::INFINITY, 0.0, 0.0)] {
        assert!(v.normalized_or(LEFT) == LEFT);
    }
    assert!(FORWARD.cross(LEFT) == UP);
    assert!(vec3(1.0, 2.0, 3.0).blend(vec3(3.0, 2.0, -1.0), 0.25) == vec3(1.5, 2.0, 2.0));
}

#[test]
fn yaw_turns_forward_to_left() {
    assert!(close(Quat::about(UP, FRAC_PI_2).rotate(FORWARD), LEFT, 1e-9));
}

#[test]
fn inverse_undoes() {
    let q = Quat::about(vec3(0.6, 0.0, 0.8), 1.1);
    let v = vec3(1.0, -2.0, 3.0);
    assert!(close(q.inverse().rotate(q.rotate(v)), v, 1e-9));
}

#[test]
fn turns_one_direction_into_another() {
    let mut random = Random(77);
    for _ in 0..200 {
        let (from, to) = (random.vector().normalized_or(UP), random.vector().normalized_or(LEFT));
        let turn = Quat::between(from, to);
        assert!(close(turn.rotate(from), to, 1e-9));
        // The shortest one turns about an axis across both.
        assert!(vec3(turn.x, turn.y, turn.z).dot(from).abs() < 1e-9);
    }
    for from in [FORWARD, LEFT, UP, vec3(0.6, 0.8, 0.0)] {
        assert!(Quat::between(from, from) == IDENTITY && close(Quat::between(from, -from).rotate(from), -from, 1e-9));
    }
    assert!(Quat::between(vec3(f64::NAN, 0.0, 0.0), UP) == IDENTITY);
}

#[test]
fn blends_turns_the_shorter_way() {
    let (a, b) = (Quat::about(UP, 0.2), Quat::about(UP, 0.6));
    let minus = Quat { w: -b.w, x: -b.x, y: -b.y, z: -b.z };
    let middle = Quat::about(UP, 0.4).rotate(FORWARD);
    assert!(close(a.blend(b, 0.5).rotate(FORWARD), middle, 1e-9) && close(a.blend(minus, 0.5).rotate(FORWARD), middle, 1e-9));
    assert!(close(a.blend(b, 1.0).rotate(FORWARD), b.rotate(FORWARD), 1e-9));
    assert!(a.blend(b, f64::NAN) == IDENTITY);
}

#[test]
fn matrices_do_what_their_parts_do() {
    let mut random = Random(5);
    for _ in 0..50 {
        let (turn, scale, v) = (random.turn(), random.vector(), random.vector() * 9.0);
        let axes = Mat3::of(turn, scale);
        assert!(close(axes.apply(v), turn.rotate(vec3(v.x * scale.x, v.y * scale.y, v.z * scale.z)), 1e-12));

        let second = random.turn();
        let both = Mat3::of(second, vec3(1.0, 1.0, 1.0)).times(&axes);
        assert!(close(both.apply(v), second.rotate(axes.apply(v)), 1e-12));

        let plain = Mat3::of(turn, vec3(1.0, 1.0, 1.0));
        assert!(close(plain.transposed().apply(plain.apply(v)), v, 1e-12));

        let place = random.vector() * 100.0;
        let [x, y, z, w] = Mat4::of(&axes, place).apply(v);
        assert!(close(vec3(x, y, z), axes.apply(v) + place, 1e-12) && w == 1.0);

        let move_back = Mat4::of(&plain, ZERO).times(&Mat4::of(&axes, place));
        let [x, y, z, w] = move_back.apply(v);
        assert!(close(vec3(x, y, z), turn.rotate(axes.apply(v) + place), 1e-11) && w == 1.0);
    }
}

#[test]
fn a_matrix_is_written_column_by_column() {
    let turned = Mat3 { x: vec3(1.0, 2.0, 3.0), y: vec3(4.0, 5.0, 6.0), z: vec3(7.0, 8.0, 9.0) };
    let out = Mat4::of(&turned, vec3(10.0, 11.0, 12.0)).to_f32();
    assert!(out == [1.0, 2.0, 3.0, 0.0, 4.0, 5.0, 6.0, 0.0, 7.0, 8.0, 9.0, 0.0, 10.0, 11.0, 12.0, 1.0]);
}

#[test]
fn table_interpolates_and_clamps() {
    let table = Lut::new(vec![(0.0, 1.0), (1.0, 3.0), (2.0, 0.0)]).unwrap();
    assert!(near(table.at(-5.0), 1.0) && near(table.at(0.5), 2.0) && near(table.at(1.5), 1.5));
    assert!(near(table.at(9.0), 0.0) && near(table.at(f64::NAN), 1.0));
    assert!(Lut::new(vec![(1.0, 0.0), (1.0, 0.0)]).is_none() && Lut::new(Vec::new()).is_none());
    assert!(Lut::new(vec![(1.0, f64::NAN)]).is_none() && Lut::new(vec![(1.0, 7.0)]).unwrap().at(f64::INFINITY) == 7.0);
}

fn circle(radius: f64, count: usize) -> Vec<Vec3> {
    let mut points = Vec::new();
    for i in 0..count {
        let (sin, cos) = elementary::sin_cos(TAU * i as f64 / count as f64);
        points.push(vec3(radius * cos, radius * sin, 2.0));
    }
    points
}

#[test]
fn a_closed_curve_through_a_circle_is_round() {
    // Points every 13 m on a bend of 50 m.
    let curve = Spline::new(&circle(50.0, 24), true).unwrap();
    assert!((curve.length() - TAU * 50.0).abs() < 0.001 * 50.0);
    for i in 0..500 {
        let place = curve.at(i as f64 * curve.length() / 500.0);
        let outward = vec3(place.position.x, place.position.y, 0.0) * (1.0 / 50.0);
        assert!((outward.length() - 1.0).abs() < 1e-4 && near(place.position.z, 2.0));
        assert!((place.direction.length() - 1.0).abs() < 1e-12 && close(place.direction, UP.cross(outward), 1e-3));
        // It bends inwards, by one divided by the radius.
        assert!(close(place.bend * 50.0, -outward, 0.01), "{i}: {:?}", place.bend);
    }
    let (start, round) = (curve.at(0.0), curve.at(curve.length()));
    assert!(close(start.position, vec3(50.0, 0.0, 2.0), 1e-9) && close(start.position, round.position, 1e-9));
    assert!(close(curve.at(-1.0).position, curve.at(curve.length() - 1.0).position, 1e-9));
    assert!(close(curve.at(7.0 * curve.length() + 3.0).position, curve.at(3.0).position, 1e-7));
}

#[test]
fn derivatives_are_by_the_distance() {
    // Uneven steps, a tight bend and a climb.
    let points = [(0.0, 0.0, 0.0), (30.0, 2.0, 0.5), (42.0, 11.0, 1.0), (40.0, 30.0, 3.0), (5.0, 60.0, 2.0), (-30.0, 20.0, 0.0)];
    for is_closed in [false, true] {
        let points: Vec<Vec3> = points.iter().map(|&(x, y, z)| vec3(x, y, z)).collect();
        let curve = Spline::new(&points, is_closed).unwrap();
        let step = 1e-3;
        for i in 1..400 {
            let distance = i as f64 * curve.length() / 400.0;
            let (before, here, after) = (curve.at(distance - step), curve.at(distance), curve.at(distance + step));
            // A metre along the curve is a metre, and this also shows that the table fits.
            let first = (after.position - before.position) * (0.5 / step);
            assert!(close(here.direction, first, 1e-6), "{distance}");
            let second = (after.direction - before.direction) * (0.5 / step);
            assert!(close(here.bend, second, 1e-4), "{distance}");
            assert!(near(here.direction.dot(here.bend), 0.0));
        }
        // It goes through every point, in order.
        let mut from = 0.0;
        for point in &points {
            let mut nearest = f64::INFINITY;
            let mut at = from;
            while at <= curve.length() {
                let gap = (curve.at(at).position - *point).length();
                if gap < nearest {
                    nearest = gap;
                    from = at;
                }
                at += 0.01;
            }
            assert!(nearest < 0.006, "{nearest}");
        }
    }
}

#[test]
fn an_open_curve_ends_at_its_ends() {
    let line = Spline::new(&[vec3(1.0, 1.0, 1.0), vec3(4.0, 5.0, 1.0)], false).unwrap();
    assert!(near(line.length(), 5.0) && close(line.at(2.5).position, vec3(2.5, 3.0, 1.0), 1e-12));
    assert!(line.at(2.5).bend == ZERO && close(line.at(1.0).direction, vec3(0.6, 0.8, 0.0), 1e-12));
    assert!(close(line.at(99.0).position, vec3(4.0, 5.0, 1.0), 1e-12) && line.at(-9.0).position == vec3(1.0, 1.0, 1.0));
    assert!(!line.is_closed());
}

#[test]
fn a_curve_refuses_what_it_cannot_join() {
    let (a, b, c) = (ZERO, vec3(5.0, 0.0, 0.0), vec3(5.0, 5.0, 0.0));
    assert!(Spline::new(&[], false).is_none() && Spline::new(&[a], false).is_none() && Spline::new(&[a, b], true).is_none());
    assert!(Spline::new(&[a, b, c], true).is_some() && Spline::new(&[a, b, b], false).is_none());
    // It repeats its first point.
    assert!(Spline::new(&[a, b, c, a], true).is_none() && Spline::new(&[a, b, c, a], false).is_some());
    for x in [f64::NAN, f64::INFINITY, 1e8] {
        assert!(Spline::new(&[a, vec3(x, 0.0, 0.0), c], false).is_none());
    }
}

#[test]
fn a_curve_is_finite_whatever_the_points() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for round in 0..300 {
        let mut points = Vec::new();
        for _ in 0..3 + round % 6 {
            // From millimetres to thousands of kilometres.
            let size = [2e-3, 1.0, 1e3, 9e6][(random.next().abs() * 3.99) as usize];
            points.push(random.vector() * size);
        }
        for is_closed in [false, true] {
            if let Some(curve) = Spline::new(&points, is_closed) {
                assert!(curve.length().is_finite() && curve.length() > 0.0);
                for i in 0..20 {
                    let distance = if i < 11 { ODD[i] } else { random.next() * 2.0 * curve.length() };
                    let place = curve.at(distance);
                    assert!(place.position.is_finite() && place.direction.is_finite() && place.bend.is_finite());
                }
            }
        }
    }
}
