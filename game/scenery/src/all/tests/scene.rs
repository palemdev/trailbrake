use super::*;
use crate::all::scene::Barrier;
use math::ZERO;
use tb_types::{Finish, Material};

const LENGTH: f64 = 900.0;

fn scene_of(text: &str) -> Scene {
    read_scene(text, LENGTH).unwrap()
}

/// What an oval has with all kinds of things beside it. `oval()` has walls on both sides.
pub(super) const FULL: &str = "\
[signs]
name = Oval
[barriers]
columns = from, to, side, kind
700, 300, 1, 1
100, 200, 1, 2
400, 500, -1, 1
550, 600, -1, 2
[fences]
columns = from, to, side, height
0, 300, 1, 3
0, 300, -1, 3
[boards]
columns = from, to, side, up
20, 90, -1, 0
20, 90, 1, 1.2
[pits]
columns = from, to, side, floors
0, 900, 1, 2
[marshals]
columns = at, side
50, 1
120, -1
[masts]
columns = at, side
60, -1
[bridges]
columns = at
150
[vines]
columns = from, to, side, offset, depth, turn
520, 620, -1, 20, 40, 10
[banks]
columns = from, to, side, height, wide
500, 640, -1, 8, 30
500, 640, 1, 6, 4
[trees]
columns = from, to, side, offset, depth, density
520, 620, 1, 18, 10, 0.05
[chapels]
columns = at, side, offset, turn, size
560, -1, 90, 90, 1.5
[ground]
paved = 40
[houses]
columns = from, to, side, offset, depth, floors, style
100, 240, -1, 6, 11, 3, 1
640, 720, -1, 6, 16, 4, 2
640, 700, 1, 6, 20, 1, 3
[quarters]
columns = from, to, side, kind
100, 180, -1, 5
[lanes]
columns = at, side, wide, deep
200, -1, 8, 30
[landmarks]
columns = x, y, turn, size, kind
140, -90, 10, 1, 1
100, -90, 20, 1, 2
60, -130, 30, 1, 3
100, -140, 40, 1, 4
20, -92, 50, 1, 5
0, -92, 60, 1, 6
20, -130, 70, 1, 7
[lamps]
columns = from, to, side, step
0, 300, -1, 40
[shores]
columns = x, y, out
0, -110, -90
400, 0, 20
";

#[test]
fn a_stretch_may_go_over_the_line_and_the_last_row_counts() {
    let scene = scene_of(FULL);
    for (distance, side, kind) in [
        (800.0, 0, Barrier::Rail),
        (50.0, 0, Barrier::Rail),
        (150.0, 0, Barrier::Tyres),
        (250.0, 0, Barrier::Rail),
        (350.0, 0, Barrier::Concrete),
        (150.0, 1, Barrier::Concrete),
        (450.0, 1, Barrier::Rail),
    ] {
        assert!(scene.barrier(distance, side, LENGTH) == kind);
    }
}

#[test]
fn a_mistake_in_a_scene_is_told_with_its_line() {
    let file = |row: &str| format!("[barriers]\ncolumns = from, to, side, kind\n{row}\n");
    for row in ["-1, 5, 1, 1", "0, 901, 1, 1", "0, 5, 0, 1", "0, 5, 1, 3", "0, 5, 1, 1.5", "nan, 5, 1, 1"] {
        assert!(read_scene(&file(row), LENGTH).unwrap_err().line == 3);
    }
    assert!(read_scene("[walls]\ncolumns = from\n1\n", LENGTH).is_err());
    assert!(scene_of("").barriers.is_empty());
    // A file with too many would take forever to build.
    assert!(read_scene(&file(&"0, 5, 1, 1\n".repeat(201)), LENGTH).unwrap_err().line == 203);
    let boards = |count: usize| format!("[boards]\ncolumns = from, to, side, up\n{}", "0, 900, 1, 2\n".repeat(count));
    assert!(read_scene(&boards(3), LENGTH).is_ok() && read_scene(&boards(4), LENGTH).is_err());
}

