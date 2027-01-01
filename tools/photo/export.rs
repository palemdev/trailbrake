//! export TRACK OUT: writes a track and what stands beside it as plain numbers, for tools/photo/build. TRACK is without `.track`.
//!
//! ground.bin    for each m along the lap, and each half m from 60 m to the right to 60 m to the left, four f32: x, y, z and the
//!               kind of surface as in `SurfaceKind`
//! road.txt      for each m its number, the middle's x, y, z, the ways forward and left, the asphalt's width to both sides, and how
//!               far away the walls are, 99 without one
//! walls.bin     for each 10 cm along the lap eight f32: the middle's x and y, the way left, how far away the walls on the left and
//!               on the right are, 99 without one, and how high they are
//! faces.bin     the faces of the track's own barriers, as they are drawn: 0 for a wall or 1 for the wire of a fence, and x, y, z of
//!               both ends of its lower edge and then, the other way, of its upper edge. 13 f32 each. For a wall the edges are
//!               the same: the ground at its face
//! land.bin      the corners of the ground's mesh, three f32 each, and land_triangles.bin which three make a triangle, as u32.
//!               land_kinds.bin has a byte for each corner: which of OF_GROUND it is
//! things.bin    the corners of all that stands on it
//! upright.bin   its upright triangles, such as walls of houses, from above: two ends of a line, how low and how high it is, and
//!               the way that it looks. Eight f32 each. Leaves and nets of wire aren't among them.
//!               upright_parts.bin has a u16 for each: the number of `Part` that kits may replace, or 0
//! old.txt       the things that kits may replace, and each house with part 0, one in a line, with tabs between: part, kind, x, y, z,
//!               the way that it looks as x and y, how wide, high and deep it is, its colour or three times nan, the number of its house
//!               and the side of it, or twice -1, and what that house is. See `scenery::Old`
//! own.txt       things of the track before its walls, which a kit's may stand in for: name, and x, y, z of each foot
//! trees.txt     the trees of the other qualities: kind, x, y, z, turn, size
//! posts.txt     cameras beside the track: from where on, x, y, z
//! groove.txt    the lap's length, and then where most cars drive, all the way round
use std::error::Error;
use std::fmt::Write;
use scenery::{Part, Piece, When};
use tb_types::{Material, SurfaceKind, TrackPoint, Vertex};

/// In the order of KINDS in tools/photo/lib/land.py.
const OF_GROUND: [Material; 8] = [Material::Asphalt, Material::Line, Material::Kerb, Material::Gravel, Material::Grass, Material::Dirt, Material::Paving, Material::Water];

