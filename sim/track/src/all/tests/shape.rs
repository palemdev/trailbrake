use super::tracks::without;
use super::*;

fn ground(track: &Track, distance: f64, offset: f64) -> Ground {
    track.ground(beside(track, distance, offset), &mut Segment::UNKNOWN.clone())
}

fn is_near(a: f64, b: f64, by: f64) -> bool {
    (a - b).abs() <= by
}

#[test]
fn it_has_the_length_and_the_radius_that_it_was_made_with() {
    let track = oval();
    let info = track.info();
    // 2 * (280 + 40 + pi * 50), and a little for the hill: its slope is pi * 1.25 / 110 * sin, whose square's mean is
    // 0.00064, and half of that times 220 m is 0.07 m.
    assert!(is_near(info.length, 954.159 + 0.070, 0.01));
    assert!(info.sector_starts == [320.0, 640.0]);
    assert!((info.start - vec3(-12.0, 0.0, 0.0)).length() < 1e-3);
    assert!((info.start_facing - math::FORWARD).length() < 1e-4);
    assert!(is_near(track.centre(280.0).curvature, 0.02, 1e-4) && is_near(track.centre(50.0).curvature, 0.0, 1e-5));
    // Half way up the first easing curve.
    assert!(is_near(track.centre(200.0).curvature, 0.01, 2e-4));
    // The straights are parallel.
    let back = track.centre(500.0);
    assert!(back.forward.y.abs() < 1e-4 && back.forward.x < -0.99);
}

#[test]
fn heights_and_banking_are_those_of_the_profile() {
    let track = oval();
    // In the first bend: 0.1 rad down to the left, on the whole width and as an exact plane.
    for offset in [-6.0, -5.9, -2.0, 0.0, 3.0, 5.9, 6.0] {
        let place = ground(&track, 280.0, offset);
        assert!(is_near(place.point.z, -0.1f64.sin() * offset, 2e-6));
        assert!(is_near(place.normal.z, 0.1f64.cos(), 1e-9) && place.surface.kind == SurfaceKind::Asphalt);
        // It leans to the left, which is the inside.
        assert!(is_near(place.normal.dot(track.centre(280.0).left), 0.0, 1e-9));
    }
    // Half way from 180 to 230 m, the blend is at half.
    assert!(is_near(track.centre(205.0).left.z, -0.05f64.sin(), 1e-6));
    // The hill's top, and half way up, where it is steepest: pi * 1.25 / 110 = 0.0357.
    assert!(is_near(ground(&track, 517.08, 2.0).point.z, 2.5, 1e-3));
    let up = ground(&track, 462.08, 0.0);
    assert!(is_near(up.point.z, 1.25, 3e-3) && is_near(up.normal.x / up.normal.z, 0.0357, 2e-4));
    assert!(is_near(track.centre(462.0).forward.z, 0.0357, 2e-4));
    // Widths: 6 m on the right becomes 7 m from 660 to 710 m.
    assert!(is_near(track.centre(685.0).width_right, 6.5, 1e-3) && is_near(track.centre(750.0).width_right, 7.0, 1e-6));
}

#[test]
fn kinds_lie_where_the_file_has_them() {
    let track = oval();
    let kind = |distance: f64, offset: f64| ground(&track, distance, offset).surface.kind;
    assert!(kind(260.0, 5.99) == SurfaceKind::Asphalt && kind(260.0, 6.01) == SurfaceKind::Kerb);
    assert!(kind(260.0, 6.99) == SurfaceKind::Kerb && kind(260.0, 7.01) == SurfaceKind::Grass);
    assert!(kind(239.0, 6.5) == SurfaceKind::Grass && kind(301.0, 6.5) == SurfaceKind::Grass);
    // 5 m of asphalt and 12 m of gravel.
    assert!(kind(260.0, -10.99) == SurfaceKind::RunOff && kind(260.0, -11.01) == SurfaceKind::Gravel);
    assert!(kind(260.0, -22.99) == SurfaceKind::Gravel && kind(260.0, -23.01) == SurfaceKind::Grass);
    // The strip goes round the kerb's outside where both are.
    assert!(kind(750.0, -18.99) == SurfaceKind::Gravel && kind(750.0, -19.01) == SurfaceKind::Grass);
    let gravel = ground(&track, 260.0, -15.0).surface;
    assert!(gravel.grip == 0.6 && gravel.rolling_resistance == 0.23);
}

