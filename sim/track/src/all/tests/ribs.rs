use super::shape::{check_smoothness, without};
use super::*;

const KERB: &str = "[kerbs]\ncolumns = from, to, side, width, height, ribs, pitch\n";

/// The oval with ribs all the way round on both sides: over the hill and the finish line, where the banking and the
/// asphalt's width change, and at every joint.
fn ribbed_oval() -> Track {
    let rows = "100, 100, 1, 1.2, 0.05, 0.008, 0.45\n30, 30, -1, 1.0, 0.04, 0.01, 0.6\n";
    parse_track(&format!("{}{KERB}{rows}", without(OVAL, "kerbs"))).unwrap()
}

/// Kerbs with ribs inside both hairpins, whose radius is 12 m, and across the finish line on the other side.
fn ribbed_pins(ribs: &str) -> Track {
    let kerbs = format!("{KERB}290, 350, 1, 1.0, 0.05, {ribs}\n630, 670, 1, 1.0, 0.05, {ribs}\n660, 25, -1, 1.5, 0.025, {ribs}\n");
    parse_track(&hairpins(24.0, &kerbs)).unwrap()
}

#[test]
fn ribs_have_no_steps_and_no_kinks() {
    check_smoothness(&ribbed_oval(), vec3(-150.0, -80.0, 0.0), vec3(300.0, 200.0, 0.0), 21);
    check_smoothness(&ribbed_pins("0.008, 0.45"), vec3(-40.0, -30.0, 0.0), vec3(340.0, 60.0, 0.0), 22);
}

/// Where the cubics of the count meet, and where a kerb that is the whole lap meets itself.
#[test]
fn the_count_of_ribs_joins_up() {
    for track in [ribbed_oval(), ribbed_pins("0.008, 0.45")] {
        for kerb in &track.lay.kerbs {
            let ribs = kerb.ribs.as_ref().unwrap();
            let whole = ribs.count(kerb.range.reach).0;
            assert!(ribs.count(0.0).0 == 0.0 && (whole - whole.round()).abs() < 1e-9 && whole > 20.0);
            let parts = (kerb.range.reach / 2.0).ceil();
            for i in 1..parts as usize {
                let joint = kerb.range.reach * i as f64 / parts;
                let (before, after) = (ribs.count(joint - 1e-9), ribs.count(joint + 1e-9));
                assert!((before.0 - after.0).abs() < 1e-7 && (before.1 - after.1).abs() < 1e-6);
            }
            if kerb.range.is_whole(track.info().length) {
                assert!((ribs.count(0.0).1 - ribs.count(kerb.range.reach).1).abs() < 1e-9);
            }
            // And back.
            for count in [0.25, 1.0, 7.75, whole - 0.5] {
                assert!((ribs.count(ribs.past(count)).0 - count).abs() < 1e-6);
            }
        }
    }
}

/// From top to top it is the same way everywhere, also inside a hairpin, where the centreline is twice as long.
#[test]
fn ribs_are_even_along_the_kerb() {
    let track = ribbed_pins("0.008, 0.45");
    for kerb in &track.lay.kerbs {
        let ribs = kerb.ribs.as_ref().unwrap();
        assert!((ribs.pitch - 0.45).abs() < 0.01);
        let sign = if kerb.side == 0 { 1.0 } else { -1.0 };
        let middle = |past: f64| {
            let distance = kerb.range.from + past;
            let centre = track.centre(distance);
            let edge = if kerb.side == 0 { centre.width_left } else { centre.width_right };
            beside(&track, distance, sign * (edge + 0.5 * kerb.width))
        };
        let tops = ribs.count(kerb.range.reach).0 as usize;
        for i in 0..tops - 1 {
            let (one, next) = (middle(ribs.past(i as f64 + 0.5)), middle(ribs.past(i as f64 + 1.5)));
            assert!(((next - one).length() / ribs.pitch - 1.0).abs() < 0.05);
        }
    }
}