fn main() -> Result<(), Box<dyn Error>> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [base, out] = &words[..] else { return Err("say export TRACK OUT".into()) };
    let read = |ending: &str| std::fs::read_to_string(format!("{base}{ending}"));
    let track = track::parse_track(&read(".track")?).map_err(|error| error.to_string())?;
    let length = track.info().length;
    let line = read(".roadster.line")?;
    let groove: Vec<f64> = line
        .lines()
        .filter_map(|row| {
            let (offset, speed) = row.split_once(", ")?;
            speed.trim().parse::<f64>().ok()?;
            offset.trim().parse().ok()
        })
        .collect();
    let scene = scenery::read_scene(&read(".scene")?, length).map_err(|error| error.to_string())?.with_groove(groove.clone());
    let (mut land, mut things, mut triangles, mut kinds, mut upright, mut parts) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let kind = |vertex: &Vertex| OF_GROUND.iter().position(|material| vertex.surface & 0xFF == *material as u32);
    let is_ground = |vertex: &Vertex| kind(vertex).is_some();
    let is_thin = |vertex: &Vertex| [Material::Leaves, Material::Net].iter().any(|material| vertex.surface & 0xFF == *material as u32);
    // Without what is only there while something else is left out.
    let mut pieces = scenery::pieces(&track, &scene);
    pieces.retain(|piece| piece.when != When::New);
    for piece in &pieces {
        let origin = [piece.origin.x, piece.origin.y, piece.origin.z];
        // Where each corner is in land.bin.
        let mut next = land.len() / 12;
        let mut at = Vec::new();
        for vertex in &piece.shape.vertices {
            at.push(next as u32);
            kinds.extend(kind(vertex).map(|number| number as u8));
            next += is_ground(vertex) as usize;
        }
        for (three, part) in piece.shape.indices.chunks_exact(3).zip(piece.parts()) {
            let corners = [0, 1, 2].map(|i| &piece.shape.vertices[three[i] as usize]);
            if corners.iter().all(|vertex| is_ground(vertex)) {
                triangles.extend(three.iter().flat_map(|&i| at[i as usize].to_le_bytes()));
            } else if !corners.iter().any(|vertex| is_ground(vertex) || is_thin(vertex)) {
                let places = corners.map(|vertex| [0, 1, 2].map(|axis| origin[axis] + vertex.position[axis] as f64));
                if let Some(face) = seen_from_above(places) {
                    upright.extend(face.iter().flat_map(|&number| (number as f32).to_le_bytes()));
                    parts.extend((if part == Part::SHADE { 0 } else { part }).to_le_bytes());
                }
            }
        }
        for vertex in &piece.shape.vertices {
            let is_ground = is_ground(vertex);
            let list = if is_ground { &mut land } else { &mut things };
            for (axis, origin) in [piece.origin.x, piece.origin.y, piece.origin.z].into_iter().enumerate() {
                list.extend(((origin + vertex.position[axis] as f64) as f32).to_le_bytes());
            }
        }
    }
    let (mut road, mut ground) = (String::new(), Vec::new());
    for d in 0..length.floor() as usize {
        let (at, walls) = (track.centre(d as f64), track.walls(d as f64));
        let [left, right] = walls.map(|wall| wall.unwrap_or(99.0));
        let (p, f, l) = (at.position, at.forward, at.left);
        writeln!(road, "{d} {} {} {} {} {} {} {} {} {} {left} {right}", p.x, p.y, p.z, f.x, f.y, l.x, l.y, at.width_left, at.width_right)?;
        for half in -120..=120 {
            let there = track.ground_at(TrackPoint { distance: d as f64, offset: half as f64 * 0.5 });
            let kind = match there.surface.kind {
                SurfaceKind::Asphalt => 0,
                SurfaceKind::Kerb => 1,
                SurfaceKind::Grass => 2,
                SurfaceKind::Gravel => 3,
                SurfaceKind::RunOff => 4,
            };
            for number in [there.point.x as f32, there.point.y as f32, there.point.z as f32, kind as f32] {
                ground.extend(number.to_le_bytes());
            }
        }
    }
    let mut own = String::from("gantry");
    for foot in gantry_feet(&track, &pieces).ok_or("the gantry over the start line isn't where it was")? {
        write!(own, " {} {} {}", foot[0], foot[1], foot[2])?;
    }
    let (mut walls, mut faces) = (Vec::new(), Vec::new());
    let parts_of = track.parts();
    let line_of = &parts_of.lay.line;
    for tenth in 0..(length * 10.0).floor() as usize {
        let d = tenth as f64 * 0.1;
        let at = track.centre(d);
        let high = [0, 1].map(|side| parts_of.walls.at(line_of.split(d).0, d, side, length).map_or(0.0, |wall| wall.height_at(wall.range.past(d, length))));
        let [left, right] = track.walls(d).map(|wall| wall.unwrap_or(99.0));
        for number in [at.position.x, at.position.y, at.left.x, at.left.y, left, right, high[0], high[1]] {
            walls.extend((number as f32).to_le_bytes());
        }
    }
    for piece in &pieces {
        for (kind, corners) in own_faces(piece) {
            faces.extend(kind.to_le_bytes());
            faces.extend(corners.iter().flatten().flat_map(|&number| (number as f32).to_le_bytes()));
        }
    }
    let mut old = String::new();
    for thing in pieces.iter().flat_map(|piece| &piece.old) {
        let ([wide, high, deep], [r, g, b]) = (thing.size, thing.colour.unwrap_or([f64::NAN; 3]));
        let (house, side) = thing.house.map_or((-1, -1), |(house, side)| (house as i64, side as i64));
        writeln!(old, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{wide}\t{high}\t{deep}\t{r}\t{g}\t{b}\t{house}\t{side}\t{}", thing.part, thing.kind, thing.foot.x, thing.foot.y, thing.foot.z, thing.out.x, thing.out.y, thing.building)?;
    }
    let mut trees = String::new();
    for tree in scenery::trees(&track, &scene) {
        writeln!(trees, "{} {} {} {} {} {}", tree.kind, tree.foot.x, tree.foot.y, tree.foot.z, tree.turn, tree.size)?;
    }
    let mut posts = String::new();
    for post in scenery::posts(&track) {
        writeln!(posts, "{} {} {} {}", post.from, post.eye.x, post.eye.y, post.eye.z)?;
    }
    let mut line = format!("{length}\n");
    for offset in groove {
        writeln!(line, "{offset}")?;
    }
    let files = [("road.txt", road.as_bytes()), ("ground.bin", &ground), ("land.bin", &land), ("things.bin", &things),
                 ("land_triangles.bin", &triangles), ("land_kinds.bin", &kinds), ("upright.bin", &upright), ("upright_parts.bin", &parts), ("own.txt", own.as_bytes()), ("old.txt", old.as_bytes()), ("walls.bin", &walls), ("faces.bin", &faces),
                 ("trees.txt", trees.as_bytes()), ("posts.txt", posts.as_bytes()), ("groove.txt", line.as_bytes())];
    for (name, bytes) in files {
        std::fs::write(format!("{out}/{name}"), bytes)?;
    }
    println!("{length} m, {} corners of ground, {} of things", land.len() / 12, things.len() / 12);
    Ok(())
}

