//! export TRACK OUT: writes a track and what stands beside it as plain numbers, for tools/photo/places.py. TRACK is without `.track`.
//!
//! ground.bin    for each m along the lap, and each half m from 60 m to the right to 60 m to the left, four f32: x, y, z and the
//!               kind of surface as in `SurfaceKind`
//! road.txt      for each m its number, the middle's x, y, z, the ways forward and left, the asphalt's width to both sides, and how
//!               far away the walls are, 99 without one
//! land.bin      the corners of the ground's mesh, three f32 each
//! things.bin    those of all that stands on it
//! trees.txt     the trees of the other qualities: kind, x, y, z, turn, size
//! posts.txt     cameras beside the track: from where on, x, y, z
//! groove.txt    the lap's length, and then where most cars drive, all the way round
use std::error::Error;
use std::fmt::Write;
use tb_types::{Material, SurfaceKind, TrackPoint};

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
    let (mut land, mut things) = (Vec::new(), Vec::new());
    let of_ground = [Material::Asphalt, Material::Line, Material::Kerb, Material::Gravel, Material::Grass, Material::Dirt, Material::Paving, Material::Water];
    for piece in scenery::pieces(&track, &scene) {
        for vertex in &piece.shape.vertices {
            let is_ground = of_ground.iter().any(|material| vertex.surface & 0xFF == *material as u32);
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
                 ("trees.txt", trees.as_bytes()), ("posts.txt", posts.as_bytes()), ("groove.txt", line.as_bytes())];
    for (name, bytes) in files {
        std::fs::write(format!("{out}/{name}"), bytes)?;
    }
    println!("{length} m, {} corners of ground, {} of things", land.len() / 12, things.len() / 12);
    Ok(())
}