/// The gantry over the start of one track once had the other's name.
#[test]
fn the_boards_of_each_shipped_track_have_its_name() {
    for (track, scene) in [
        (include_str!("falkenbruch.track"), include_str!("falkenbruch.scene")),
        (include_str!("rabenkamm.track"), include_str!("rabenkamm.scene")),
        (include_str!("moewenkai.track"), include_str!("moewenkai.scene")),
    ] {
        let length = parse_track(track).unwrap().info().length;
        let name = read_scene(scene, length).unwrap().name;
        assert!(!name.is_empty() && track.contains(&format!("\nname = {name}\n")), "{name}");
    }
    let scene = |name: &str| read_scene(&format!("[signs]\nname = {name}\n"), LENGTH);
    assert!(scene("Am Öden See").is_ok() && scene("").is_err());
    // The last one is an O and a mark that belongs to it.
    for name in ["Kurs 2", "Süd-Kurs", "Straße", &"a".repeat(25), "O\u{308}d"] {
        assert!(scene(name).unwrap_err().line == 2);
    }
}

/// Each number of a row in turn is one that it can't be. The first row is good, so all others are wrong for this alone.
#[test]
fn land_that_cannot_be_is_told_with_its_line() {
    for (section, columns, good, bad) in [
        ("vines", "from, to, side, offset, depth, turn", "0, 100, 1, 20, 40, 10", &["-1", "901", "0", "4", "301", "61"][..]),
        ("banks", "from, to, side, height, wide", "0, 100, 1, 8, 30", &["-1", "901", "0", "31", "1"]),
        ("trees", "from, to, side, offset, depth, density", "0, 100, 1, 20, 40, 0.1", &["-1", "901", "0", "1", "501", "1.1"]),
        ("chapels", "at, side, offset, turn, size", "10, 1, 90, 90, 1.5", &["901", "2", "9", "361", "3.1"]),
        ("houses", "from, to, side, offset, depth, floors, style", "0, 100, 1, 5, 11, 3, 1", &["-1", "901", "0", "2", "41", "1.5", "13"]),
        ("quarters", "from, to, side, kind", "0, 100, 1, 8", &["-1", "901", "0", "9"]),
        ("lanes", "at, side, wide, deep", "10, 1, 8, 40", &["901", "0", "2", "9"]),
        ("landmarks", "x, y, turn, size, kind", "10, 20, 90, 1, 7", &["5001", "-5001", "361", "0.2", "16"]),
        ("lamps", "from, to, side, step", "0, 100, 1, 30", &["-1", "901", "0", "7"]),
        ("shores", "x, y, out", "0, -40, -90", &["5001", "-5001", "361"]),
    ] {
        let read = |rows: &str| read_scene(&format!("[{section}]\ncolumns = {columns}\n{good}\n{rows}\n"), LENGTH);
        assert!(read("").is_ok());
        for (i, one) in bad.iter().enumerate() {
            for word in [*one, "nan", "inf"] {
                let mut parts: Vec<&str> = good.split(", ").collect();
                parts[i] = word;
                assert!(read(&parts.join(", ")).unwrap_err().line == 4, "{section} {parts:?}");
            }
        }
    }
    let lines = |text: &str, row: &str, count: usize| read_scene(&format!("{text}\n{}", row.repeat(count)), LENGTH);
    let houses = "[houses]\ncolumns = from, to, side, offset, depth, floors, style";
    assert!(lines(houses, "0, 900, 1, 5, 11, 3, 1\n", 6).is_ok() && lines(houses, "0, 900, 1, 5, 11, 3, 1\n", 7).unwrap_err().line == 9);
    assert!(lines("[shores]\ncolumns = x, y, out", "0, 0, 0\n", 5).unwrap_err().line == 7);
    let lamps = "[lamps]\ncolumns = from, to, side, step";
    assert!(lines(lamps, "0, 900, 1, 8\n", 8).is_ok() && lines(lamps, "0, 900, 1, 8\n", 9).unwrap_err().line == 11);
    // Too many would take forever.
    let vines = "[vines]\ncolumns = from, to, side, offset, depth, turn\n";
    assert!(read_scene(&format!("{vines}0, 501, 1, 20, 40, 10\n"), LENGTH).unwrap_err().line == 3);
    // Short fields in a bend fan out, so each counts with the land around it.
    assert!(read_scene(&format!("{vines}{}", "0, 5, 1, 5, 295, 0\n".repeat(9)), LENGTH).unwrap_err().line == 11);
    let banks = "[banks]\ncolumns = from, to, side, height, wide\n";
    assert!(read_scene(&format!("{banks}{}", "0, 900, 1, 8, 30\n".repeat(3)), LENGTH).unwrap_err().line == 5);
    assert!(read_scene(&format!("{banks}{}", "0, 50, 1, 8, 30\n".repeat(3)), LENGTH).is_ok());
    assert!(read_scene(&format!("{banks}{}", "0, 50, 1, 8, 30\n".repeat(4)), LENGTH).is_err());
}

