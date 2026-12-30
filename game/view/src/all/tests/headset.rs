//! What the two eyes of a headset see, and how the seat goes with the car.

use tb_types::{HeadEye, Headset};

use super::super::headset::{advance, levelled, Calm};
use super::others::{at, stage, OTHER_BODY};
use super::*;

/// Of the owner's kind: each eye sees further outwards than towards the nose.
pub(super) const STRAIGHT: Head = Head {
    eyes: [
        HeadEye { place: [0.0, 0.032, 0.0], turn: [0.0, 0.0, 0.0, 1.0], sides: [1.38, 0.84, 0.97, 1.43] },
        HeadEye { place: [0.0, -0.032, 0.0], turn: [0.0, 0.0, 0.0, 1.0], sides: [0.84, 1.38, 0.97, 1.43] },
    ],
    size: (2880, 3088),
};

/// A head that is turned, leans and has moved, in a headset whose displays look outwards by 10 degrees each.
fn turned(left: f64, up: f64, lean: f64, place: Vec3) -> Head {
    let head = Quat::about(UP, left).times(Quat::about(LEFT, -up)).times(Quat::about(FORWARD, lean));
    let eye = |i: usize| {
        let side = if i == 0 { 1.0 } else { -1.0 };
        let turn = head.times(Quat::about(UP, side * PI / 18.0));
        let place = place + head.rotate(LEFT * (0.033 * side));
        HeadEye {
            place: [place.x as f32, place.y as f32, place.z as f32],
            turn: [turn.x as f32, turn.y as f32, turn.z as f32, turn.w as f32],
            sides: STRAIGHT.eyes[i].sides,
        }
    };
    Head { eyes: [eye(0), eye(1)], size: (2880, 3088) }
}

fn heads() -> [Head; 5] {
    [
        STRAIGHT,
        turned(0.0, 0.0, 0.0, ZERO),
        turned(1.1, -0.2, 0.1, vec3(0.1, 0.2, 0.02)),
        turned(-2.4, 0.3, -0.3, vec3(-0.1, -0.1, 0.1)),
        turned(0.4, -1.2, 0.0, vec3(0.3, 0.0, -0.1)),
    ]
}

fn seated(viewer: &mut Viewer, angle: Angle, head: Head) {
    viewer.set_head(Some(head));
    while viewer.angle() != angle {
        viewer.next_angle();
    }
}

/// A place in the world that an eye sees `left` and `up` of its middle, as tangents. The seat is worked out by hand.
fn seen_by(eye: &HeadEye, seat: Vec3, car: &Body, left: f64, up: f64, away: f64) -> Vec3 {
    let wide = |v: [f32; 3]| vec3(v[0] as f64, v[1] as f64, v[2] as f64);
    let [x, y, z, w] = eye.turn.map(|part| part as f64);
    let way = Quat { w, x, y, z }.rotate(vec3(1.0, left, up)) * away;
    car.position + car.orientation.rotate(seat + wide(eye.place) + way)
}