/// Where the legs of the gantry over the start line are, on the left and on the right. It is the first of the stands' pieces. A leg
/// is a ladder, whose two bars begin 0.4 m below the ground, each as far from its middle.
fn gantry_feet(track: &track::Track, pieces: &[Piece]) -> Option<[[f64; 3]; 2]> {
    let piece = pieces.iter().find(|piece| piece.parts().next() == Some(Part::STANDS))?;
    let start = track.centre(0.3);
    let mut feet = [[0.0; 3]; 2];
    for (foot, sign) in feet.iter_mut().zip([1.0, -1.0]) {
        let mine: Vec<[f64; 3]> = piece
            .shape
            .vertices
            .iter()
            .map(|vertex| [0, 1, 2].map(|axis| [piece.origin.x, piece.origin.y, piece.origin.z][axis] + vertex.position[axis] as f64))
            .filter(|at| sign * ((at[0] - start.position.x) * start.left.x + (at[1] - start.position.y) * start.left.y) > 1.0)
            .collect();
        let low = mine.iter().map(|at| at[2]).fold(f64::INFINITY, f64::min);
        let ends: Vec<_> = mine.iter().filter(|at| at[2] < low + 0.05).collect();
        let middle = [0, 1].map(|axis| ends.iter().map(|at| at[axis]).sum::<f64>() / ends.len() as f64);
        let ahead = (middle[0] - start.position.x) * start.forward.x + (middle[1] - start.position.y) * start.forward.y;
        if ends.is_empty() || ahead.abs() > 0.1 || ends.iter().any(|at| (at[0] - middle[0]).hypot(at[1] - middle[1]) > 0.7) {
            return None;
        }
        *foot = [middle[0], middle[1], low + 0.4];
    }
    Some(feet)
}

/// The faces of barriers in a piece, as faces.bin has them. The shade before each wall begins right at its face, in groups of six
/// corners, 25 mm above the ground. The wire has four corners for each of its faces.
fn own_faces(piece: &Piece) -> Vec<(f32, [[f64; 3]; 4])> {
    let at = |vertex: &Vertex, lower: f64| {
        [piece.origin.x + vertex.position[0] as f64, piece.origin.y + vertex.position[1] as f64, piece.origin.z + vertex.position[2] as f64 - lower]
    };
    let is_wire = |vertex: &&Vertex| vertex.surface & 0xFF == Material::Net as u32;
    let vertices = &piece.shape.vertices;
    let mut faces = Vec::new();
    if piece.parts().next() == Some(Part::SHADE) {
        let shade: Vec<&Vertex> = vertices.iter().filter(|vertex| !is_wire(vertex)).collect();
        faces.extend(shade.chunks_exact(6).map(|six| [at(six[0], 0.025), at(six[1], 0.025)]).map(|[a, b]| (0.0, [a, b, b, a])));
    }
    let wire: Vec<&Vertex> = vertices.iter().filter(is_wire).collect();
    faces.extend(wire.chunks_exact(4).map(|four| (1.0, [0, 1, 2, 3].map(|i| at(four[i], 0.0)))));
    faces
}

/// A triangle as upright.bin has it. `None` for one that isn't upright, or is smaller than what could hide something.
fn seen_from_above([a, b, c]: [[f64; 3]; 3]) -> Option<[f64; 8]> {
    let (p, q) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
    let way = [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
    let level = way[0].hypot(way[1]);
    let ends = [(a, b), (b, c), (c, a)].into_iter().max_by(|x, y| wide(*x).total_cmp(&wide(*y)))?;
    let (low, high) = (a[2].min(b[2]).min(c[2]), a[2].max(b[2]).max(c[2]));
    if level < 1e-9 || way[2].abs() > 0.35 * level || wide(ends) < 0.4 || high - low < 0.5 {
        return None;
    }
    Some([ends.0[0], ends.0[1], ends.1[0], ends.1[1], low, high, way[0] / level, way[1] / level])
}

fn wide((a, b): ([f64; 3], [f64; 3])) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