/// No ground is left beyond a shore, and it goes up to there.
#[test]
fn the_land_ends_at_the_shores() {
    let track = oval();
    let scene = read_scene(FULL, track.info().length).unwrap();
    let kinds = [Material::Grass, Material::Paving, Material::Gravel];
    let (mut most, mut least) = (f64::NEG_INFINITY, f64::INFINITY);
    for piece in super::pieces(&track, &scene) {
        for vertex in &piece.shape.vertices {
            // The woods and hills at the horizon stand upright, and some of them on the far side of the sea.
            if vertex.normal().z > 0.5 && kinds.iter().any(|&kind| kind as u32 == vertex.surface & 255) {
                let place = piece.origin + vec3(vertex.position[0] as f64, vertex.position[1] as f64, 0.0);
                let inland = sea::inland(&scene.shores, place.x, place.y);
                least = least.min(inland);
                most = most.max(if inland < 0.1 { 1.0 } else { 0.0 });
            }
        }
    }
    assert!(least > -0.01 && most == 1.0);
}

/// What a shore leaves of a square, by its area: a triangle that it crosses gives one corner or two.
#[test]
fn a_shore_cuts_through_triangles() {
    let shore = |x: f64, y: f64, turn: f64| {
        let scene = read_scene(&format!("[shores]\ncolumns = x, y, out\n{x}, {y}, {turn}\n"), LENGTH).unwrap();
        scene.shores
    };
    for (x, y, turn, area) in [(3.0, 0.0, 0.0, 30.0), (3.0, 0.0, 180.0, 70.0), (0.0, 8.0, 90.0, 80.0), (5.0, 5.0, 45.0, 50.0), (-1.0, 0.0, 0.0, 0.0)] {
        let mut builder = Builder::new();
        builder.face(&[ZERO, vec3(10.0, 0.0, 0.0), vec3(10.0, 10.0, 0.0), vec3(0.0, 10.0, 0.0)], Finish::new(Material::Grass, [0.5; 3]));
        builder.cut(&shore(x, y, turn));
        let mut pieces = Vec::new();
        builder.finish(&mut pieces);
        let mut left = 0.0;
        for piece in &pieces {
            for corners in piece.shape.indices.chunks(3) {
                let at = |i: usize| {
                    let [x, y, z] = piece.shape.vertices[corners[i] as usize].position;
                    vec3(x as f64, y as f64, z as f64)
                };
                left += 0.5 * (at(1) - at(0)).cross(at(2) - at(0)).z;
            }
        }
        assert!((left - area).abs() < 1e-3);
    }
}