#[test]
fn each_eye_is_where_the_head_is_in_the_seat() {
    let places = generated(&car()).places;
    let mut own = at_rest();
    own.body.position = vec3(700.0, -300.0, 20.0);
    own.body.orientation = Quat::about(UP, 2.0).times(Quat::about(FORWARD, 0.3)).times(Quat::about(LEFT, -0.2));
    for (angle, seat) in [(Angle::Cockpit, places.eye), (Angle::Bonnet, places.bonnet_camera)] {
        for head in heads() {
            let mut viewer = viewer_of(&car());
            seated(&mut viewer, angle, head);
            let picture = look(&mut viewer, &own, FRAME);
            assert!(is_finite(&picture) && picture.sides.is_empty());
            let camera = viewer.eye().unwrap();
            let shown = &picture.headset;
            assert!(shown.is_there() && shown.flags == 0 && (shown.pane_width, shown.pane_height) == PANE);
            for (view, eye) in shown.eyes.iter().zip(&head.eyes) {
                let [left, right, up, down] = eye.sides.map(|side| side as f64);
                let place = seen_by(eye, seat, &own.body, 0.0, 0.0, 0.0) - camera;
                assert!(are_near(place, vec3(view.place[0] as f64, view.place[1] as f64, view.place[2] as f64), 1e-6));
                let camera_of = Camera { view_projection: view.view_projection, ..picture.camera };
                for (beside, above, x, y) in [(left, up, -1.0, -1.0), (-right, up, 1.0, -1.0), (left, -down, -1.0, 1.0), (-right, -down, 1.0, 1.0)] {
                    for away in [0.2, 5.0, 400.0] {
                        let place = seen_by(eye, seat, &own.body, beside, above, away) - camera;
                        let (across, below, depth) = project(&camera_of, place);
                        assert!(near(across, x, 2e-5) && near(below, y, 2e-5) && near(depth, away, away * 1e-5), "{across} {below} {depth}");
                    }
                }
                // Up to 3 cm.
                let m = &view.view_projection;
                assert!([m[2], m[6], m[10]] == [0.0; 3] && near(m[14] as f64, 0.03, 1e-8));
            }
            // The pane is level in the seat, ahead of the head and the right way round.
            let onto = |m: &[f32; 16], v: Vec3| {
                let row = |i: usize| m[i] as f64 * v.x + m[4 + i] as f64 * v.y + m[8 + i] as f64 * v.z + m[12 + i] as f64;
                vec3(row(0), row(1), row(2))
            };
            let corner = |x: f64, y: f64| onto(&shown.pane, vec3(x, y, 0.0));
            assert!(corner(0.0, 0.0).y > 0.3 && corner(1.0, 0.0).y < -0.3 && corner(0.0, 0.0).z > corner(0.0, 1.0).z + 0.5);
            assert!(near((corner(1.0, 0.0) - corner(0.0, 0.0)).length() * 9.0, (corner(0.0, 1.0) - corner(0.0, 0.0)).length() * 16.0, 1e-5));
            let place = corner(0.3, 0.8);
            assert!(place.x > 0.5 && are_near(onto(&shown.seat, place), own.body.position + own.body.orientation.rotate(seat + place) - camera, 1e-5));
        }
    }
}

/// Whatever one of the eyes sees is in the list, up to the last corner, however the eyes stand.
#[test]
fn neither_eye_misses_anything() {
    const RADIUS: f64 = 0.5;
    let own = at_rest();
    let seat = generated(&car()).places.eye;
    for head in heads() {
        // Just inside the edges of both eyes, near and far, and some all around.
        let mut pieces = vec![vec3(0.0, 0.0, 0.0)];
        for eye in &head.eyes {
            let [left, right, up, down] = eye.sides.map(|side| side as f64);
            for away in [0.7, 3.0, 60.0] {
                // A ball that just touches the edge from outside.
                let more = |edge: f64| 0.99 * RADIUS / away * (1.0 + edge * edge).sqrt();
                for share in [0.0, 0.3, 0.7, 1.0] {
                    let (beside, above) = (left - share * (left + right), up - share * (up + down));
                    pieces.push(seen_by(eye, seat, &own.body, beside, up + more(up), away));
                    pieces.push(seen_by(eye, seat, &own.body, beside, -down - more(down), away));
                    pieces.push(seen_by(eye, seat, &own.body, left + more(left), above, away));
                    pieces.push(seen_by(eye, seat, &own.body, -right - more(right), above, away));
                }
            }
        }
        let count = pieces.len();
        for i in 0..200 {
            let round = i as f64 * 2.4;
            pieces.push(vec3(90.0 * round.cos(), 90.0 * round.sin(), (i % 9) as f64 * 15.0 - 60.0));
        }
        let mut viewer = viewer_of(&car());
        viewer.set_scenery(pieces.iter().map(|at| Placed { mesh: Mesh(50), origin: *at, radius: RADIUS, level: 0.0, casts: false, flags: 0, when: When::Always }).collect());
        seated(&mut viewer, Angle::Cockpit, head);
        let picture = look(&mut viewer, &own, FRAME);
        let camera = viewer.eye().unwrap();
        let listed: Vec<Vec3> = picture.draws.iter().filter(|draw| draw.mesh == Mesh(50)).map(place_of).collect();
        for (i, piece) in pieces.iter().enumerate().skip(1) {
            let place = *piece - camera;
            let has = listed.iter().any(|at| are_near(*at, place, 1e-4));
            let is_seen = i < count || picture.headset.eyes.iter().any(|eye| {
                let (x, y, depth) = project(&Camera { view_projection: eye.view_projection, ..picture.camera }, place);
                depth > 0.0 && x.abs() < 1.0 && y.abs() < 1.0
            });
            assert!(has || !is_seen, "{i}: {place:?}");
        }
        // It isn't simply everything.
        assert!(listed.len() < count + 160, "{} of {}", listed.len(), pieces.len());
    }
}

