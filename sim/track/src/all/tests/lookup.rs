use super::*;

/// The nearest place of many, by trying all, and then between its neighbours in ever smaller steps.
fn brute_force(track: &Track, x: f64, y: f64) -> (f64, f64) {
    let length = track.info().length;
    let away = |distance: f64| {
        let at = track.centre(distance).position;
        ((x - at.x) * (x - at.x) + (y - at.y) * (y - at.y)).sqrt()
    };
    let count = (length / 0.5) as usize;
    let mut best = (f64::INFINITY, 0.0);
    for i in 0..count {
        let distance = i as f64 * length / count as f64;
        let found = away(distance);
        if found < best.0 {
            best = (found, distance);
        }
    }
    let mut step = 0.5;
    while step > 1e-9 {
        for distance in [best.1 - step, best.1 + step] {
            let found = away(distance);
            if found < best.0 {
                best = (found, distance);
            }
        }
        step *= 0.7;
    }
    best
}

fn apart(a: f64, b: f64, length: f64) -> f64 {
    let gap = (a - b).abs() % length;
    gap.min(length - gap)
}

fn compare(track: &Track, count: usize, margin: f64, seed: u64) {
    let mut dice = Dice(seed);
    let length = track.info().length;
    let segments = track.lay.line.pieces.len() as f64;
    let (mut low, mut high) = (vec3(1e9, 1e9, 0.0), vec3(-1e9, -1e9, 0.0));
    for i in 0..200 {
        let at = track.centre(i as f64 * length / 200.0).position;
        low = vec3(low.x.min(at.x), low.y.min(at.y), 0.0);
        high = vec3(high.x.max(at.x), high.y.max(at.y), 0.0);
    }
    for _ in 0..count {
        let x = dice.between(low.x - margin, high.x + margin);
        let y = dice.between(low.y - margin, high.y + margin);
        let (away, distance) = brute_force(track, x, y);
        let point = vec3(x, y, 0.3);
        // Without a memory, and with any memory.
        for near in [Segment::UNKNOWN, Segment(dice.between(0.0, segments) as u32), Segment(123_456)] {
            let mut near = near;
            let place = track.place(point, &mut near).unwrap();
            let level = track.lay.line.frame_at(place.distance).level;
            assert!((place.offset.abs() * level - away).abs() < 1e-6);
            // Two places can be equally near.
            let at = track.centre(place.distance);
            let there = at.position + at.left * place.offset;
            assert!((there.x - x).abs() < 2e-4 && (there.y - y).abs() < 2e-4);
            assert!(apart(place.distance, distance, length) < 1e-3 || apart(place.distance, distance, length) > 5.0);
            // The memory leads to the same answer, to the last bit but for rounding.
            let again = track.place(point, &mut near).unwrap();
            assert!((again.offset - place.offset).abs() < 1e-9);
        }
    }
}

#[test]
fn places_are_those_of_a_brute_force_search() {
    // Without walls, where a memory counts.
    let text = OVAL.split("[walls]").next().unwrap();
    compare(&parse_track(text).unwrap(), 1500, 100.0, 1);
    compare(&parse_track(&hairpins(30.0, "")).unwrap(), 1500, 60.0, 2);
}

/// From the centreline and back.
#[test]
fn a_place_beside_the_centre_is_found_again() {
    let track = oval();
    let length = track.info().length;
    let mut near = Segment::UNKNOWN;
    let mut dice = Dice(3);
    for _ in 0..2000 {
        let (distance, offset) = (dice.between(0.0, length), dice.between(-28.0, 20.0));
        let place = track.place(beside(&track, distance, offset), &mut near).unwrap();
        assert!(apart(place.distance, distance, length) < 1e-7 && (place.offset - offset).abs() < 1e-7);
        assert!(place.distance >= 0.0 && place.distance < length);
    }
}

#[test]
fn a_car_that_drives_is_followed_without_a_search() {
    let track = oval();
    let length = track.info().length;
    let mut near = Segment::UNKNOWN;
    track.place(beside(&track, 0.0, 3.0), &mut near);
    assert!(near == Segment(0));
    for i in 0..(length / 0.09) as usize * 2 {
        let distance = i as f64 * 0.09;
        let point = beside(&track, distance, 3.0);
        // From the segment before, so that `follow` alone finds it.
        let found = track.lay.line.follow(point.x, point.y, near.0 as usize).unwrap();
        let place = track.place(point, &mut near).unwrap();
        assert!(near == Segment(found.at.segment as u32));
        assert!(apart(place.distance, distance, length) < 1e-7);
    }
}

