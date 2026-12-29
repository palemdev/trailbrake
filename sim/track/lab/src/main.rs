//! Looks at one track.
//!
//!     tools/rbuild build //sim/track/lab:track_lab //backend:shaders
//!     lab=bazel-bin/sim/track/lab/track_lab
//!     $lab check TRACK             says what is wrong with a file, or what its picture is made of
//!     $lab time TRACK              the time of each lookup
//!     $lab map TRACK OUT.svg       the track from above
//!     tools/offscreen $lab pictures TRACK SHADER_FOLDER OUT_FOLDER [DISTANCE]...
//!
//! The last one draws a map and some views, or those at the given distances: from the driver's place, from above, and of
//! the kerbs there.
//! Each image is OUT_FOLDER/NAME.rgba, and `magick -size 1600x900 -depth 8 NAME.rgba NAME.png` makes a PNG of it.

use math::{Mat4, UP, Vec3, vec3};
use std::fmt::Write;
use std::hint::black_box;
use std::process::ExitCode;
use std::time::Instant;
use tb_backend::{Backend, Config, Error};
use tb_types::{Camera, Draw, Headset, Light, Mesh, Mirror, Road, Scene, Segment, SurfaceKind, TrackPoint};
use track::Track;

const WIDTH: u32 = 1600;
const HEIGHT: u32 = 900;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let done = match words.get(1).map(|word| word.as_str()) {
        Some("check") if words.len() == 3 => with(&words[2], check),
        Some("time") if words.len() == 3 => with(&words[2], time),
        Some("map") if words.len() == 4 => with(&words[2], |track| map(track, &words[3])),
        Some("pictures") if words.len() >= 5 => with(&words[2], |track| {
            pictures(track, &words[3], &words[4], &words[5..]).map_err(|error| format!("{error:?}"))
        }),
        _ => Err(String::from("usage: track_lab check|time|map|pictures TRACK .., as main.rs explains")),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn with(path: &str, run: impl FnOnce(&Track) -> Result<(), String>) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    match track::parse_track(&text) {
        Ok(track) => run(&track),
        Err(error) => Err(format!("{path}: {error}")),
    }
}

fn check(track: &Track) -> Result<(), String> {
    println!("{:?}", track.info());
    let start = Instant::now();
    let pieces = scenery::pieces(track, &scenery::Scene::default());
    println!("the picture took {} ms", start.elapsed().as_millis());
    let start = Instant::now();
    let posts = scenery::posts(track);
    println!("{} cameras beside the track took {} ms", posts.len(), start.elapsed().as_millis());
    for (i, post) in posts.iter().enumerate() {
        let to = posts.get(i + 1).map_or(track.info().length, |next| next.from);
        let mut near = Segment::UNKNOWN;
        let place = track.place(post.eye, &mut near).map_or((0.0, 0.0), |place| (place.distance, place.offset));
        println!("  {:.0} to {:.0} m from {:.0} m, {:.1} m to the left", post.from, to, place.0, place.1);
    }
    let (mut vertices, mut triangles, mut most) = (0, 0, 0);
    let mut widest: f64 = 0.0;
    for piece in &pieces {
        vertices += piece.shape.vertices.len();
        triangles += piece.shape.indices.len() / 3;
        most = most.max(piece.shape.indices.len() / 3);
        if piece.radius < 2000.0 {
            widest = widest.max(piece.radius);
        }
    }
    println!("{} pieces of up to {most} triangles and {widest:.0} m, {triangles} triangles, {vertices} vertices", pieces.len());
    Ok(())
}

/// Of a car that drives round 5 cm at a time, with its wheels at four places.
fn time(track: &Track) -> Result<(), String> {
    const TICKS: usize = 200_000;
    for (name, offset) in [("on asphalt", 0.0), ("on the edge", 6.5), ("on grass", 12.0)] {
        let mut points = Vec::with_capacity(TICKS);
        for i in 0..TICKS {
            let at = |ahead: f64, left: f64| {
                let centre = track.centre(i as f64 * 0.05 + ahead);
                centre.position + centre.left * (offset + left)
            };
            points.push([at(2.4, 0.7), at(2.4, -0.7), at(0.0, 0.7), at(0.0, -0.7)]);
        }
        let mut best = [f64::INFINITY; 4];
        for _ in 0..5 {
            let mut near = [Segment::UNKNOWN; 4];
            let mut sum = 0.0;
            let start = Instant::now();
            for four in &points {
                for wheel in 0..4 {
                    sum += track.ground(four[wheel], &mut near[wheel]).normal.x;
                }
            }
            best[0] = best[0].min(start.elapsed().as_nanos() as f64);
            let start = Instant::now();
            for four in &points {
                sum += track.barrier(four[0], &mut near[0]).map_or(0.0, |barrier| barrier.depth);
            }
            best[1] = best[1].min(start.elapsed().as_nanos() as f64);
            let start = Instant::now();
            for four in &points {
                sum += track.place(four[0], &mut near[0]).map_or(0.0, |place| place.offset);
            }
            best[2] = best[2].min(start.elapsed().as_nanos() as f64);
            let start = Instant::now();
            for four in &points {
                sum += track.place(four[0], &mut Segment::UNKNOWN.clone()).map_or(0.0, |place| place.offset);
            }
            best[3] = best[3].min(start.elapsed().as_nanos() as f64);
            black_box(sum);
        }
        let [ground, barrier, place, search] = best.map(|nanoseconds| nanoseconds / TICKS as f64);
        println!(
            "{name}: ground of four wheels {ground:.0} ns, barrier {barrier:.0} ns, place {place:.0} ns, place without \
             a memory {search:.0} ns"
        );
    }
    Ok(())
}