/// Kits make the beach beside the huts, on the left from 2750 to 2955 m, and the quay's edge goes only there.
#[test]
fn the_quay_goes_with_the_beach() {
    let track = parse_track(include_str!("moewenkai.track")).unwrap();
    let scene = read_scene(include_str!("moewenkai.scene"), track.info().length).unwrap();
    let mut pieces = Vec::new();
    sea::sea(&track.parts(), &scene, &mut pieces);
    let mut count = 0;
    for piece in &pieces {
        for (corners, _) in piece.shape.indices.chunks_exact(3).zip(piece.parts()).filter(|(_, part)| *part == Part::HUTS) {
            let [x, y, z] = piece.shape.vertices[corners[0] as usize].position.map(|part| part as f64);
            let at = track.place(piece.origin + vec3(x, y, z), &mut Segment::UNKNOWN.clone()).unwrap();
            assert!(at.offset > 0.0 && (2715.0..2990.0).contains(&at.distance), "{at:?}");
            count += 1;
        }
    }
    // Four of the edge each 12 m. This shore happens to have no bollards: each would be right between two pieces of its edge.
    assert!((60..90).contains(&count), "{count}");
}

/// Houses stand behind the walls of whichever road is near, on land, and with some room.
#[test]
fn houses_stand_clear_of_roads_and_the_sea() {
    let track = parse_track(include_str!("moewenkai.track")).unwrap();
    let mut scene = read_scene(include_str!("moewenkai.scene"), track.info().length).unwrap();
    let mut pieces = Vec::new();
    town::houses(&track.parts(), &scene, true, &mut pieces);
    harbour::lamps(&track.parts(), &scene, &mut pieces);
    let mut count = 0;
    for piece in &pieces {
        for vertex in &piece.shape.vertices {
            let place = piece.origin + vec3(vertex.position[0] as f64, vertex.position[1] as f64, vertex.position[2] as f64);
            let at = track.place(place, &mut Segment::UNKNOWN.clone()).unwrap();
            let [left, right] = track.walls(at.distance);
            // An awning reaches out over the pavement, and a warehouse's beam.
            assert!(at.offset > left.unwrap() + 1.0 || -at.offset > right.unwrap() + 1.0, "{place:?} at {} m", at.distance);
            assert!(sea::inland(&scene.shores, place.x, place.y) > 1.0);
            count += 1;
        }
    }
    // Each row has some, and no more are left out than when the town was drawn and looked at.
    let lots = town::lots(&track.parts(), &scene);
    assert!((0..scene.houses.len() + scene.lanes.len()).all(|row| lots.iter().any(|lot| lot.row == row)));
    assert!(lots.len() > 900 && count > 800_000, "{} houses, {count} corners", lots.len());
    // Lanes and gaps don't let a driver look across the inside of a corner: from 2192 to 2220 m one sees about
    // as far into Speicher as when all rows were closed.
    let line = &track.parts().lay.line;
    let inner: Vec<_> = lots.iter().filter(|lot| !lot.is_garden()).map(|lot| lot.plot).collect();
    for from in (2192..=2220).step_by(4) {
        let eye = track.centre(from as f64).position;
        let is_hidden = |ahead: f64| {
            let way = track.centre(line.wrapped(from as f64 + ahead)).position - eye;
            (1..100).any(|i| !plots::is_free(&inner, eye.x + way.x * 0.01 * i as f64, eye.y + way.y * 0.01 * i as f64, 0.0))
        };
        let sight = (1..60).map(|i| 2.0 * i as f64).find(|&ahead| is_hidden(ahead)).unwrap_or(120.0);
        let most = if from < 2220 { 66.0 } else { 72.0 };
        assert!(sight <= most, "from {from} m one sees {sight} m");
    }
    // Nothing cuts into anything else by more than neighbours in a bend may, and no tree grows through a roof.
    let [plots, lawns] = plots::all(&track.parts(), &scene);
    assert!(!lawns.is_empty());
    let whole: Vec<_> = plots.iter().chain(&lawns).collect();
    for (i, plot) in whole.iter().enumerate() {
        assert!(whole[..i].iter().all(|other| plot.overlap(other) < 0.4));
    }
    let planted = [town::square_trees(&track.parts(), &scene, &plots).len(), town::park_trees(&track.parts(), &scene, &plots).len()];
    assert!(planted[0] >= 6 && planted[1] >= 25, "{planted:?}");
    let trees = crate::all::trees::grown(&track.parts(), &scene);
    assert!(trees.len() > 1000 && trees.iter().all(|tree| plots::is_free(&plots, tree.foot.x, tree.foot.y, 2.9)));
    // The cathedral's oaks are larger. Those without room are left out, but not all of them.
    let oaks = country::chapel_trees(&track.parts(), &scene, &Terraces::new(&track.parts(), &scene), &plots);
    assert!(!oaks.is_empty() && oaks.iter().all(|oak| plots::is_free(&plots, oak.foot.x, oak.foot.y, 0.5 * crate::all::trees::reach(oak))));
    // Without room for it, a landmark or the cathedral would be left out, and nobody told.
    let mut windows = Vec::new();
    for landmark in std::mem::take(&mut scene.landmarks) {
        scene.landmarks = vec![landmark];
        let mut built = Vec::new();
        harbour::landmarks(&track.parts(), &scene, &mut built);
        assert!(!built.is_empty());
        // A kit's window hangs before the glass whose place it takes, and looks away from the building.
        for (piece, old) in built.iter().flat_map(|piece| piece.old.iter().filter(|old| old.part == Part::WINDOWS).map(move |old| (piece, old))) {
            let middle = old.foot + math::UP * (0.5 * old.size[1]);
            let is_there = piece.shape.indices.chunks_exact(3).zip(piece.parts()).filter(|(_, part)| *part == Part::WINDOWS).any(|(corners, _)| {
                let [a, b, c] = [0, 1, 2].map(|i| piece.shape.vertices[corners[i] as usize].position.map(|part| part as f64));
                let way = piece.origin + vec3(a[0] + b[0] + c[0], a[1] + b[1] + c[1], a[2] + b[2] + c[2]) * (1.0 / 3.0) - middle;
                way.length() < 0.5 * old.size[0].max(old.size[1])
            });
            assert!(is_there && old.building != "" && old.house.is_some_and(|(number, _)| number >= LANDMARKS), "{old:?}");
            windows.push((old.building, old.house.map_or(0, |(_, side)| side)));
        }
        // Nor may a large one reach into a road, or one on land into the sea.
        for spot in harbour::plots(&track.parts(), &scene).iter().flat_map(|plot| plot.spots()) {
            let is_clear = crate::all::trees::has_room_for_house(&track.parts(), spot.x, spot.y, 1.0) && sea::inland(&scene.shores, spot.x, spot.y) > 0.5;
            assert!(is_clear, "{:?} at {spot:?}", scene.landmarks);
        }
    }
    for (building, least) in [("lighthouse", 4), ("castle", 40), ("town hall", 60), ("customs house", 60), ("hotel", 200), ("silos", 60), ("pier", 20), ("tower", 24)] {
        let mine = windows.iter().filter(|one| one.0 == building).count();
        assert!(mine >= least, "{mine} windows of the {building}");
    }
    let mut chapels = Vec::new();
    country::chapels(&track.parts(), &scene, &mut chapels);
    assert!(chapels.len() >= scene.chapels.len());
    // Its windows go with a kit for windows, and with one for all of it.
    let arches = chapels.iter().flat_map(|piece| piece.parts()).filter(|part| *part == Part::CHAPEL | Part::WINDOWS).count();
    assert!(arches > 0 && chapels.iter().flat_map(|piece| &piece.old).filter(|old| old.kind == "arch").count() == 10);
}