/// The other cameras move by themselves, so they are on a screen. It shows the same as the window.
#[test]
fn the_other_cameras_are_on_a_screen() {
    let own = moving(0.7, 30.0, 0.8);
    let (mut worn, mut window) = (viewer_of(&car()), viewer_of(&car()));
    worn.set_head(Some(heads()[2]));
    for angle in [Angle::Chase, Angle::Top] {
        while worn.angle() != angle {
            worn.next_angle();
            window.next_angle();
        }
        let (on_screen, usual) = (look(&mut worn, &own, FRAME), look(&mut window, &own, FRAME));
        // Around the screen it is dark, and no bright sky.
        assert!(on_screen.camera.clear_colour[2] < 0.01 && usual.camera.clear_colour[2] > 0.1);
        assert!(on_screen.headset.flags == Headset::HAS_WORLD && !usual.headset.is_there());
        assert!(on_screen.camera.view_projection == usual.camera.view_projection && on_screen.draws.len() == usual.draws.len());
    }
}

/// Whoever looks back sees the shadows there, and others are drawn as finely as from the window.
#[test]
fn a_look_back_has_what_is_there() {
    let (mut viewer, own) = stage();
    viewer.set_others([at(&own, -20.0, 0.0)]);
    seated(&mut viewer, Angle::Cockpit, STRAIGHT);
    let is_there = |picture: &Picture| picture.draws.iter().any(|draw| draw.mesh == OTHER_BODY && draw.flags & Draw::UNSEEN == 0);
    assert!(!is_there(&look(&mut viewer, &own, FRAME)));
    let ahead = viewer.look(&own, &own, 1.0, FRAME, PANE).camera.light.maps;
    viewer.set_head(Some(turned(PI, 0.0, 0.0, ZERO)));
    let back = look(&mut viewer, &own, FRAME);
    assert!(is_there(&back));
    let draw = back.draws.iter().find(|draw| draw.mesh == OTHER_BODY).unwrap();
    assert!(draw.flags & Draw::MAPS[2] != 0);
    // The maps stay where they are.
    for (a, b) in ahead.iter().flatten().zip(back.camera.light.maps.iter().flatten()) {
        assert!(near(*a as f64, *b as f64, 1e-3));
    }
}

const SEAT: Vec3 = Vec3 { x: -0.3, y: 0.4, z: 0.6 };

/// The seat's place and rotation against those that are fixed to the body.
fn off(calm: &Calm, body: &Body) -> (Vec3, Quat) {
    let (place, turn) = calm.seat(body);
    (place - body.position - body.orientation.rotate(SEAT), body.orientation.inverse().times(turn))
}

fn angle_of(turn: Quat) -> f64 {
    2.0 * vec3(turn.x, turn.y, turn.z).length().asin()
}

#[test]
fn the_seat_is_calm_over_bumps_and_turns_with_the_car() {
    let body_at = |time: f64| {
        let shake = (time * 2.0 * PI * 9.0).sin();
        let turn = Quat::about(UP, 1.5 * time).times(Quat::about(LEFT, 0.02 * shake)).times(Quat::about(FORWARD, 0.015 * shake));
        Body { position: vec3(30.0 * time, 0.0, 0.5 + 0.01 * shake), orientation: turn, ..at_rest().body }
    };
    let mut calm = None;
    let frame = 1.0 / 90.0;
    let (mut nods, mut most) = (0.0f64, 0.0f64);
    for i in 0..400 {
        let time = i as f64 * frame;
        let body = body_at(time);
        let next = advance(&calm, 3, SEAT, &body, frame);
        let (place, turn) = next.seat(&body);
        let forward = turn.rotate(FORWARD);
        // It turns at once.
        assert!(near(wrap_half(forward.y.atan2(forward.x) - 1.5 * time), 0.0, 0.002));
        if i > 100 {
            nods = nods.max(forward.z.abs());
            most = most.max((place.z - 1.1).abs());
        }
        calm = Some(next);
    }
    // The body nods by 0.02, and the seat's place goes up and down by 0.02 m.
    assert!(nods < 0.007 && most < 0.008, "{nods} {most}");
}