/// An SVG with 1 unit for 1 m. The world's x is to the right and y up.
fn map(track: &Track, path: &str) -> Result<(), String> {
    let length = track.info().length;
    let count = (length / 2.0) as usize;
    let mut bodies = String::new();
    let (mut low, mut high) = (vec3(1e9, 1e9, 0.0), vec3(-1e9, -1e9, 0.0));
    // Bands of 2 m by 1 m, coloured by what a wheel finds there.
    for i in 0..count {
        let distance = i as f64 * length / count as f64;
        for j in -60..60 {
            let offset = j as f64 + 0.5;
            let place = TrackPoint { distance, offset };
            let ground = track.ground_at(place);
            let found = track.place(ground.point, &mut Segment::UNKNOWN.clone());
            let colour = match ground.surface.kind {
                SurfaceKind::Asphalt => "#555",
                SurfaceKind::RunOff => "#888",
                SurfaceKind::Kerb => "#d33",
                SurfaceKind::Gravel => "#dcb",
                SurfaceKind::Grass => continue,
            };
            if found.is_none_or_far(offset) {
                continue;
            }
            let point = ground.point;
            low = vec3(low.x.min(point.x), low.y.min(point.y), 0.0);
            high = vec3(high.x.max(point.x), high.y.max(point.y), 0.0);
            let _ = write!(bodies, "<circle cx='{:.1}' cy='{:.1}' r='1.1' fill='{colour}'/>", point.x, -point.y);
        }
        for (offset, sign) in track.walls(distance).into_iter().zip([1.0, -1.0]) {
            if let Some(offset) = offset {
                let centre = track.centre(distance);
                let point = centre.position + centre.left * (sign * offset);
                let _ = write!(bodies, "<circle cx='{:.1}' cy='{:.1}' r='0.8' fill='#16c'/>", point.x, -point.y);
            }
        }
    }
    for i in 0..(length / 100.0) as usize + 1 {
        let centre = track.centre(i as f64 * 100.0);
        let point = centre.position + centre.left * 20.0;
        let _ = write!(bodies, "<text x='{:.1}' y='{:.1}' font-size='12'>{}</text>", point.x, -point.y, i * 100);
    }
    let (width, height) = (high.x - low.x + 80.0, high.y - low.y + 80.0);
    let text = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='{:.0} {:.0} {width:.0} {height:.0}'><rect x='{:.0}' y='{:.0}' \
         width='100%' height='100%' fill='#bd9'/>{bodies}</svg>",
        low.x - 40.0,
        -high.y - 40.0,
        low.x - 40.0,
        -high.y - 40.0,
    );
    std::fs::write(path, text).map_err(|error| format!("{path}: {error}"))
}

trait Far {
    fn is_none_or_far(&self, offset: f64) -> bool;
}

impl Far for Option<TrackPoint> {
    /// Whether the place belongs to another stretch.
    fn is_none_or_far(&self, offset: f64) -> bool {
        match self {
            Some(place) => (place.offset - offset).abs() > 0.1,
            None => true,
        }
    }
}

struct Studio {
    backend: Backend,
    meshes: Vec<(Mesh, Vec3)>,
    folder: String,
}

/// Higher than the game's sun.
const SUN: [f32; 3] = [-0.190476, 0.380952, 0.904762];
const SKY: [f32; 4] = [0.36, 0.56, 0.80, 1.0];