/// Ribs lie half above the smooth kerb and half below it, and `base` is that kerb's normal.
#[test]
fn ribs_lie_on_the_smooth_kerb() {
    for (track, smooth) in [
        (ribbed_oval(), {
            let rows = "100, 100, 1, 1.2, 0.05, 0, 0\n30, 30, -1, 1.0, 0.04, 0, 0\n";
            parse_track(&format!("{}{KERB}{rows}", without(OVAL, "kerbs"))).unwrap()
        }),
        (ribbed_pins("0.008, 0.45"), ribbed_pins("0, 0")),
    ] {
        let mut dice = Dice(23);
        let (mut highest, mut lowest) = (0.0f64, 0.0f64);
        for _ in 0..40_000 {
            let point = beside(&track, dice.between(0.0, track.info().length), dice.between(-8.5, 8.5));
            // Each lookup starts afresh, since the last bits go by where it starts.
            let near = || Segment::UNKNOWN;
            let (own, bare) = (track.ground(point, &mut near()), smooth.ground(point, &mut near()));
            assert!(own.base == bare.normal && bare.base == bare.normal && own.surface == bare.surface);
            let under = track.under(point, &mut near());
            assert!(under.surface == own.surface && smooth.under(point, &mut near()).ribs == math::ZERO);
            let rise = own.point.z - bare.point.z;
            assert!(rise.abs() <= 0.5 * under.rib_height + 1e-12);
            if under.rib_height == 0.0 {
                assert!(own == bare);
            } else {
                assert!(own.surface.kind == SurfaceKind::Kerb);
            }
            highest = highest.max(rise);
            lowest = lowest.min(rise);
        }
        assert!(highest > 0.0039 && highest <= 0.005 && lowest < -0.0039 && lowest >= -0.005);
    }
}

#[test]
fn a_wheel_is_told_of_the_ribs_below_it() {
    let track = ribbed_pins("0.008, 0.45");
    let under = |distance: f64, offset: f64| track.under(beside(&track, distance, offset), &mut Segment::UNKNOWN.clone());
    // On the straight before the first hairpin, on the kerb's top, half way up it, and beside it.
    let top = under(296.0, 5.7);
    assert!((top.rib_height - 0.008).abs() < 1e-12 && (under(296.0, 5.3).rib_height - 0.004).abs() < 1e-9);
    assert!((top.ribs - vec3(1.0 / 0.45, 0.0, 0.0)).length() < 0.05);
    for offset in [4.99, 6.01, -6.5] {
        assert!(under(296.0, offset).rib_height == 0.0 && under(296.0, offset).ribs == math::ZERO);
    }
    // They begin with the kerb, which rises over 3 m.
    assert!((under(291.5, 5.7).rib_height - 0.004).abs() < 1e-9 && under(289.9, 5.7).rib_height == 0.0);
    // A step across one rib leads to the same place on the next.
    for distance in [300.0, 312.3, 320.0, 644.4, 661.0] {
        let here = beside(&track, distance, 5.65);
        let ribs = under(distance, 5.65).ribs;
        let there = here + ribs * (1.0 / ribs.dot(ribs));
        let slope = |point: Vec3| {
            let ground = track.ground(point, &mut Segment::UNKNOWN.clone());
            (ground.normal - ground.base).dot(ribs) / ribs.length()
        };
        assert!((slope(here) - slope(there)).abs() < 0.008);
    }
}