#[test]
fn the_seat_never_gets_away() {
    let mut own = at_rest().body;
    let mut calm = Some(advance(&None, 3, SEAT, &own, FRAME));
    let (mut far, mut high) = (0.0f64, 0.0f64);
    let mut check = |calm: &Calm, own: &Body| {
        let (place, turn) = off(calm, own);
        assert!(place.length() <= 0.0301 && angle_of(turn) <= 3.01 * PI / 180.0);
        (far, high) = (far.max(angle_of(turn)), high.max(place.length()));
        (place.length(), angle_of(turn))
    };
    // It rolls over within a second, and falls.
    for i in 0..60 {
        own.orientation = Quat::about(FORWARD, i as f64 * 0.1).times(Quat::about(LEFT, (i as f64).sin()));
        own.position.z = 5.0 - i as f64 * i as f64 * 0.002;
        let next = advance(&calm, 3, SEAT, &own, FRAME);
        check(&next, &own);
        calm = Some(next);
    }
    // While nothing moves for a moment, neither does the seat.
    let before = calm.unwrap().seat(&own);
    calm = Some(advance(&calm, 3, SEAT, &own, 0.0));
    assert!(calm.unwrap().seat(&own) == before);
    // It comes back, and doesn't swing.
    for _ in 0..120 {
        calm = Some(advance(&calm, 3, SEAT, &own, FRAME));
    }
    let (place, turn) = check(&calm.unwrap(), &own);
    assert!(place < 1e-3 && turn < 1e-3, "{place} {turn}");
    assert!(far > 0.05 && high > 0.029);

    // A new drive and another place in the car begin at rest.
    own.orientation = Quat::about(LEFT, 0.5);
    for (epoch, seat) in [(4, SEAT), (3, vec3(1.0, 0.0, 0.5))] {
        let fresh = advance(&calm, epoch, seat, &own, FRAME);
        assert!(are_near(fresh.seat(&own).0, own.position + own.orientation.rotate(seat), 1e-12) && fresh.seat(&own).1 == own.orientation);
    }
}

/// Up a hill, round a banked corner and over a crest it goes with the car, and isn't left behind.
#[test]
fn the_seat_follows_an_even_motion() {
    let mut calm = None;
    for i in 0..300 {
        let time = i as f64 / 90.0;
        let turn = Quat::about(LEFT, -0.1 * time);
        let body = Body { position: vec3(0.0, 0.0, 5.0 * time), orientation: turn, ..at_rest().body };
        let next = advance(&calm, 3, SEAT, &body, 1.0 / 90.0);
        if i > 150 {
            let (place, turn) = off(&next, &body);
            assert!(place.length() < 2e-3 && angle_of(turn) < 1e-3, "{place:?}");
        }
        calm = Some(next);
    }
}

/// The four sides of the pane as one sees them from the seat, as tangents: left, right, up and down. Then how far it is.
fn sides_of(shown: &Headset) -> [f64; 5] {
    let m = shown.pane.map(|part| part as f64);
    let far = m[12];
    [m[13] / far, -(m[13] + m[1]) / far, m[14] / far, -(m[14] + m[6]) / far, far]
}