/// They end before the houses that stand back to back with the road's own, so none is beside them, only at the end.
#[test]
fn a_short_lane_has_houses_at_its_end_alone() {
    let track = oval();
    let scene = |deep: f64| {
        let rows = "[houses]\ncolumns = from, to, side, offset, depth, floors, style\n100, 240, -1, 60, 11, 3, 1\n100, 240, -1, 5, 11, 3, 1\n";
        scene_of(&format!("{rows}[lanes]\ncolumns = at, side, wide, deep\n170, -1, 8, {deep}\n"))
    };
    let count = |deep: f64| town::lots(&track.parts(), &scene(deep)).iter().filter(|lot| lot.row == 2).count();
    assert!((1..=4).contains(&count(10.0)) && count(45.0) >= 6, "{} and {}", count(10.0), count(45.0));
    let lanes = "[lanes]\ncolumns = at, side, wide, deep\n";
    assert!(read_scene(&format!("{lanes}{}", "170, -1, 8, 100\n".repeat(9)), LENGTH).is_ok());
    assert!(read_scene(&format!("{lanes}{}", "170, -1, 8, 100\n".repeat(10)), LENGTH).unwrap_err().line == 12);
}

#[test]
fn a_chapel_needs_room() {
    let track = oval();
    for (offset, count) in [(90, 1), (10, 0)] {
        let scene = read_scene(&format!("[chapels]\ncolumns = at, side, offset, turn, size\n560, -1, {offset}, 90, 1\n"), LENGTH).unwrap();
        let mut pieces = Vec::new();
        country::chapels(&track.parts(), &scene, &mut pieces);
        assert!(pieces.len() == count);
    }
}

