use super::*;
use tb_types::Material;

/// Triangles by the squares of the map that they touch.
struct Map {
    triangles: Vec<[Vec3; 3]>,
    squares: Vec<Vec<u32>>,
    low: Vec3,
    columns: usize,
    rows: usize,
}

const SQUARE: f64 = 10.0;

impl Map {
    fn new(pieces: &[Piece], low: Vec3, high: Vec3) -> Map {
        let columns = ((high.x - low.x) / SQUARE) as usize + 1;
        let rows = ((high.y - low.y) / SQUARE) as usize + 1;
        let mut map = Map { triangles: Vec::new(), squares: vec![Vec::new(); columns * rows], low, columns, rows };
        for piece in pieces {
            let point = |index: u32| {
                let [x, y, z] = piece.shape.vertices[index as usize].position;
                piece.origin + vec3(x as f64, y as f64, z as f64)
            };
            for corners in piece.shape.indices.chunks(3) {
                let [a, b, c] = [point(corners[0]), point(corners[1]), point(corners[2])];
                let number = map.triangles.len() as u32;
                map.triangles.push([a, b, c]);
                let from = |x: f64, low: f64| (((x - low) / SQUARE).floor().max(0.0)) as usize;
                let (x0, x1) = (from(a.x.min(b.x).min(c.x), low.x), from(a.x.max(b.x).max(c.x), low.x));
                let (y0, y1) = (from(a.y.min(b.y).min(c.y), low.y), from(a.y.max(b.y).max(c.y), low.y));
                for row in y0..(y1 + 1).min(rows) {
                    for column in x0..(x1 + 1).min(columns) {
                        map.squares[row * columns + column].push(number);
                    }
                }
            }
        }
        map
    }

    /// The heights of all triangles at a place.
    fn heights(&self, x: f64, y: f64) -> Vec<f64> {
        let mut heights = Vec::new();
        let column = ((x - self.low.x) / SQUARE) as usize;
        let row = ((y - self.low.y) / SQUARE) as usize;
        if column >= self.columns || row >= self.rows {
            return heights;
        }
        for &number in &self.squares[row * self.columns + column] {
            let [a, b, c] = self.triangles[number as usize];
            let area = |p: (f64, f64), q: (f64, f64)| (p.0 - x) * (q.1 - y) - (p.1 - y) * (q.0 - x);
            let (pa, pb, pc) = ((a.x, a.y), (b.x, b.y), (c.x, c.y));
            let (u, v, w) = (area(pb, pc), area(pc, pa), area(pa, pb));
            let whole = u + v + w;
            // From above, all are counterclockwise. A hair around each counts too, since `f32` rounds.
            if whole > 1e-6 && u >= -1e-4 * whole && v >= -1e-4 * whole && w >= -1e-4 * whole {
                heights.push((u * a.z + v * b.z + w * c.z) / whole);
            }
        }
        heights
    }
}

/// Every place has something drawn, and all that is drawn there is where a wheel would stand, within the tolerances.
fn check_drawn(track: &Track, low: Vec3, high: Vec3, seed: u64) {
    let map = Map::new(&only_ground(track), low, high);
    let mut dice = Dice(seed);
    for i in 0..60_000 {
        let point = if i % 3 == 0 {
            vec3(dice.between(low.x, high.x), dice.between(low.y, high.y), 0.0)
        } else {
            beside(track, dice.between(0.0, track.info().length), dice.between(-16.0, 16.0))
        };
        let mut near = Segment::UNKNOWN;
        let ground = track.ground(point, &mut near);
        let place = track.place(point, &mut near).unwrap();
        let heights = map.heights(point.x, point.y);
        assert!(!heights.is_empty());
        let centre = track.centre(place.distance);
        let edge = if place.offset > 0.0 { centre.width_left } else { centre.width_right };
        let tolerance = match place.offset.abs() - edge {
            outward if outward < 0.0 => ASPHALT,
            outward if outward < 1.2 => KERB,
            outward if outward < 20.0 => VERGE,
            _ => LAND,
        };
        for height in heights {
            assert!((height - ground.point.z).abs() < tolerance);
        }
    }
}

