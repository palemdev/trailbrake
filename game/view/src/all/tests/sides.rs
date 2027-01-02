//! Three monitors: what the outer ones show, and in which direction.

use super::others::{at, stage, OTHER_BODY, OTHER_GLASS};
use super::world::on_scenery;
use super::*;

const DESK: Monitors = Monitors { width: 0.6, frame: 0.01, distance: 0.65, angle: PI / 4.0, view: 1.0 };

/// At rest, from the driver's eyes.
fn inside(viewer: &mut Viewer, monitors: Option<Monitors>) -> Picture {
    inside_of(viewer, &at_rest(), monitors)
}

fn inside_of(viewer: &mut Viewer, own: &Snapshot, monitors: Option<Monitors>) -> Picture {
    viewer.set_monitors(monitors);
    while viewer.angle() != Angle::Cockpit {
        viewer.next_angle();
    }
    look(viewer, own, FRAME)
}

/// The left picture's camera, the middle one's and the right one's.
fn cameras(picture: &Picture) -> [Camera; 3] {
    let side = |i: usize| Camera { view_projection: picture.sides[i].view_projection, ..picture.camera };
    [side(0), picture.camera, side(1)]
}

/// What each of the three shows.
fn lists(picture: &Picture) -> [&[Draw]; 3] {
    assert!(picture.sides.len() == 2);
    let left = picture.sides[0].draws as usize;
    assert!(left + picture.sides[1].draws as usize == picture.side_draws.len());
    [&picture.side_draws[..left], &picture.draws, &picture.side_draws[left..]]
}

/// Ahead, to the left and up, from the camera's matrix.
fn axes(camera: &Camera) -> [Vec3; 3] {
    let m = &camera.view_projection;
    let forward = vec3(m[3] as f64, m[7] as f64, m[11] as f64);
    let up = vec3(-m[1] as f64, -m[5] as f64, -m[9] as f64).normalized_or(UP);
    [forward, up.cross(forward), up]
}

/// Where the driver looks to see a place on a monitor, `x` and `y` being -1 to 1 to the right and down. This is worked out by
/// putting up the monitors in the room, as they stand on a desk.
fn towards(monitors: &Monitors, part: usize, x: f64, y: f64) -> Vec3 {
    let Monitors { width, frame, distance, angle, view } = *monitors;
    let height = width * SIZE.1 as f64 / SIZE.0 as f64;
    let sign = part as f64 - 1.0;
    let (ahead, right) = if part == 1 {
        (0.0, 0.5 * width * x)
    } else {
        // From where the two frames touch, along the side monitor.
        let along = frame + 0.5 * width * (1.0 + sign * x);
        (-along * angle.sin(), sign * (0.5 * width + frame + along * angle.cos()))
    };
    vec3(distance * view + ahead, -right, -0.5 * height * y)
}

/// The world is behind the monitors as behind windows, so a line that crosses two of them has no bend.
#[test]
fn the_monitors_are_windows() {
    let mut viewer = viewer_of(&car());
    for (angle, frame, distance, view) in
        [(0.0, 0.0, 0.65, 1.0), (45.0, 0.0, 0.65, 1.0), (45.0, 0.01, 0.65, 1.0), (60.0, 0.03, 0.5, 0.9), (90.0, 0.01, 1.2, 0.6), (20.0, 0.05, 2.0, 1.0)]
    {
        let monitors = Monitors { angle: angle * PI / 180.0, frame, distance, view, ..DESK };
        assert!(near(monitors.shown_angle(), monitors.angle, 1e-9));
        let picture = inside(&mut viewer, Some(monitors));
        let cameras = cameras(&picture);
        let [forward, left, up] = axes(&cameras[1]);
        for part in 0..3 {
            for (x, y) in [(-1.0, -1.0), (1.0, 1.0), (0.0, 0.0), (-1.0, 0.7), (0.6, -1.0)] {
                let way = towards(&monitors, part, x, y);
                let place = (forward * way.x + left * way.y + up * way.z) * 30.0;
                let (right, down, depth) = project(&cameras[part], place);
                assert!(near(right, x, 1e-4) && near(down, y, 1e-4) && depth > 0.0, "{part} {angle}: {right} {down} for {x} {y}");
            }
        }
    }
}