/// A bank rises behind the wall alone, and what grows there stands on it.
#[test]
fn trees_stand_on_banks_and_wheels_never_do() {
    let track = oval();
    let scene = read_scene(FULL, track.info().length).unwrap();
    let length = track.info().length;
    let height = |distance: f64, offset: f64| {
        let place = super::beside(&track, distance, offset);
        (country::land(&track.parts(), &scene, place.x, place.y) - country::ground(&track.parts(), place.x, place.y)).z
    };
    let mut distance = 0.0;
    while distance < length {
        for (side, wall) in [1.0, -1.0].into_iter().zip(track.walls(distance)) {
            for share in [0.0, 0.5, 0.9, 1.0] {
                assert!(height(distance, side * share * wall.unwrap_or(20.0)) == 0.0);
            }
        }
        distance += 5.0;
    }
    let [left, right] = track.walls(570.0).map(|wall| wall.unwrap());
    assert!((height(570.0, -right - 31.0) - 8.0).abs() < 1.0 && height(570.0, left + 5.0) > 3.0 && height(300.0, left + 5.0) == 0.0);
    let mut higher = 0;
    let terraces = Terraces::new(&track.parts(), &scene);
    for tree in trees(&track, &scene) {
        let ground = track.ground(tree.foot, &mut Segment::UNKNOWN.clone()).point.z;
        let land = terraces.land(&track.parts(), &scene, tree.foot.x, tree.foot.y).z;
        assert!((tree.foot.z - land).abs() < 0.02);
        higher += (land - ground > 2.0) as usize;
    }
    assert!(higher > 5);
}

/// An oval whose hill is five times as high, with landmarks and a chapel on it, and a stand outside a bend that leans
/// outwards.
fn steep_hill() -> (Track, &'static str) {
    let text = OVAL.replace("6, 6, -0.10", "6, 6, 0.10").replace("10, 90, -1, 15, 12, 8", "10, 90, -1, 15, 12, 8\n250, 310, -1, 34, 16, 8");
    // The hill is five times as high.
    let steeper = |line: &str| match line.split(", ").map(str::parse::<f64>).collect::<Result<Vec<f64>, _>>() {
        Ok(point) if point.len() == 3 => format!("{}, {}, {}\n", point[0], point[1], 5.0 * point[2]),
        _ => format!("{line}\n"),
    };
    let track = parse_track(&text.lines().map(steeper).collect::<String>()).unwrap();
    (track, "[chapels]\ncolumns = at, side, offset, turn, size\n570, -1, 60, 90, 2\n[landmarks]\ncolumns = x, y, turn, size, kind\n110, 150, 0, 2, 6\n75, 150, 20, 2, 2\n")
}