/// On ribs it has to be closer, since a wheel that stands still is looked at from nearby.
#[test]
fn ribs_are_drawn_where_wheels_stand() {
    let track = oval();
    let map = Map::new(&only_ground(&track), vec3(-190.0, -90.0, 0.0), vec3(320.0, 200.0, 0.0));
    let mut dice = Dice(12);
    let mut worst: f64 = 0.0;
    for i in 0..40_000 {
        let from = if i % 2 == 0 { 340.0 } else { 830.0 };
        let distance = dice.between(from, from + 50.0);
        let point = beside(&track, distance, -track.centre(distance).width_right - dice.between(0.01, 1.19));
        let ground = track.ground(point, &mut Segment::UNKNOWN.clone());
        let heights = map.heights(point.x, point.y);
        assert!(!heights.is_empty());
        for height in heights {
            worst = worst.max((height - ground.point.z).abs());
        }
    }
    assert!(worst > 0.0005 && worst < 0.003);
}

/// Along its sides, every edge of a ribbed kerb's mesh is one of the asphalt's or the verge's, with the same two ends.
#[test]
fn ribs_leave_no_gap() {
    let track = oval();
    // The two kerbs begin at 340 and at 830 m.
    let past = |distance: f64| distance - if distance < 600.0 { 340.0 } else { 830.0 };
    let mut own = Vec::new();
    let mut others = Vec::new();
    for piece in &only_ground(&track) {
        let point = |index: u32| {
            let [x, y, z] = piece.shape.vertices[index as usize].position;
            piece.origin + vec3(x as f64, y as f64, z as f64)
        };
        // Only the pieces of ribs have triangles whose corners all lie on a kerb.
        let on_ribs = |index: u32| {
            let mut near = Segment::UNKNOWN;
            let place = track.place(point(index), &mut near).unwrap();
            let past = past(place.distance);
            let outward = -place.offset - track.centre(place.distance).width_right;
            past > -0.01 && past < 50.01 && outward > -0.01 && outward < 1.21
        };
        let is_own = piece.shape.indices.iter().all(|&index| on_ribs(index));
        for corners in piece.shape.indices.chunks(3) {
            for i in 0..3 {
                let edge = (point(corners[i]), point(corners[(i + 1) % 3]));
                if is_own { own.push(edge) } else { others.push(edge) }
            }
        }
    }
    assert!(own.len() > 2 * 110 * 3 * 50);
    let meets = |one: &(Vec3, Vec3), other: &(Vec3, Vec3)| {
        (one.0 - other.1).length() < 1e-5 && (one.1 - other.0).length() < 1e-5
    };
    let mut sides = 0;
    for i in 0..own.len() {
        // Its neighbour comes soon before it or after it.
        let nearby = &own[i.saturating_sub(6000)..(i + 6000).min(own.len())];
        if nearby.iter().any(|other| meets(&own[i], other)) {
            continue;
        }
        let [a, b] = [own[i].0, own[i].1].map(|point| past(track.place(point, &mut Segment::UNKNOWN.clone()).unwrap().distance));
        // Where the kerb begins and ends, there is grass before and behind it.
        if (a.abs() < 0.01 && b.abs() < 0.01) || ((a - 50.0).abs() < 0.01 && (b - 50.0).abs() < 0.01) {
            continue;
        }
        assert!(others.iter().any(|other| meets(&own[i], other)));
        sides += 1;
    }
    // At least one on each side for each block of colour.
    assert!(sides >= 2 * 2 * 37 && sides < 400);
}

/// How far the picture may be from the ground, in m.
const ASPHALT: f64 = 0.004;
const KERB: f64 = 0.008;
const VERGE: f64 = 0.035;
const LAND: f64 = 0.08;

#[test]
fn wheels_stand_on_what_is_drawn() {
    check_drawn(&oval(), vec3(-190.0, -90.0, 0.0), vec3(320.0, 200.0, 0.0), 10);
}

#[test]
fn nothing_is_missing_between_two_stretches() {
    let gravel = "[ground]\ncolumns = from, to, side, kind, width\n50, 250, 1, 3, 4\n100, 200, -1, 0, 30\n";
    let track = parse_track(&hairpins(26.0, gravel)).unwrap();
    check_drawn(&track, vec3(-60.0, -60.0, 0.0), vec3(360.0, 90.0, 0.0), 11);
}

