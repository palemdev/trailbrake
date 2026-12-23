use super::*;

fn barrier(track: &Track, distance: f64, offset: f64) -> Option<Barrier> {
    track.barrier(beside(track, distance, offset), &mut Segment::UNKNOWN.clone())
}

#[test]
fn walls_stand_where_the_file_has_them() {
    let track = oval();
    // On the straight, 12 m to the right and to the left.
    let right = barrier(&track, 50.0, -11.0).unwrap();
    assert!((right.depth + 1.0).abs() < 1e-6 && (right.normal - math::LEFT).length() < 1e-4);
    assert!((right.point - vec3(50.0, -12.0, 0.0)).length() < 1e-3);
    let left = barrier(&track, 50.0, 12.2).unwrap();
    assert!((left.depth - 0.2).abs() < 1e-6 && (left.normal + math::LEFT).length() < 1e-4);
    // Nothing in the middle, since both are 12 m away.
    assert!(barrier(&track, 50.0, 0.0).is_none() && barrier(&track, 50.0, 6.9).is_none());
    assert!(barrier(&track, 50.0, 7.1).is_some());
    // Outside the bend, 32 m along the surface.
    let bend = barrier(&track, 280.0, -31.0).unwrap();
    let centre = track.centre(280.0);
    assert!((bend.depth + 0.1f64.cos()).abs() < 1e-3 && bend.normal.dot(centre.left) > 0.99 && bend.normal.z == 0.0);
    assert!(track.walls(280.0) == [None, Some(32.0)]);
}

/// Behind its middle, the block pushes to its back.
#[test]
fn a_wall_has_two_faces() {
    let track = oval();
    let front = barrier(&track, 50.0, -12.4).unwrap();
    assert!((front.depth - 0.4).abs() < 1e-6 && front.normal.y > 0.99);
    let back = barrier(&track, 50.0, -12.7).unwrap();
    assert!((back.depth - 0.3).abs() < 1e-6 && back.normal.y < -0.99);
    let behind = barrier(&track, 50.0, -15.0).unwrap();
    assert!((behind.depth + 2.0).abs() < 1e-6 && behind.normal.y < -0.99);
}

/// Along the whole lap on the right, in both directions: one face without a gap, whose normal never jumps, at each of
/// the four joints too, where the offset changes by 18 m.
#[test]
fn a_wall_goes_round_without_a_joint() {
    let track = oval();
    let length = track.info().length;
    for direction in [1.0, -1.0] {
        let mut near = Segment::UNKNOWN;
        let mut last: Option<Barrier> = None;
        for i in 0..(length / 0.05) as usize + 10 {
            let distance = direction * i as f64 * 0.05;
            let offset = track.walls(distance)[1].unwrap();
            let found = track.barrier(beside(&track, distance, -offset + 0.3), &mut near).unwrap();
            // In front of the face, a little nearer where it runs aslant.
            assert!(found.depth < -0.24 && found.depth > -0.3001);
            let away = found.normal.dot(track.centre(distance).left);
            assert!(away > 0.8);
            if let Some(last) = last {
                assert!((found.point - last.point).length() < 0.12);
                assert!((found.normal - last.normal).length() < 0.02);
                // The normal is at a right angle to the way along the face.
                assert!((found.point - last.point).normalized_or(math::UP).dot(found.normal).abs() < 0.04);
            }
            last = Some(found);
        }
    }
}

/// Driving along a wall 5 cm away from it never touches it, whatever the direction.
#[test]
fn walls_have_no_ghosts() {
    let track = oval();
    for direction in [1.0, -1.0] {
        let mut near = Segment::UNKNOWN;
        for i in 0..100_000 {
            let distance = direction * i as f64 * 0.01;
            let offset = track.walls(distance)[1].unwrap();
            assert!(track.barrier(beside(&track, distance, -offset + 0.05), &mut near).unwrap().depth < 0.0);
        }
    }
}