/// Cameras without measures keep their middle picture, and the sides join it.
#[test]
fn the_other_cameras_go_on_beside_themselves() {
    let mut viewer = viewer_of(&car());
    let alone = look(&mut viewer, &at_rest(), FRAME).camera.view_projection;
    viewer.set_monitors(Some(Monitors { frame: 0.0, ..DESK }));
    let picture = look(&mut viewer, &at_rest(), 0.0);
    let cameras = cameras(&picture);
    // All but how near it begins.
    for i in (0..16).filter(|i| i % 4 != 2) {
        assert!(cameras[1].view_projection[i] == alone[i]);
    }
    let [forward, left, up] = axes(&cameras[1]);
    for down in [-0.9, 0.0, 0.9] {
        for (side, sign) in [(0, 1.0), (2, -1.0)] {
            // Look for the place at the edge of the middle one.
            let (mut low, mut high) = (0.0, 5.0);
            for _ in 0..60 {
                let middle = 0.5 * (low + high);
                let (x, _, _) = project(&cameras[1], forward + left * (sign * middle));
                if x.abs() < 1.0 { low = middle } else { high = middle }
            }
            let place = forward + left * (sign * low) + up * (0.3 * down);
            let (_, y, _) = project(&cameras[1], place);
            let (x, same, _) = project(&cameras[side], place);
            assert!(near(x, sign, 1e-4) && near(y, same, 1e-4), "{x} {y} {same}");
        }
    }
}

#[test]
fn no_picture_looks_too_far_round() {
    // The outermost edge, as the monitors stand and as they show it.
    let end = |monitors: &Monitors, angle: f64| {
        let way = towards(&Monitors { angle, view: 1.0, distance: (monitors.distance * monitors.view).max(0.4 * monitors.width), ..*monitors }, 2, 1.0, 0.0);
        (-way.y).atan2(way.x) * 180.0 / PI
    };
    let mut limited = 0;
    for angle in 0..=90 {
        for distance in [0.3, 0.65, 2.0] {
            for (width, view) in [(0.3, 1.0), (0.6, 0.5), (1.5, 0.7)] {
                let monitors = Monitors { angle: angle as f64 * PI / 180.0, distance, width, view, ..DESK };
                let shown = monitors.shown_angle();
                assert!(monitors.is_too_near() == (distance * view < 0.4 * width));
                assert!(end(&monitors, shown) < 120.001);
                if shown < monitors.angle - 1e-9 {
                    limited += 1;
                    // No less than it has to be.
                    assert!(near(end(&monitors, shown), 120.0, 1e-3) && end(&monitors, monitors.angle) > 120.0);
                }
            }
        }
    }
    assert!(limited > 20);
    let odd = Monitors { width: f64::NAN, frame: -3.0, distance: 0.0, angle: 1e9, view: f64::INFINITY };
    let picture = inside(&mut viewer_of(&car()), Some(odd));
    assert!(is_finite(&picture) && picture.sides.iter().all(|side| side.view_projection.iter().all(|x| x.is_finite())));
}

/// Balls all round the car, of which those that reach into a picture have to be in its list, down to the smallest that count.
#[test]
fn nothing_that_shows_is_left_out() {
    let mut viewer = on_scenery();
    let mut scenery = viewer.scenery.clone();
    let from = scenery.len();
    for i in 0..3000 {
        // Turned by the golden angle, they are nowhere in rows.
        let (angle, distance) = (2.399963 * i as f64, 3.0 + 0.13 * i as f64);
        let radius = distance * [0.00045, 0.004, 0.03][i % 3];
        let origin = vec3(distance * angle.cos(), distance * angle.sin(), 1.0 + 0.1 * distance * (0.7 * i as f64).sin());
        scenery.push(Placed { mesh: Mesh(1000 + i as i32), origin, radius, level: 0.0, casts: false, flags: 0, when: When::Always });
    }
    let balls = scenery[from..].to_vec();
    viewer.set_scenery(scenery);
    for monitors in [DESK, Monitors { angle: 1.2, view: 0.6, ..DESK }] {
        let picture = inside(&mut viewer, Some(monitors));
        let eye = viewer.eye().unwrap();
        for (camera, list) in cameras(&picture).iter().zip(lists(&picture)) {
            let [forward, _, _] = axes(camera);
            let m = &camera.view_projection;
            // Rows of pixels for each m at a depth of 1 m.
            let pixels = 0.5 * SIZE.1 as f64 * vec3(m[1] as f64, m[5] as f64, m[9] as f64).length();
            let (mut seen, mut extra) = (0, 0);
            for ball in &balls {
                let place = ball.origin - eye;
                let (x, y, depth) = project(camera, place);
                let is_in = depth > 0.1 && x.abs() < 1.0 && y.abs() < 1.0 && ball.radius * pixels / depth > 0.71;
                let is_listed = list.iter().any(|draw| draw.mesh == ball.mesh);
                assert!(is_listed || !is_in, "{x} {y} {depth} {}", ball.radius);
                assert!(!is_listed || place.dot(forward) > -ball.radius);
                seen += is_in as u32;
                extra += (is_listed && !is_in) as u32;
            }
            // And little else is.
            assert!(seen > 80 && extra < seen, "{seen} {extra}");
        }
    }
}