/// On hillsides, both the strip along the track and the grid have to bend enough.
#[test]
fn hillsides_are_drawn_as_they_are() {
    let track = parse_track(include_str!("rabenkamm.track")).unwrap();
    let (low, high) = (vec3(-840.0, -250.0, 0.0), vec3(1010.0, 1290.0, 0.0));
    let map = Map::new(&only_ground(&track), low, high);
    let off = |point: Vec3| {
        let ground = track.ground(point, &mut Segment::UNKNOWN.clone()).point.z;
        let heights = map.heights(point.x, point.y);
        assert!(!heights.is_empty());
        heights.iter().map(|height| (height - ground).abs()).fold(0.0, f64::max)
    };
    let mut dice = Dice(13);
    let line = &track.parts().lay.line;
    for _ in 0..40_000 {
        // Up to the walls, where wheels get to.
        let (distance, side) = (dice.between(0.0, line.length), if dice.between(0.0, 1.0) < 0.5 { 0 } else { 1 });
        let wall = track.parts().walls.at(line.split(distance).0, distance, side, line.length);
        let end = wall.map_or(20.0, |wall| wall.offset_at(wall.range.past(distance, line.length)).0);
        assert!(off(beside(&track, distance, track::parts::SIGNS[side] * dice.between(0.0, end))) < LAND);
    }
    // Further out only narrow slivers may be wrong.
    let wrong = (0..60_000).filter(|_| off(vec3(dice.between(low.x, high.x), dice.between(low.y, high.y), 0.0)) > 0.3).count();
    assert!(wrong < 6);
}

#[test]
fn pieces_are_sound() {
    let track = oval();
    let scene = read_scene(super::scene::FULL, track.info().length).unwrap();
    let mut told = vec![0.0];
    let pieces = super::pieces_told(&track, &scene, true, |share| told.push(share));
    // The line of the loading screen goes by it.
    assert!(told.windows(2).all(|pair| pair[1] >= pair[0]) && told.len() > 10 && told[told.len() - 1] == 1.0);
    for flags in [0, Draw::LEAVES, Draw::GLASS] {
        assert!(pieces.iter().any(|piece| piece.flags == flags));
    }
    let (mut triangles, mut vertices, mut mixed) = (0, 0, 0);
    for piece in &pieces {
        let shape = &piece.shape;
        assert!(shape.indices.len() % 3 == 0 && shape.indices.len() / 3 <= 4000 && !shape.indices.is_empty());
        triangles += shape.indices.len() / 3;
        vertices += shape.vertices.len();
        for vertex in &shape.vertices {
            let [x, y, z] = vertex.position;
            assert!(vec3(x as f64, y as f64, z as f64).length() <= piece.radius);
            assert!((vertex.normal().length() - 1.0).abs() < 1e-5);
            assert!(vertex.colour.iter().all(|&part| part >= 0.0 && part <= 1.0));
        }
        for &index in &shape.indices {
            assert!((index as usize) < shape.vertices.len());
        }
        // As steep as its steepest triangle, but for the rounding of its corners.
        let mut level: f64 = 1.0;
        for corners in shape.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| shape.vertices[corners[i] as usize].position.map(f64::from)).map(|[x, y, z]| vec3(x, y, z));
            let across = (b - a).cross(c - a);
            if across.length() > 0.01 {
                level = level.min(across.z.abs() / across.length());
            }
        }
        assert!(piece.level >= 0.0 && piece.level <= level + 0.01);
        // Each triangle turns the way that its normals point. Only the grass in the middle of a bend, where all
        // cross-sections meet, folds over by up to 0.3 m.
        for corners in shape.indices.chunks(3) {
            // The card takes both materials from one corner, and only these four have a colour of their own.
            let [one, two, three] = [0, 1, 2].map(|i| shape.vertices[corners[i] as usize].surface);
            assert!(one & 0xff00ff == two & 0xff00ff && one & 0xff00ff == three & 0xff00ff);
            if (one | two | three) >> 24 > 0 {
                let over = one >> 16 & 255;
                assert!([Material::Rubber, Material::Gravel, Material::Dirt, Material::Paving].iter().any(|&known| known as u32 == over));
                mixed += 1;
            }
            let at = |i: usize| {
                let [x, y, z] = shape.vertices[corners[i] as usize].position;
                vec3(x as f64, y as f64, z as f64)
            };
            let across = (at(1) - at(0)).cross(at(2) - at(0));
            let normal = shape.vertices[corners[0] as usize].normal();
            let is_turned = across.dot(normal) < -1e-3 * across.length();
            assert!(!is_turned || across.length() < 1e-4 || (normal.z > 0.99 && across.length() < 1.5), "{:?} {normal:?} {across:?} material {}", piece.origin + at(0), one & 255);
        }
    }
    assert!(mixed > 1000);
    assert!(pieces.len() < 400 && triangles < 170_000 && vertices < 400_000);
}