/// The wall on the left of the second straight goes from 400 to 620 m, 12 m away.
#[test]
fn an_open_end_is_a_face_too() {
    let track = oval();
    let forward = track.centre(400.0).forward;
    let before = barrier(&track, 398.0, 12.3).unwrap();
    assert!((before.depth + 2.0).abs() < 1e-2 && before.normal.dot(forward) < -0.999);
    let beyond = barrier(&track, 621.0, 12.3).unwrap();
    assert!((beyond.depth + 1.0).abs() < 1e-2 && beyond.normal.dot(track.centre(620.0).forward) > 0.999);
    let inside = barrier(&track, 400.1, 12.3).unwrap();
    assert!((inside.depth - 0.1).abs() < 1e-2 && inside.normal.dot(forward) < -0.999);
    // Off the corner by 3 and 4 m.
    let corner = barrier(&track, 397.0, 8.0).unwrap();
    assert!((corner.depth + 5.0).abs() < 2e-2 || (corner.depth + 5.0).abs() < 1e-1);
    assert!(barrier(&track, 390.0, 12.3).is_none());
}

/// The nearest point is the nearest one of many along the face, inside and outside of bends.
#[test]
fn barriers_are_those_of_a_brute_force_search() {
    let track = oval();
    let length = track.info().length;
    let mut faces = Vec::new();
    for i in 0..(length / 0.02) as usize {
        let distance = i as f64 * 0.02;
        let offsets = track.walls(distance);
        for (side, sign) in [(0, 1.0), (1, -1.0)] {
            if let Some(offset) = offsets[side] {
                faces.push(beside(&track, distance, sign * offset));
            }
        }
    }
    let mut dice = Dice(6);
    for _ in 0..1500 {
        let distance = dice.between(0.0, length);
        let offsets = track.walls(distance);
        let (side, sign) = if dice.between(0.0, 1.0) < 0.5 { (0, 1.0) } else { (1, -1.0) };
        let Some(offset) = offsets[side] else { continue };
        let point = beside(&track, distance, sign * (offset - dice.between(0.0, 4.5)));
        let mut best = f64::INFINITY;
        for face in &faces {
            best = best.min(vec3(face.x - point.x, face.y - point.y, 0.0).length());
        }
        let found = track.barrier(point, &mut Segment::UNKNOWN.clone());
        match found {
            // Where the wall runs aslant, the face curves a little.
            Some(found) => assert!((-found.depth - best).abs() < 0.15 + 0.0 * best),
            None => assert!(best > 4.8),
        }
    }
}

/// Two stretches 30 m apart, and only one has a wall between them. From the other one, it is a wall as well.
#[test]
fn a_wall_holds_from_behind() {
    let walls = "[walls]\ncolumns = from, to, side, offset, height\n360, 610, 1, 13, 1\n";
    let track = parse_track(&hairpins(30.0, walls)).unwrap();
    let mut near = Segment::UNKNOWN;
    track.place(vec3(150.0, 0.0, 0.0), &mut near);
    // Its face is at y = 17 and its back at y = 16.
    for i in 0..340 {
        let y = i as f64 * 0.05;
        let found = track.barrier(vec3(150.0, y, 0.0), &mut near);
        if y < 10.9 {
            assert!(found.is_none());
        } else if y > 11.1 && y < 16.4 {
            let found = found.unwrap();
            assert!(found.normal.y < -0.99 && (found.depth - (y - 16.0)).abs() < 1e-6);
        }
    }
}

/// Short rows whose offsets change step by step are one slanting wall and no staircase, with a true normal everywhere.
#[test]
fn many_small_steps_are_a_slant() {
    let mut rows = String::from("[walls]\ncolumns = from, to, side, offset, height\n0, 100, -1, 12, 1\n");
    for i in 0..8 {
        let from = 100.0 + 12.13 * i as f64;
        rows.push_str(&format!("{from:.2}, {:.2}, -1, {}, 1\n", from + 12.13, 13.5 + 3.0 * i as f64));
    }
    rows.push_str("197.04, 290, -1, 36, 1\n");
    let track = parse_track(&hairpins(100.0, &rows)).unwrap();
    let mut last = 12.0;
    for i in 0..1100 {
        let distance = 95.0 + i as f64 * 0.1;
        let offset = track.walls(distance)[1].unwrap();
        let slope = (offset - last) / 0.1;
        assert!(slope > -1e-9 && slope < 0.5);
        if distance > 120.0 && distance < 177.0 {
            assert!(slope > 0.24 && slope < 0.26);
        }
        let normal = barrier(&track, distance - 0.05, 0.3 - offset).unwrap().normal;
        let ahead = track.centre(distance).forward;
        assert!((normal.dot(ahead) - slope / (1.0 + slope * slope).sqrt()).abs() < 0.01 || i == 0);
        last = offset;
    }
}