/// Two straights run 30 m apart, and each has a wall. Whoever pushes into one stays on their own side of it.
#[test]
fn walls_part_two_stretches() {
    let walls = "[walls]\ncolumns = from, to, side, offset, height\n20, 280, 1, 14, 1\n360, 610, 1, 14, 1\n";
    let track = parse_track(&hairpins(30.0, walls)).unwrap();
    let mut near = Segment::UNKNOWN;
    track.place(vec3(150.0, 0.0, 0.0), &mut near);
    // The middle is at y = 15, and this one's wall begins at 14.
    for i in 0..350 {
        let y = i as f64 * 0.05;
        let place = track.place(vec3(150.0, y, 0.3), &mut near).unwrap();
        assert!((place.distance - 150.0).abs() < 0.1 && (place.offset - y).abs() < 1e-6);
        let ground = track.ground(vec3(150.0, y, 0.3), &mut near);
        assert!(ground.point.x == 150.0 && ground.point.y == y);
    }
    // A reset on the other stretch is seen at once, also without `UNKNOWN`.
    let place = track.place(vec3(150.0, 27.0, 0.3), &mut near).unwrap();
    assert!((place.offset - 3.0).abs() < 1e-6 && place.distance > 360.0);
}

#[test]
fn without_a_wall_the_nearer_stretch_counts() {
    let track = parse_track(&hairpins(30.0, "")).unwrap();
    let mut near = Segment::UNKNOWN;
    for i in 0..600 {
        let y = i as f64 * 0.05;
        let place = track.place(vec3(150.0, y, 0.3), &mut near).unwrap();
        let is_first = place.distance < 300.0;
        assert!(is_first == (y < 15.0) || (y - 15.0).abs() < 1e-6);
        assert!((place.offset - if is_first { y } else { 30.0 - y }).abs() < 1e-6);
    }
}

#[test]
fn any_numbers_give_an_answer() {
    let track = oval();
    let values =
        [0.0, -0.0, 1.0, -7e5, 1e6, 1e9, -1e18, 1e300, f64::MAX, f64::MIN, f64::MIN_POSITIVE, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    for x in values {
        for y in values {
            for z in [0.0, f64::NAN, 1e300] {
                for near in [0, 5, 476, 477, 478, 1_000_000, u32::MAX - 1, u32::MAX] {
                    let point = vec3(x, y, z);
                    let ground = track.ground(point, &mut Segment(near));
                    assert!(ground.point.is_finite() && ground.normal.is_finite());
                    assert!(ground.normal.z > 0.0 && (ground.normal.length() - 1.0).abs() < 1e-12);
                    assert!(ground.base == ground.normal && track.under(point, &mut Segment(near)).surface == ground.surface);
                    assert!(track.place(point, &mut Segment(near)).is_some() == point.is_finite());
                    if let Some(barrier) = track.barrier(point, &mut Segment(near)) {
                        assert!(barrier.point.is_finite() && barrier.normal.is_finite() && barrier.depth.is_finite());
                    }
                }
            }
        }
        let centre = track.centre(x);
        assert!(centre.position.is_finite() && centre.left.is_finite() && centre.forward.is_finite());
        assert!(track.ground_at(TrackPoint { distance: x, offset: x }).point.is_finite());
    }
}

/// Bits that stock Rust and Rattle have to agree on, since both run this test.
#[test]
fn the_bits_are_the_same_everywhere() {
    let track = oval();
    let mut dice = Dice(9);
    let mut near = Segment::UNKNOWN;
    let mut hash = 0u64;
    let mut add = |x: f64| hash = (hash ^ x.to_bits()).wrapping_mul(0x100000001b3).rotate_left(23);
    for _ in 0..20_000 {
        let point = beside(&track, dice.between(0.0, 960.0), dice.between(-40.0, 25.0));
        let ground = track.ground(point, &mut near);
        for x in [ground.point.z, ground.normal.x, ground.normal.y, ground.normal.z, ground.surface.grip] {
            add(x);
        }
        if let Some(barrier) = track.barrier(point, &mut near) {
            add(barrier.depth);
            add(barrier.normal.x);
        }
        add(track.place(point, &mut near).unwrap().distance);
    }
    assert!(hash == BITS);
}

const BITS: u64 = 0xf84685bc5dc035e6;