/// Kits replace some of it, and the rest has to stay. So a value that takes along something else leaves a gap.
#[test]
fn each_part_is_what_its_name_says() {
    let track = oval();
    let scene = read_scene(super::scene::FULL, track.info().length).unwrap();
    let pieces = super::pieces(&track, &scene);
    let mut found = 0;
    for piece in &pieces {
        assert!(piece.runs.last().map(|run| run.0) == Some(piece.shape.indices.len()) && piece.parts().count() * 3 == piece.shape.indices.len());
        for (corners, part) in piece.shape.indices.chunks_exact(3).zip(piece.parts()) {
            found |= part;
            let is = |material: Material| piece.shape.vertices[corners[0] as usize].surface & 255 == material as u32;
            assert!(!is(Material::Net) || part == Part::FENCES || part == 0);
            assert!(match part {
                0 | Part::STANDS | Part::SHADE => true,
                Part::PEOPLE => piece.flags == Draw::LEAVES,
                Part::TYRES => is(Material::Rubber),
                Part::BARRIERS | Part::FENCES | Part::CHAPEL => !is(Material::Rubber) && !is(Material::Leaves),
                Part::LAMPS => is(Material::Steel) || is(Material::Lantern),
                Part::CONTAINERS => !is(Material::Concrete),
                Part::VINES => is(Material::Leaves) || is(Material::Plain) || is(Material::Dirt),
                // Walls and roofs stay, and so does the lawn. A box of a shop's or a window's wood is no wall.
                _ => !is(Material::Grass) && !is(Material::Leaves),
            });
        }
        for old in &piece.old {
            assert!((old.out.length() - 1.0).abs() < 1e-6 && old.size.iter().all(|&long| long >= 0.0 && long < 200.0), "{old:?}");
            assert!(old.part == 0 || piece.has(old.part));
        }
        // A kit would put two things into each other.
        let mut feet: Vec<_> = piece.old.iter().map(|old| (old.kind, [old.foot.x, old.foot.y, old.foot.z].map(|at| (at * 1000.0).round() as i64))).collect();
        let all_feet = feet.len();
        feet.sort_unstable();
        feet.dedup();
        assert!(feet.len() == all_feet, "{} things are named twice", all_feet - feet.len());
    }
    let all = Part::PEOPLE | Part::BARRIERS | Part::STANDS | Part::TYRES | Part::FENCES | Part::SHADE;
    assert!(found & all == all, "{found}");
    // One drives by the braking boards, and starts from the boxes.
    let mut kept = Vec::new();
    furniture::boards(&track.parts(), &speed::Pace::new(&track.parts().lay.line), &mut kept);
    assert!(!kept.is_empty() && kept.iter().all(|piece| !piece.has(u16::MAX)));
}

/// What a kit doesn't replace is there once with kits and once without, to the last triangle.
#[test]
fn what_is_left_out_leaves_the_rest() {
    let track = oval();
    let scene = read_scene(super::scene::FULL, track.info().length).unwrap();
    let before = super::pieces(&track, &scene);
    let count = |pieces: &[Piece], which: &dyn Fn(&Piece) -> bool| pieces.iter().filter(|piece| which(piece)).map(|piece| piece.shape.indices.len() / 3).sum::<usize>();
    // What is only there for photographs goes where none lie on walls, and stays where they do.
    let is = |piece: &Piece, when: &[When]| when.contains(&piece.when);
    let own = |piece: &Piece| is(piece, &[When::Always, When::Old]);
    let (plain, photo, dark) = (count(&before, &own), count(&before, &|piece| is(piece, &[When::New])), count(&before, &|piece| is(piece, &[When::Dark])));
    assert!(plain > 0 && photo > 0 && dark > 0);
    for left_out in [0, Part::TYRES, Part::ALL, Part::ALL | Part::PLAIN] {
        let mut pieces = before.clone();
        leave_out(&mut pieces, left_out);
        let gone = before.iter().flat_map(|piece| piece.parts()).filter(|part| part & left_out != 0).count();
        let more = if left_out & Part::PLAIN != 0 { photo } else { 0 };
        assert!((gone > 0) == (left_out > 0) && count(&pieces, &own) == plain);
        assert!(count(&pieces, &|piece| is(piece, &[When::Always, When::New])) + gone == plain + more);
        // Lamps glow in the dark, whoever made them.
        assert!(count(&pieces, &|piece| is(piece, &[When::Dark])) == if left_out & Part::LAMPS != 0 { dark } else { 0 });
    }
}