#[test]
fn a_kerb_has_its_height_and_ramps() {
    let track = oval();
    // Above the ground without a kerb.
    let bare = parse_track(&without(OVAL, "kerbs")).unwrap();
    let height = |distance: f64, offset: f64| ground(&track, distance, offset).point.z - ground(&bare, distance, offset).point.z;
    assert!(height(270.0, 5.9) == 0.0 && is_near(height(270.0, 6.7), 0.06, 1e-9) && height(270.0, 7.01) == 0.0);
    // Half way up, at 0.3 of its width, and half way down again, at 0.875.
    assert!(is_near(height(270.0, 6.3), 0.03, 1e-6) && is_near(height(270.0, 6.875), 0.03, 1e-6));
    // The ramp at its start is 3 m long.
    assert!(is_near(height(241.5, 6.7), 0.03, 1e-6) && is_near(height(298.5, 6.7), 0.03, 1e-6));
    assert!(height(239.9, 6.7) == 0.0);
}

/// The slopes of the ground at a point, from its normal.
fn slopes(ground: &Ground) -> (f64, f64) {
    (-ground.normal.x / ground.normal.z, -ground.normal.y / ground.normal.z)
}

/// No step and no kink anywhere, and the normal is that of the heights: over all segments' joints, kerbs, the edges of
/// the asphalt, and where one stretch's land meets the next one's.
pub(super) fn check_smoothness(track: &Track, low: Vec3, high: Vec3, seed: u64) {
    const STEP: f64 = 1e-3;
    let mut dice = Dice(seed);
    for i in 0..60_000 {
        // Half of them on the road and its kerbs.
        let point = if i % 2 == 0 {
            vec3(dice.between(low.x, high.x), dice.between(low.y, high.y), 0.0)
        } else {
            beside(track, dice.between(0.0, track.info().length), dice.between(-8.0, 8.0))
        };
        let angle = dice.between(0.0, 6.3);
        let ahead = vec3(angle.cos(), angle.sin(), 0.0) * STEP;
        let mut near = Segment::UNKNOWN;
        let here = track.ground(point, &mut near);
        let there = track.ground(point + ahead, &mut near);
        let (a, b) = (slopes(&here), slopes(&there));
        // The greatest curvature is that of a kerb's fall: 6 * 0.06 / 0.25^2 = 5.8 per m, or 6 mm per m in one step.
        assert!((a.0 - b.0).abs() < 7.0 * STEP && (a.1 - b.1).abs() < 7.0 * STEP);
        // Where the curvature jumps, as at a kerb's edge, by up to 12 per m: 12 * step^2 / 8.
        let rise = 0.5 * ((a.0 + b.0) * ahead.x + (a.1 + b.1) * ahead.y);
        assert!((there.point.z - here.point.z - rise).abs() < 2e-6);
    }
}

#[test]
fn the_ground_has_no_steps_and_no_kinks() {
    check_smoothness(&oval(), vec3(-150.0, -80.0, 0.0), vec3(300.0, 200.0, 0.0), 4);
}

#[test]
fn the_ground_is_smooth_between_two_stretches() {
    check_smoothness(&parse_track(&hairpins(24.0, "")).unwrap(), vec3(-40.0, -30.0, 0.0), vec3(340.0, 60.0, 0.0), 5);
}

/// The oval, whose first bend leans to the left by the angle with this sine.
fn leaning(lean: f64) -> Track {
    parse_track(&OVAL.replace("6, 6, -0.10", &format!("6, 6, {}", -lean))).unwrap()
}

