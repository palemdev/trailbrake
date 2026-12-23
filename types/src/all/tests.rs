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
    }
}

#[test]
fn a_plane_projects_points_onto_itself() {
    let surface = Surface { kind: SurfaceKind::Gravel, grip: 0.7, rolling_resistance: 0.1 };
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
    let gravel = Surface { kind: SurfaceKind::Gravel, grip: 0.7, rolling_resistance: 0.1 };
    let plane = Plane { normal: vec3(0.0, -3.0, 4.0), surface: gravel };
    let mut near = Segment::UNKNOWN;
    let ground = plane.ground(UP, &mut near);
    assert!(ground.base == ground.normal);
    assert!(plane.under(UP, &mut near) == Under { surface: gravel, rib_height: 0.0, ribs: ZERO });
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