#[test]
fn the_player_moves_the_seat_and_the_pane() {
    let mut own = at_rest();
    own.body.orientation = Quat::about(UP, 2.0);
    let shown = |fit: Fit, angle: Angle| {
        let mut viewer = viewer_of(&car());
        viewer.set_fit(fit);
        seated(&mut viewer, angle, STRAIGHT);
        let picture = look(&mut viewer, &own, FRAME);
        (viewer.eye().unwrap(), sides_of(&picture.headset))
    };
    let (eye, usual) = shown(Fit::STANDARD, Angle::Cockpit);
    let (moved, same) = shown(Fit { forward: -0.2, up: 0.1, ..Fit::STANDARD }, Angle::Cockpit);
    assert!(are_near(moved - eye, own.body.orientation.rotate(vec3(-0.2, 0.0, 0.1)), 1e-6));
    // The pane stays before the player, and there is no seat on the bonnet.
    assert!(usual == same);
    assert!(shown(Fit { forward: -0.2, ..Fit::STANDARD }, Angle::Bonnet).0 == shown(Fit::STANDARD, Angle::Bonnet).0);

    let are = |found: [f64; 5], wanted: [f64; 5]| found.iter().zip(&wanted).all(|(a, b)| near(*a, *b, 1e-6));
    let [left, right, up, down, far] = usual;
    let large = shown(Fit { size: 1.5, ..Fit::STANDARD }, Angle::Cockpit).1;
    assert!(are(large, [1.5 * left, 1.5 * right, 1.5 * (up + down) - down, down, far]));
    assert!(are(shown(Fit { distance: 2.0, ..Fit::STANDARD }, Angle::Cockpit).1, [left, right, up, down, 2.0 * far]));
    assert!(are(shown(Fit { height: 0.1, ..Fit::STANDARD }, Angle::Cockpit).1, [left, right, up + 0.1, down - 0.1, far]));
}

#[test]
fn the_player_says_how_the_seat_goes_with_the_car() {
    let place = generated(&car()).places.eye;
    for sway in [Sway::Calm, Sway::Car, Sway::Level] {
        let mut viewer = viewer_of(&car());
        viewer.set_fit(Fit { sway, ..Fit::STANDARD });
        seated(&mut viewer, Angle::Cockpit, STRAIGHT);
        let mut own = at_rest();
        own.body.orientation = Quat::about(LEFT, 0.2);
        // Settled, it is where the car has it, and only a level one doesn't lean.
        let up = look(&mut viewer, &own, FRAME).headset.seat[10] as f64;
        assert!(are_near(viewer.eye().unwrap(), own.body.position + own.body.orientation.rotate(place), 1e-6));
        assert!(near(up, if sway == Sway::Level { 1.0 } else { 0.2f64.cos() }, 1e-6));
        own.body.orientation = Quat::about(LEFT, 0.22);
        look(&mut viewer, &own, FRAME);
        let fixed = own.body.position + own.body.orientation.rotate(place);
        assert!(are_near(viewer.eye().unwrap(), fixed, 1e-6) == (sway == Sway::Car));
    }
}

/// Also on a banked hill it faces where the car does.
#[test]
fn a_level_seat_keeps_the_horizon() {
    for (left, nose, lean) in [(0.0, 0.0, 0.0), (2.0, 0.2, 0.0), (-1.0, 0.0, 0.2), (3.0, -0.15, -0.15), (1.0, 0.42, 0.0)] {
        let car = Quat::about(UP, left).times(Quat::about(LEFT, nose)).times(Quat::about(FORWARD, lean));
        let turn = levelled(car);
        let forward = turn.rotate(FORWARD);
        assert!(are_near(turn.rotate(UP), UP, 1e-9));
        assert!(near(wrap_half(forward.y.atan2(forward.x) - left), 0.0, 0.015));
    }
}

/// All the way round, sideways and over the nose, it never moves much faster than the car, and upside down it is the car's.
#[test]
fn a_level_seat_goes_with_a_car_that_rolls_over() {
    for axis in [FORWARD, LEFT] {
        let mut before = Quat::about(UP, 0.3);
        for i in 1..=720 {
            let car = Quat::about(axis, i as f64 * PI / 360.0).times(Quat::about(UP, 0.3));
            let turn = levelled(car);
            assert!(angle_of(before.inverse().times(turn)) < 1.6 * PI / 360.0);
            if (180..=540).contains(&i) {
                assert!(angle_of(car.inverse().times(turn)) < 1e-6);
            }
            before = turn;
        }
    }
}