impl Studio {
    /// `field` is the angle from bottom to top.
    fn draw(&mut self, name: &str, eye: Vec3, target: Vec3, up: Vec3, field: f64) -> Result<(), Error> {
        let forward = (target - eye).normalized_or(math::FORWARD);
        let left = up.cross(forward).normalized_or(math::LEFT);
        let above = forward.cross(left);
        let (sine, cosine) = elementary::sin_cos(0.5 * field);
        let upward = cosine / sine;
        let across = upward * HEIGHT as f64 / WIDTH as f64;
        let (x, y, z) = (left * -across, above * -upward, forward);
        const NEAR: f64 = 0.1;
        let view_projection = Mat4 {
            columns: [[x.x, y.x, 0.0, z.x], [x.y, y.y, 0.0, z.y], [x.z, y.z, 0.0, z.z], [0.0, 0.0, NEAR, 0.0]],
        };
        let light = Light { sun_direction: SUN, sun_colour: [0.9; 3], clouds: [0.9; 3], from_above: [0.35; 3], from_below: [0.15; 3], ..Light::NONE };
        let camera = Camera { view_projection: view_projection.to_f32(), clear_colour: SKY, light };
        let mut draws = Vec::new();
        for (mesh, origin) in &self.meshes {
            let at = *origin - eye;
            let mut transform = [0.0f32; 16];
            for i in 0..4 {
                transform[5 * i] = 1.0;
            }
            (transform[12], transform[13], transform[14]) = (at.x as f32, at.y as f32, at.z as f32);
            draws.push(Draw::new(*mesh, transform, [1.0; 4]));
        }
        let mut rgba = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
        let scene = Scene { camera: &camera, draws: &draws, lines: &[], quads: &[], mirror: &Mirror::NONE, mirror_draws: &[], sides: &[], side_draws: &[], headset: &Headset::NONE };
        self.backend.draw_offscreen(WIDTH, HEIGHT, &scene, &mut rgba)?;
        if let Err(error) = std::fs::write(format!("{}/{name}.rgba", self.folder), &rgba) {
            println!("{name}: {error}");
        }
        Ok(())
    }

    /// From where a driver's head is, from behind and above a car, and from a tower beside the track.
    fn along(&mut self, track: &Track, distance: f64) -> Result<(), Error> {
        let here = track.centre(distance);
        let name = format!("at_{distance}");
        let ahead = track.centre(distance + 25.0).position;
        self.draw(&format!("{name}_driver"), here.position + UP * 1.1, ahead + UP * 0.9, UP, 1.05)?;
        let behind = track.centre(distance - 7.0);
        self.draw(&format!("{name}_chase"), behind.position + UP * 2.4, ahead + UP * 0.5, UP, 0.95)?;
        let tower = track.centre(distance - 45.0);
        self.draw(&format!("{name}_tower"), tower.position - tower.left * 14.0 + UP * 22.0, ahead, UP, 0.95)?;
        // From close by, as from beside a car that stands on it.
        let tops = track.kerb_tops(distance);
        for (side, sign, width) in [(0, 1.0, here.width_left), (1, -1.0, here.width_right)] {
            if tops[side] > 0.0 {
                let kerb = here.position + here.left * (sign * (width + tops[side]));
                let eye = kerb - here.forward * 2.5 - here.left * (sign * 1.6) + UP * 1.2;
                self.draw(&format!("{name}_kerb_{}", if side == 0 { "left" } else { "right" }), eye, kerb, UP, 0.8)?;
            }
        }
        Ok(())
    }
}

fn pictures(track: &Track, shaders: &str, folder: &str, distances: &[String]) -> Result<(), Error> {
    let config = Config {
        width: WIDTH,
        height: HEIGHT,
        audio_rate: 48000,
        validation: true,
        headless: true,
        audio: false,
        vsync: false,
        fullscreen: false,
        headset: false,
    };
    let mut backend = Backend::start(&config, "Trailbrake track lab", shaders)?;
    let mut meshes = Vec::new();
    let mut pieces = scenery::pieces(track, &scenery::Scene::default());
    scenery::leave_out_sheets(&mut pieces);
    for piece in pieces {
        meshes.push((backend.create_mesh(&piece.shape.vertices, &piece.shape.indices)?, piece.origin));
    }
    let mut studio = Studio { backend, meshes, folder: String::from(folder) };

    let length = track.info().length;
    let (mut low, mut high) = (vec3(1e9, 1e9, 0.0), vec3(-1e9, -1e9, 0.0));
    for i in 0..400 {
        let at = track.centre(i as f64 * length / 400.0).position;
        low = vec3(low.x.min(at.x), low.y.min(at.y), 0.0);
        high = vec3(high.x.max(at.x), high.y.max(at.y), 0.0);
    }
    let middle = (low + high) * 0.5;
    let size = (high.y - low.y).max((high.x - low.x) * HEIGHT as f64 / WIDTH as f64) * 1.25;
    // An angle of 2 * atan(0.25), so that `size` fits.
    studio.draw("map", middle + UP * (size / 0.5), middle, math::LEFT, 0.489957326)?;
    studio.draw("above", middle + vec3(-0.75 * size, -0.75 * size, 0.55 * size), middle, UP, 0.8)?;
    if distances.is_empty() {
        for i in 0..8 {
            studio.along(track, (i as f64 / 8.0 * length).round())?;
        }
    }
    for distance in distances {
        studio.along(track, distance.parse().unwrap_or(0.0))?;
    }
    println!("validation errors: {}", studio.backend.stats()?.validation_errors);
    studio.backend.close()
}