/// Whatever is in a row, it is refused or drives.
#[test]
fn damaged_rows_never_panic() {
    let row = "240, 300, 1, 1.0, 0.06, 0, 0";
    let own = "240, 300, 1, 1.0, 0.06, 0.008, 0.45";
    let letters = b"0123456789.,-e nx#";
    let mut dice = Dice(24);
    let mut good = 0;
    for _ in 0..600 {
        let mut text = Vec::from(own.as_bytes());
        for _ in 0..1 + dice.between(0.0, 3.0) as usize {
            let at = dice.between(0.0, text.len() as f64) as usize;
            text[at] = letters[dice.between(0.0, letters.len() as f64) as usize];
        }
        let Ok(track) = parse_track(&OVAL.replace(row, std::str::from_utf8(&text).unwrap())) else { continue };
        good += 1;
        for _ in 0..50 {
            let point = beside(&track, dice.between(0.0, 960.0), dice.between(5.0, 8.0));
            let ground = track.ground(point, &mut Segment::UNKNOWN.clone());
            let under = track.under(point, &mut Segment::UNKNOWN.clone());
            assert!(ground.point.is_finite() && (ground.normal.length() - 1.0).abs() < 1e-12);
            assert!((ground.base.length() - 1.0).abs() < 1e-12 && under.ribs.length() < 4.0);
            assert!(under.rib_height >= 0.0 && under.rib_height <= 0.015);
        }
    }
    assert!(good > 30 && good < 570);
}

/// What the light and the eye go by: each triangle looks up, each point of the mesh has the normal of the wheels' ground,
/// the blocks are red and white in turn, three ribs each and red first, and valleys are a quarter darker, less so where
/// the ribs fade.
#[test]
fn ribs_are_drawn_in_blocks_with_dark_valleys() {
    for track in [ribbed_oval(), ribbed_pins("0.008, 0.45")] {
        let length = track.info().length;
        let (pieces, colours) = picture::only_ribs(&track);
        let mut blocks = [0, 0];
        let mut darkest: f64 = 1.0;
        let place_of = |point: Vec3| {
            let mut near = Segment::UNKNOWN;
            track.place(point, &mut near).unwrap()
        };
        for piece in &pieces {
            let point = |index: u32| {
                let [x, y, z] = piece.shape.vertices[index as usize].position;
                piece.origin + vec3(x as f64, y as f64, z as f64)
            };
            for corners in piece.shape.indices.chunks(3) {
                let across = (point(corners[1]) - point(corners[0])).cross(point(corners[2]) - point(corners[0]));
                assert!(across.z > 0.0);
                let middle = (point(corners[0]) + point(corners[1]) + point(corners[2])) * (1.0 / 3.0);
                let place = place_of(middle);
                let side = if place.offset > 0.0 { 0 } else { 1 };
                let (segment, _) = track.lay.line.split(place.distance);
                let kerb = track.lay.kerb(segment, place.distance, side).unwrap();
                let ribs = kerb.ribs.as_ref().unwrap();
                // Of the kerb's ends, either may be a hair outside.
                let count = |distance: f64| {
                    let past = kerb.range.past(distance, length);
                    if past > kerb.range.reach { 0.0 } else { ribs.count(past).0 }
                };
                // A border between two blocks may lie 2 cm off, where the asphalt has its points.
                let blocks_so_far = count(place.distance) / 3.0;
                if (blocks_so_far - blocks_so_far.round()).abs() < 0.02 {
                    continue;
                }
                let block = blocks_so_far as usize % 2;
                blocks[block] += 1;
                for &corner in corners {
                    let at = point(corner);
                    let vertex = &piece.shape.vertices[corner as usize];
                    let mut near = Segment::UNKNOWN;
                    let normal = track.ground(at, &mut near).normal;
                    let [x, y, z] = vertex.normal;
                    assert!((vec3(x as f64, y as f64, z as f64) - normal).length() < 0.01);
                    let height = track.under(at, &mut near).rib_height;
                    let distance = place_of(at).distance;
                    let valley = 1.0 - surface::wave(count(distance)).0;
                    let depth = valley * height / ribs.height;
                    let shade = 1.0 - 0.12 * depth;
                    darkest = darkest.min(shade);
                    let open = (vertex.surface >> 8) as f64 / 255.0;
                    assert!((open - (1.0 - 0.45 * depth)).abs() < 0.03);
                    for part in 0..3 {
                        assert!((vertex.colour[part] as f64 - shade * colours[block][part]).abs() < 0.01);
                    }
                }
            }
        }
        assert!(blocks[0] > 1000 && blocks[1] > 1000 && darkest < 0.89);
    }
}