/// Its normals could all be wrong together with the order of its corners, so ask the track where it is.
#[test]
fn walls_and_stands_look_to_the_track() {
    let track = oval();
    let (mut walls, mut seats) = (0, 0);
    for piece in pieces(&track, &Scene::default()) {
        assert!(piece.casts || piece.flags != 0 || piece.shape.vertices.iter().all(|vertex| vertex.normal().z > 0.5));
        for corners in piece.shape.indices.chunks(3) {
            let mut point = piece.origin;
            for &index in corners {
                let [x, y, z] = piece.shape.vertices[index as usize].position;
                point = point + vec3(x as f64, y as f64, z as f64) * (1.0 / 3.0);
            }
            let vertex = &piece.shape.vertices[corners[0] as usize];
            let normal = vertex.normal();
            let mut near = Segment::UNKNOWN;
            let Some(place) = track.place(point, &mut near) else { continue };
            let left = track.centre(place.distance).left;
            let inward = if place.offset > 0.0 { -left } else { left };
            let material = vertex.surface & 255;
            if material == Material::Concrete as u32 && normal.z.abs() < 1e-4 {
                if let Some(barrier) = track.barrier(point, &mut near) {
                    // The end of a wall looks along the track, and its back is further away.
                    if barrier.depth.abs() < 0.01 && normal.dot(track.centre(place.distance).forward).abs() < 0.5 {
                        assert!(normal.dot(inward) > 0.9);
                        walls += 1;
                    }
                }
            }
            // People lean back a little. Boards stand upright.
            if piece.flags == Draw::LEAVES && normal.z > 0.05 {
                assert!(normal.dot(inward) > 0.0);
                seats += 1;
            }
        }
    }
    assert!(walls > 200 && seats > 200);
}

/// The first car's box is on its side, where `sim/race` puts the car, and the next one's is on the other.
#[test]
fn the_grid_is_painted_where_cars_stand() {
    for (text, first) in [(String::from(OVAL), 1.0), (OVAL.replace("[track]\n", "[track]\npole = right\n"), -1.0)] {
        let track = parse_track(&text).unwrap();
        let mut pieces = Vec::new();
        super::super::furniture::start(&track.parts(), &Scene::default(), &mut pieces);
        let mut boxes = [0, 0];
        for piece in pieces.iter().filter(|piece| !piece.casts) {
            for vertex in &piece.shape.vertices {
                let [x, y, z] = vertex.position;
                let place = track.place(piece.origin + vec3(x as f64, y as f64, z as f64), &mut Segment::UNKNOWN.clone()).unwrap();
                let before = track.info().length - place.distance;
                // The start's sign hangs nearer to the line.
                if (before > 5.0 && before < 8.0) || (before > 13.0 && before < 16.0) {
                    let side = if before < 8.0 { first } else { -first };
                    assert!(place.offset * side > 1.0);
                    boxes[(before > 8.0) as usize] += 1;
                }
            }
        }
        assert!(boxes == [12, 12]);
    }
}

/// On the way that the scene says, and nowhere else.
#[test]
fn the_rubber_lies_where_cars_drive() {
    let track = oval();
    let length = track.info().length;
    let count = 300;
    let offset_at = |distance: f64| 2.0 * (2.0 * std::f64::consts::PI * (distance / length + 0.2)).sin();
    let scene = Scene::default().with_groove((0..count).map(|i| offset_at(length * i as f64 / count as f64)).collect());
    let (mut on, mut off) = (0, 0);
    for piece in pieces(&track, &scene) {
        for vertex in &piece.shape.vertices {
            if vertex.surface >> 16 & 255 != Material::Rubber as u32 || vertex.surface & 255 != Material::Asphalt as u32 {
                continue;
            }
            let [x, y, z] = vertex.position;
            let place = track.place(piece.origin + vec3(x as f64, y as f64, z as f64), &mut Segment::UNKNOWN.clone()).unwrap();
            let away = (place.offset - offset_at(place.distance)).abs();
            let share = vertex.surface >> 24;
            // It is at least half as dark on the line as where cars brake, and there is none 3 m beside it.
            if away < 0.5 {
                assert!(share >= 120);
                on += 1;
            } else if away > 3.1 {
                assert!(share == 0);
                off += 1;
            }
        }
    }
    assert!(on > 200 && off > 200);
}