#[test]
fn behind_the_raised_edge_of_a_steep_bend_the_ground_stays_up() {
    let track = leaning(0.26);
    for distance in [220.0, 240.0, 280.0, 320.0, 340.0] {
        let edge = ground(&track, distance, -6.0).point.z;
        assert!(edge > 1.0);
        // Up to where the walls of such a bend are.
        for beside in 1..=30 {
            let height = ground(&track, distance, -6.0 - beside as f64).point.z;
            assert!(height > edge && height < edge + 4.0, "{distance} {beside}: {height} {edge}");
        }
        // Behind the lower edge it goes on down and gets level soon.
        let edge = ground(&track, distance, 6.0).point.z;
        for beside in 1..=30 {
            let height = ground(&track, distance, 6.0 + beside as f64).point.z;
            assert!(height < edge && height > edge - 1.7, "{distance} {beside}: {height} {edge}");
        }
    }
    // Not around the bend's centre, from which all of it is as near.
    check_smoothness(&track, vec3(150.0, -60.0, 0.0), vec3(350.0, 20.0, 0.0), 11);
}

/// The hairpins without the hill, whose first straight leans by 12 degrees, and the second one too or not at all.
fn leaning_pins(gap: f64, lean: f64, is_other_level: bool) -> Track {
    let level = hairpins(gap, "").replace(&format!(", {gap}, 1\n"), &format!(", {gap}, 0\n"));
    let rest = if is_other_level { format!("20, 5, 6, 0\n60, 5, 6, {lean}\n240, 5, 6, {lean}\n280, 5, 6, 0\n") } else { format!("0, 5, 6, {lean}\n") };
    parse_track(&level.replace("0, 5, 6, 0\n", &rest)).unwrap()
}

#[test]
fn where_another_stretch_is_near_the_ground_follows_both() {
    for lean in [0.21, -0.21f64] {
        // Both straights are higher between them, or lower. Up to the half of the way, 12 m from each.
        let track = leaning_pins(24.0, lean, false);
        let edge = ground(&track, 150.0, 5.0).point.z.abs();
        assert!(edge > 1.0);
        for offset in 6..12 {
            let height = ground(&track, 150.0, offset as f64).point.z * lean.signum();
            assert!(height > edge - 0.1 && height < edge + 1.0, "{lean} {offset}: {height} {edge}");
        }
        // Beside the level one, 40 m away, the ground stays near its height.
        let track = leaning_pins(40.0, lean, true);
        let beside = track.ground(vec3(150.0, 40.0 - 9.0, 0.0), &mut Segment::UNKNOWN.clone()).point.z;
        assert!(beside.abs() < 0.6, "{lean}: {beside}");
    }
}

#[test]
fn a_bend_that_leans_a_little_leaves_the_land_as_it_is() {
    // A little more than Kessel, the steepest bend of the game's own tracks.
    let (level, little, steep) = (leaning(0.0), leaning(0.125), leaning(0.26));
    let height = |track: &Track, distance: f64| track.ground(beside(&level, distance, -35.0), &mut Segment::UNKNOWN.clone()).point.z;
    for distance in [180.0, 230.0, 280.0, 330.0] {
        assert!(is_near(height(&level, distance), height(&little, distance), 1e-9));
    }
    assert!(height(&steep, 280.0) > height(&level, 280.0) + 1.0);
}

/// Right at the joints of the segments, from both sides.
#[test]
fn segments_join_up() {
    let track = oval();
    let line = &track.lay.line;
    for i in 0..line.pieces.len() {
        let next = (i + 1) % line.pieces.len();
        let (a, b) = (line.frame(i, line.step), line.frame(next, 0.0));
        for (one, other) in [
            (a.x, b.x),
            (a.y, b.y),
            (a.height, b.height),
            (a.climb, b.climb),
            (a.ahead_x, b.ahead_x),
            (a.curvature, b.curvature),
            (a.lean, b.lean),
            (a.lean_slope, b.lean_slope),
        ] {
            assert!((one - other).abs() < 1e-11);
        }
    }
}

#[test]
fn far_away_the_land_is_level() {
    let track = oval();
    let far = track.ground(vec3(2000.0, 900.0, 0.0), &mut Segment::UNKNOWN.clone());
    let further = track.ground(vec3(-1e8, 1e7, 0.0), &mut Segment::UNKNOWN.clone());
    assert!((far.normal - math::UP).length() < 1e-9 && further.normal == math::UP);
    assert!((far.point.z - further.point.z).abs() < 1e-9 && far.point.z > 0.0 && far.point.z < 1.0);
    assert!(far.surface.kind == SurfaceKind::Grass);
}