/// The lower corners of the outer pictures look at things that are close to the eye, such as the door.
#[test]
fn what_is_near_is_not_cut_off() {
    let mut viewer = viewer_of(&car());
    for monitors in [DESK, Monitors { angle: 1.3, view: 0.7, ..DESK }] {
        let picture = inside(&mut viewer, Some(monitors));
        let cameras = cameras(&picture);
        let [forward, left, up] = axes(&cameras[1]);
        for part in 0..3 {
            for (x, y) in [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (0.0, 0.0)] {
                let way = towards(&monitors, part, x, y);
                let way = (forward * way.x + left * way.y + up * way.z).normalized_or(forward) * 0.101;
                let m = &cameras[part].view_projection;
                let (_, _, depth) = project(&cameras[part], way);
                // 1 is where the picture begins.
                assert!(m[14] as f64 / depth < 1.0);
            }
        }
    }
}

#[test]
fn a_tree_across_a_frame_has_one_shape() {
    let mut viewer = on_scenery();
    let kinds = vec![Kind { meshes: [Some(Mesh(60)), Some(Mesh(61)), Some(Mesh(62))], height: 12.0, reach: 6.0, least: 0.0, ends: false }];
    let tree = |i: usize| {
        let (angle, distance) = (2.399963 * i as f64, 12.0 + 0.4 * i as f64);
        let foot = vec3(distance * angle.cos(), distance * angle.sin(), 0.0);
        Tree { kind: 0, foot, turn: 0.0, size: 1.0, tint: [1.0; 3], front: None }
    };
    viewer.set_woods(Woods { kinds, trees: (0..900).map(tree).collect(), photo: Default::default(), has_kits: false });
    let picture = inside(&mut viewer, Some(DESK));
    let lists = lists(&picture);
    let shapes = |list: &[Draw], place: Vec3| -> Vec<(i32, f32)> {
        let is_it = |draw: &&Draw| draw.flags & Draw::LEAVES != 0 && draw.flags & Draw::UNSEEN == 0 && place_of(draw) == place;
        list.iter().filter(is_it).map(|draw| (draw.mesh.0, draw.tint[3])).collect()
    };
    let (mut both, mut fading, mut only_beside) = (0, 0, 0);
    for side in [lists[0], lists[2]] {
        for draw in side.iter().filter(|draw| draw.flags & Draw::LEAVES != 0) {
            let there = shapes(lists[1], place_of(draw));
            if !there.is_empty() {
                assert!(there == shapes(side, place_of(draw)));
                both += 1;
                fading += (there.len() == 2) as u32;
            } else {
                only_beside += 1;
                // It throws its shadow all the same, once.
                let all = lists[1].iter().filter(|other| other.flags & Draw::LEAVES != 0 && place_of(other) == place_of(draw));
                let count = all.clone().count();
                assert!(count == 1 || count == 0 && place_of(draw).length() > 30.0);
                assert!(all.clone().all(|other| other.flags & Draw::UNSEEN != 0 && other.tint[3] == 1.0));
            }
        }
    }
    assert!(both > 4 && fading > 0 && only_beside > 100, "{both} {fading} {only_beside}");
}