/// Landmarks and a chapel on a hill, and a stand outside a bend that leans outwards: each has earth below all of it, and
/// where cars get there is none.
#[test]
fn nothing_hangs_over_a_slope() {
    let (track, hill) = steep_hill();
    let length = track.info().length;
    let scene = read_scene(hill, length).unwrap();
    let parts = track.parts();
    let terraces = Terraces::new(&parts, &scene);
    let mut slabs = stands::slabs(&parts);
    let stands = slabs.len();
    slabs.extend(country::slabs(&parts, &scene));
    slabs.extend(harbour::slabs(&parts, &scene));
    assert!(slabs.len() == stands + 3);
    let mut most: f64 = 0.0;
    for (number, slab) in slabs.iter().enumerate() {
        for spot in slab.plot.spots() {
            let land = terraces.land(&parts, &scene, spot.x, spot.y).z;
            let gap = slab.high_at(spot.x, spot.y) - land;
            assert!(gap < slab.deep + 0.01, "{number}: {gap}");
            most = most.max(land - country::land(&parts, &scene, spot.x, spot.y).z);
        }
    }
    assert!(most > 1.0, "{most}");
    let mut distance = 0.0;
    while distance < length {
        for (side, wall) in [1.0, -1.0].into_iter().zip(track.walls(distance)) {
            for share in [0.0, 0.5, 0.9, 1.0] {
                let place = super::beside(&track, distance, side * share * wall.unwrap_or(40.0));
                let rise = terraces.land(&parts, &scene, place.x, place.y).z - country::ground(&parts, place.x, place.y).z;
                assert!(rise == 0.0, "{distance} {rise}");
            }
        }
        distance += 5.0;
    }
}

/// The same hill with containers close behind a wall, and once more as a town with a quay. What is drawn
/// of the earth, and not only its height at a place, stays behind the walls, on land and off the ground where boards
/// and lamps stand and where houses do. It is as high as trees on it stand, and in a town it is paved.
#[test]
fn drawn_earth_ends_before_walls_houses_and_the_sea() {
    let (track, hill) = steep_hill();
    let parts = track.parts();
    for (more, material) in [("", Material::Dirt), ("[ground]\npaved = 90\n[shores]\ncolumns = x, y, out\n0, 160, 90\n[houses]\ncolumns = from, to, side, offset, depth, floors, style\n400, 590, -1, 20, 8, 2, 1\n", Material::Paving)] {
        let scene = read_scene(&format!("{hill}140, 124, 0, 1, 6\n{more}"), track.info().length).unwrap();
        let terraces = Terraces::new(&parts, &scene);
        let mut pieces = Vec::new();
        crate::all::terraces::terraces(&parts, &scene, &Stations::new(&parts, &scene), &terraces, &mut pieces);
        let houses = town::lots(&parts, &scene);
        assert!(houses.is_empty() == (scene.paved == 0.0));
        let mut above = 0;
        // Beside the road all of it is paved.
        assert!(scene.paved == 0.0 || pieces.iter().any(|piece| piece.shape.vertices.iter().any(|vertex| vertex.surface >> 24 == 255)));
        for piece in &pieces {
            let point = |index: u32| {
                let [x, y, z] = piece.shape.vertices[index as usize].position;
                piece.origin + vec3(x as f64, y as f64, z as f64)
            };
            assert!(piece.shape.vertices.iter().all(|vertex| (vertex.surface >> 16) & 255 == material as u32));
            for index in 0..piece.shape.vertices.len() {
                let place = point(index as u32);
                let high = terraces.land(&parts, &scene, place.x, place.y).z;
                assert!(high - country::land(&parts, &scene, place.x, place.y).z < 0.11 || (place.z - high).abs() < 0.02);
            }
            for corners in piece.shape.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|i| point(corners[i]));
                // Points all over the triangle, also at its corners.
                for i in 0..5 {
                    for j in 0..5 - i {
                        let place = a + (b - a) * (i as f64 / 4.0) + (c - a) * (j as f64 / 4.0);
                        if place.z < country::land(&parts, &scene, place.x, place.y).z {
                            continue;
                        }
                        above += 1;
                        let behind = country::behind_wall(&parts, place.x, place.y);
                        assert!(behind > 3.3, "{behind} m behind a wall");
                        assert!(sea::inland(&scene.shores, place.x, place.y) > 0.5);
                        assert!(houses.iter().all(|house| house.plot.away(place.x, place.y) > 0.5));
                    }
                }
            }
        }
        assert!(above > 1000, "{above}");
    }
}

