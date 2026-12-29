use super::super::bumps::{Bumps, FADE};
use super::*;

/// Along a line across the tile.
fn spread(bumps: &Bumps, x_step: f64, y_step: f64) -> f64 {
    let (mut sum, mut squares) = (0.0, 0.0);
    const COUNT: usize = 6400;
    for i in 0..COUNT {
        let height = bumps.at(-31.0 + i as f64 * x_step, 17.3 + i as f64 * y_step).height;
        sum += height;
        squares += height * height;
    }
    let mean = sum / COUNT as f64;
    (squares / COUNT as f64 - mean * mean).sqrt()
}

/// By hand: 16e-8 m^2 times (20 - 0.5) m is the square of 1.77 mm.
#[test]
fn a_very_good_road_has_the_height_of_iso_8608() {
    for pattern in 1..4 {
        let bumps = Bumps::new(pattern, Vec::new());
        let mut mean = 0.0;
        for i in 0..8 {
            let angle = i as f64 * 0.4;
            mean += spread(&bumps, 0.11 * elementary::cos(angle), 0.11 * elementary::sin(angle)) / 8.0;
        }
        assert!(mean > 1.3e-3 && mean < 2.3e-3);
    }
}

#[test]
fn the_tile_has_no_seam_and_takes_any_number() {
    let bumps = Bumps::new(1, Vec::new());
    let (a, b) = (bumps.at(3.21, -5.4), bumps.at(3.21 - 128.0, -5.4 + 64.0));
    assert!((a.height - b.height).abs() < 1e-12 && (a.slope_x - b.slope_x).abs() < 1e-10);
    assert!((a.height - Bumps::new(2, Vec::new()).at(3.21, -5.4).height).abs() > 1e-6);
    for x in [0.0, 64.0, -1e-18, 1e6, -1e6, 63.999_999_999_999_99] {
        assert!(bumps.at(x, -x).height.abs() < 0.02);
    }
}

/// Smooth over the hill, and strong where the oval bends, is banked, and gets wider.
const ROWS: &str = "[bumps]\npattern = 3\ncolumns = distance, strength\n250, 1\n450, 0\n550, 0\n620, 1\n";

fn bumpy() -> Track {
    parse_track(&format!("{OVAL}{ROWS}")).unwrap()
}

/// The slopes are those of the heights everywhere, also where the bumps fade at the edge and grow along the lap. So no
/// place has a step, and what a wheel is told fits what it stands on.
#[test]
fn normals_fit_the_heights() {
    let (track, smooth) = (bumpy(), oval());
    let mut dice = Dice(31);
    let (mut highest, mut edge) = (0.0f64, 0);
    for _ in 0..20_000 {
        let distance = dice.between(0.0, track.info().length);
        let width = track.centre(distance).width_left;
        let offset = if dice.between(0.0, 1.0) < 0.5 { width - dice.between(0.0, FADE) } else { dice.between(-5.0, 5.0) };
        let point = beside(&track, distance, offset);
        // How far the bumps lift the ground.
        let rise = |x: f64, y: f64| {
            let at = point + vec3(x, y, 0.0);
            track.ground(at, &mut Segment::UNKNOWN.clone()).point.z - smooth.ground(at, &mut Segment::UNKNOWN.clone()).point.z
        };
        let ground = track.ground(point, &mut Segment::UNKNOWN.clone());
        let bare = smooth.ground(point, &mut Segment::UNKNOWN.clone());
        assert!(ground.base == bare.normal && ground.surface == bare.surface);
        let near = 1e-4;
        let by_x = (rise(near, 0.0) - rise(-near, 0.0)) / (2.0 * near);
        let by_y = (rise(0.0, near) - rise(0.0, -near)) / (2.0 * near);
        let slope = |normal: Vec3| (-normal.x / normal.z, -normal.y / normal.z);
        let (own, base) = (slope(ground.normal), slope(ground.base));
        assert!((own.0 - base.0 - by_x).abs() < 2e-5 && (own.1 - base.1 - by_y).abs() < 2e-5);
        highest = highest.max(rise(0.0, 0.0).abs());
        edge += (offset > width - FADE) as i32;
    }
    assert!(highest > 0.003 && highest < 0.01 && edge > 5_000);
}

#[test]
fn bumps_are_where_the_file_says() {
    let (track, smooth) = (bumpy(), oval());
    let mut dice = Dice(32);
    let mut mean = |from: f64, to: f64, offset: f64| {
        let mut squares = 0.0;
        for _ in 0..4000 {
            let point = beside(&track, dice.between(from, to), offset + dice.between(-1.0, 1.0));
            let near = || Segment::UNKNOWN;
            let rise = track.ground(point, &mut near()).point.z - smooth.ground(point, &mut near()).point.z;
            squares += rise * rise / 4000.0;
        }
        squares.sqrt()
    };
    let whole = mean(640.0, 1190.0, 0.0);
    assert!(whole > 1.3e-3 && whole < 2.3e-3);
    // None where the strength is 0, and none on the kerb, the grass and the gravel.
    assert!(mean(455.0, 545.0, 0.0) < 1e-6);
    assert!(mean(640.0, 1190.0, 14.0) == 0.0 && mean(640.0, 1190.0, -14.0) == 0.0);
    // A wheel is told of it too.
    let told = |distance: f64, offset: f64| track.under(beside(&track, distance, offset), &mut Segment::UNKNOWN.clone()).bumps;
    assert!((told(700.0, 0.0) - 1.0).abs() < 1e-3 && (told(350.0, 0.0) - 0.5).abs() < 1e-3 && told(500.0, 0.0) < 1e-3);
    let width = track.centre(700.0).width_left;
    assert!((told(700.0, width - 0.5 * FADE) - 0.5).abs() < 1e-3 && told(700.0, width + 0.01) == 0.0);
    // Half way it is half as strong.
    let half = mean(345.0, 355.0, 0.0);
    assert!(half > 0.25 * whole && half < 0.85 * whole);
}

#[test]
fn bad_bumps_are_refused() {
    let first = format!("{OVAL}{ROWS}").lines().position(|line| line == "[bumps]").unwrap() + 1;
    for (from, to, line, words) in [
        ("pattern = 3", "pattern = 0", 1, "pattern"),
        ("pattern = 3", "pattern = 1.5", 1, "whole"),
        ("450, 0\n", "450, 1.01\n", 4, "strength"),
        ("450, 0\n", "450, -0.01\n", 4, "strength"),
        ("550, 0\n", "570, 0\n", 5, "too fast"),
        ("550, 0\n", "440, 0\n", 5, "increase"),
        ("250, 1\n450, 0\n550, 0\n620, 1\n", "", 1, "row"),
    ] {
        let error = parse_track(&format!("{OVAL}{}", ROWS.replace(from, to))).unwrap_err();
        assert!(error.line == first + line && error.message.contains(words));
    }
}