/// Who is beside the player is in a side's picture with all that belongs to a car, and nowhere twice.
#[test]
fn cars_beside_are_on_their_side() {
    let (mut viewer, own) = stage();
    let count = |list: &[Draw], mesh: Mesh| list.iter().filter(|draw| draw.mesh == mesh && draw.flags & Draw::UNSEEN == 0).count();
    for solid in [1.0, 0.5] {
        for (left, wanted) in [(6.0, [1, 0, 0]), (-6.0, [0, 0, 1])] {
            let mut other = Other { solid, ..at(&own, 2.0, left) };
            other.latest.control.brake = 1.0;
            viewer.set_others([other]);
            let picture = inside_of(&mut viewer, &own, Some(DESK));
            let lists = lists(&picture);
            assert!(lists.map(|list| count(list, OTHER_BODY)) == wanted);
            assert!(lists.map(|list| count(list, LAMPS)) == wanted);
            assert!(lists.map(|list| count(list, OTHER_GLASS)) == if solid == 1.0 { wanted } else { [0; 3] });
            // Its shadow is in the maps, which the middle one's list fills.
            let is_there = lists[1].iter().any(|draw| draw.mesh == OTHER_BODY && draw.flags & Draw::MAPS[0] != 0);
            assert!(is_there == (solid == 1.0));
            for list in lists {
                // The car itself is round the driver, and the sky is everywhere.
                assert!([BODY_MESH, WINDSCREEN, WORLD.sky].iter().all(|mesh| count(list, *mesh) == 1));
                // What one sees through comes last.
                let sky = list.iter().position(|draw| draw.mesh == WORLD.sky).unwrap();
                let through = Draw::GHOST | Draw::GLASS;
                assert!(list.iter().enumerate().all(|(i, draw)| (draw.flags & through != 0) == (i > sky)));
                // The backend refuses flags that it doesn't know.
                assert!(list.iter().all(|draw| draw.flags < 256));
            }
            let maps: u32 = Draw::MAPS.iter().sum();
            assert!(picture.side_draws.iter().all(|draw| draw.flags & (maps | Draw::UNSEEN) == 0));
        }
    }
}

#[test]
fn one_monitor_has_no_sides() {
    let (mut viewer, own) = stage();
    viewer.set_others([at(&own, 12.0, 2.0), at(&own, 0.0, 40.0)]);
    let before = inside_of(&mut viewer, &own, None);
    assert!(before.sides.is_empty() && before.side_draws.is_empty());
    viewer.set_others([]);
    let three = inside_of(&mut viewer, &own, Some(DESK));
    // Nobody sees their own body.
    assert!(lists(&three).iter().all(|list| list.iter().all(|draw| draw.mesh != DRIVER || draw.flags & Draw::UNSEEN != 0)));
    viewer.set_others([at(&own, 12.0, 2.0), at(&own, 0.0, 40.0)]);
    let after = inside_of(&mut viewer, &own, None);
    assert!(after.sides.is_empty() && after.camera.view_projection == before.camera.view_projection);
    assert!(after.draws.len() == before.draws.len() && after.draws.iter().all(|draw| draw.flags < 256));
}

/// On one monitor, the seat moves the eyes in the cockpit alone, and the field is as wide as the player wants it.
#[test]
fn the_player_sets_up_the_seat() {
    let shown = |seat: Seat, angle: Angle, monitors: Option<Monitors>| {
        let mut viewer = stage().0;
        viewer.set_seat(seat);
        viewer.set_monitors(monitors);
        while viewer.angle() != angle {
            viewer.next_angle();
        }
        let picture = look(&mut viewer, &at_rest(), FRAME);
        let m = picture.camera.view_projection;
        // The length of the row for what is above is the lens.
        let upward = (m[1] as f64).hypot(m[5] as f64).hypot(m[9] as f64);
        (viewer.eye().unwrap(), 2.0 * (1.0 / upward).atan().to_degrees())
    };
    let moved = Seat { forward: -0.2, up: 0.1, field: 40.0 };
    let (usual, field) = shown(Seat::STANDARD, Angle::Cockpit, None);
    let (eye, narrow) = shown(moved, Angle::Cockpit, None);
    assert!((field - 56.0).abs() < 0.01 && (narrow - 40.0).abs() < 0.01, "{field} {narrow}");
    assert!((eye - usual - vec3(-0.2, 0.0, 0.1)).length() < 1e-6, "{eye:?} {usual:?}");
    assert!(shown(moved, Angle::Bonnet, None) == shown(Seat::STANDARD, Angle::Bonnet, None));
    // Measured monitors have a lens of their own, but the driver sits where they want there too.
    let (usual, field) = shown(Seat::STANDARD, Angle::Cockpit, Some(DESK));
    let (eye, same) = shown(moved, Angle::Cockpit, Some(DESK));
    assert!(field == same && (eye - usual - vec3(-0.2, 0.0, 0.1)).length() < 1e-6);
}