/// On ground that is even enough for its foot, a landmark stands as high as in its middle. Only on a slope it is lifted, and
/// not close behind a wall, where no earth would fill the gap.
#[test]
fn landmarks_are_lifted_only_on_a_slope() {
    let (track, _) = steep_hill();
    let parts = track.parts();
    for (y, kind, is_lifted) in [(150, 1, false), (150, 5, false), (150, 6, true), (126, 6, false)] {
        let scene = read_scene(&format!("[landmarks]\ncolumns = x, y, turn, size, kind\n140, {y}, 0, 1, {kind}\n"), track.info().length).unwrap();
        let [slab] = &harbour::slabs(&parts, &scene)[..] else { panic!() };
        let middle = slab.plot.middle;
        assert!((middle.z > country::ground(&parts, middle.x, middle.y).z) == is_lifted, "{y} {kind}");
    }
}

/// Without sheets, people would be solid squares.
#[test]
fn what_needs_a_sheet_can_be_left_out() {
    let track = oval();
    let mut pieces = pieces(&track, &Scene::default());
    let count = pieces.len();
    leave_out_sheets(&mut pieces);
    assert!(pieces.len() < count && pieces.iter().all(|piece| piece.flags & Draw::LEAVES == 0));
}

/// Boards are 4 m wide, and in a bend a metre of the road is longer or shorter where they stand.
#[test]
fn boards_stand_side_by_side_also_in_a_bend() {
    let read = |rows: &str, track: &Track| {
        let text = format!("[boards]\ncolumns = from, to, side, up\n{rows}");
        read_scene(&text, track.parts().lay.line.length).unwrap()
    };
    let walls = "[walls]\ncolumns = from, to, side, offset, height\n0, 600, 1, 9, 1\n0, 600, -1, 14, 1\n";
    let track = parse_track(&hairpins(30.0, walls)).unwrap();
    for along in &read("280, 380, 1, 1\n280, 380, -1, 1\n", &track).boards {
        let middles = signs::middles(&track.parts(), along, 1.5);
        assert!(middles.len() > 10);
        let places: Vec<Vec3> = middles.iter().map(|&at| signs::behind_wall(&track.parts(), at, along.side, 1.5).unwrap()).collect();
        // Straight from one to the next, which is 4.25 m along a bend of 4.5 m at least.
        assert!(places.windows(2).all(|two| (4.09..4.26).contains(&(two[1] - two[0]).length())));
    }
    // A row of 4 m has room for just one, also where a wall begins, as at 400 and 890 m. The oval's straights bend a little.
    let track = oval();
    for from in [400, 500, 890] {
        let mut pieces = Vec::new();
        signs::boards(&track.parts(), &read(&format!("{from}, {}, 1, 1\n", from + 4), &track), &mut pieces);
        // The picture, and what holds it.
        assert!(pieces.len() == 2 && pieces.iter().any(|piece| piece.flags & Draw::LEAVES != 0 && piece.shape.vertices.len() == 4));
    }
}

/// A house right behind another one isn't seen, and one that looks over it is.
#[test]
fn a_house_hides_what_is_behind_it() {
    let track = oval();
    let line = &track.parts().lay.line;
    let frame = line.frame_at(100.0);
    // Outside of the oval, which turns to the left, so that all of the road is in front.
    let out = vec3(-frame.ahead_y, frame.ahead_x, 0.0);
    let along = vec3(frame.ahead_x, frame.ahead_y, 0.0);
    let at = |away: f64| vec3(frame.x, frame.y, frame.height) - out * away;
    let block = |away: f64, long: f64| sight::Block { middle: at(away), sides: [along * long, out * 5.0], top: frame.height + 10.0 };
    let sight = sight::Sight::new(line, vec![block(20.0, 2000.0), block(40.0, 5.0)]);
    let sees = |own: usize, away: f64, high: f64| sight.sees(own, at(away), along * 5.0, out, high);
    assert!(sees(0, 15.0, 10.0) && !sees(1, 35.0, 10.0) && sees(1, 35.0, 60.0));
}
