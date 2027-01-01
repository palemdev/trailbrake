use super::*;
use math::{vec3, Quat, Vec3, FORWARD, LEFT, UP, ZERO};

fn are_near(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-12
}

fn wheel(steer: f64, lean: f64) -> Wheel {
    Wheel {
        centre: ZERO,
        steer,
        lean,
        angle: 0.0,
        spin: 0.0,
        load: 0.0,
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

#[test]
fn a_plane_projects_points_onto_itself() {
    let surface = Surface { kind: SurfaceKind::Gravel, grip: 0.7, rolling_resistance: 0.1, water: 0.0 };
    let plane = Plane { normal: vec3(0.0, -3.0, 4.0), surface };
    let mut near = Segment::UNKNOWN;
    let ground = plane.ground(vec3(5.0, 1.0, 2.0), &mut near);
    // The point is (-3 + 8) / 5 = 1 m above the plane, along (0, -0.6, 0.8).
    assert!(are_near(ground.point, vec3(5.0, 1.6, 1.2)));
    assert!(are_near(ground.normal, vec3(0.0, -0.6, 0.8)) && ground.surface == surface);
    let level = Plane { normal: ZERO, ..plane }.ground(vec3(1.0, 2.0, 3.0), &mut near);
    assert!(are_near(level.point, vec3(1.0, 2.0, 0.0)));
}

#[test]
fn a_road_has_no_ribs_unless_it_says_so() {
    let gravel = Surface { kind: SurfaceKind::Gravel, grip: 0.7, rolling_resistance: 0.1, water: 0.0 };
    let plane = Plane { normal: vec3(0.0, -3.0, 4.0), surface: gravel };
    let mut near = Segment::UNKNOWN;
    let ground = plane.ground(UP, &mut near);
    assert!(ground.base == ground.normal);
    assert!(plane.under(UP, &mut near) == Under { surface: gravel, rib_height: 0.0, ribs: ZERO, bumps: 0.0 });
}

/// So that a bad road stops the simulation instead of looking level.
#[test]
fn a_bad_normal_shows() {
    let plane = Plane { normal: vec3(0.0, 0.0, f64::INFINITY), ..Plane::FLAT };
    assert!(!plane.ground(vec3(1.0, 2.0, 3.0), &mut Segment::UNKNOWN.clone()).normal.is_finite());
}

#[test]
fn a_plane_has_no_walls_and_no_centreline() {
    let mut near = Segment(3);
    assert!(Plane::FLAT.barrier(UP, &mut near).is_none() && Plane::FLAT.place(UP, &mut near).is_none());
    assert!(near == Segment(3));
}

#[test]
fn wheels_point_and_lean_to_the_left() {
    // 3, 4 and 5 make a triangle.
    let steered = wheel(0.8f64.asin(), 0.0).direction();
    assert!(are_near(steered.rotate(FORWARD), vec3(0.6, 0.8, 0.0)));
    let leaning = wheel(0.0, 0.8f64.asin()).direction();
    assert!(are_near(leaning.rotate(UP), vec3(0.0, 0.8, 0.6)) && are_near(leaning.rotate(FORWARD), FORWARD));
    // Steering turns the axle of a wheel that leans.
    let both = wheel(0.3, 0.2).direction();
    assert!(are_near(both.rotate(LEFT), Quat::about(UP, 0.3).rotate(vec3(0.0, 0.2f64.cos(), -0.2f64.sin()))));
}

#[test]
fn a_normal_survives_its_packing() {
    let vertex = Finish::new(Material::Plain, [0.5; 3]).vertex(ZERO, UP);
    // Those along the axes come back to the last bit.
    for axis in [FORWARD, LEFT, UP] {
        assert!(vertex.facing(axis).normal() == axis && vertex.facing(-axis).normal() == -axis);
    }
    for i in -20..=20 {
        for j in -20..=20 {
            for k in -20..=20 {
                let direction = vec3(i as f64, j as f64 + 0.3, k as f64 * 0.7);
                let normal = vertex.facing(direction).normal();
                assert!((normal - direction.normalized_or(UP)).length() < 8e-5);
                assert!((normal.length() - 1.0).abs() < 1e-12);
            }
        }
    }
    for wrong in [ZERO, vec3(f64::NAN, 0.0, 1.0), vec3(f64::INFINITY, 0.0, 1.0)] {
        assert!(vertex.facing(wrong).normal() == UP);
    }
    assert!(Vertex { packed_normal: [i16::MIN; 2], ..vertex }.normal().is_finite());
}

#[test]
fn a_scan_lies_where_no_second_material_does() {
    let wall = Finish::new(Material::Concrete, [0.5; 3]).scanned(15);
    assert!(wall.vertex(ZERO, LEFT).surface == Material::Concrete as u32 | 255 << 8 | 15 << 16);
    // Shade and other colours keep it, and what is laid over it takes its place.
    let changed = wall.times(0.5).seeing(1.0).mixed(Finish::new(Material::Plain, [1.0; 3]), 0.5);
    assert!(changed.scan == 15 && Finish::new(Material::Plain, [0.5; 3]).vertex(ZERO, UP).surface >> 16 == 0);
    assert!(wall.vertex(ZERO, UP).under(Material::Dirt, 1.0).surface >> 16 == 255 << 8 | Material::Dirt as u32);
}

/// The backend and its test divide by the same formula.
#[test]
fn three_monitors_share_the_window_without_a_gap() {
    for (width, edges) in [(5760, (1920, 3840)), (961, (320, 641)), (962, (321, 641)), (1, (0, 1)), (0, (0, 0))] {
        assert!(Side::edges(width) == edges);
    }
    for width in [3, 100, 7679, 11520, u32::MAX] {
        let (from, to) = Side::edges(width);
        assert!(from > 0 && from.abs_diff(to - from) <= 1 && from.abs_diff(width - to) <= 1);
    }
}

#[test]
fn the_grip_that_is_left_goes_by_the_speed() {
    assert!([0.0, 13.7, 400.0, f64::NAN].iter().all(|speed| GripLeft::ALL.at(*speed) == 1.0));
    let mut left = GripLeft::ALL;
    for (step, share) in left.shares.iter_mut().enumerate() {
        *share = 1.0 - 0.05 * step as f64;
    }
    for (speed, share) in [(0.0, 1.0), (25.0, 0.875), (-25.0, 0.875), (99.0, 0.505), (100.0, 0.5), (1e9, 0.5), (f64::NAN, 0.5)] {
        assert!((left.at(speed) - share).abs() < 1e-12);
    }
}
