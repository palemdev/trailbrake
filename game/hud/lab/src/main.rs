//! Draws the display in some situations, without a window, and writes an image of each for a person to look at.
//!
//!   tools/rbuild build //game/hud/lab //backend:shaders
//!   tools/offscreen bazel-bin/game/hud/lab/lab bazel-bin/backend/shaders content/cars/roadster.car FOLDER
//!
//! `dash-letters` has the shapes for the display in the car, and `dash-SCENE` that display, both enlarged.
//! With `dash` as the last word, it draws only these, which takes seconds less, and with `boards` only the pages of an AI agent,
//! as `board-NAME-SHEET`.
//!
//! FOLDER has to exist. The images are PPM files, which `magick a.ppm a.png` converts.

mod boards;
mod dash;
mod scenes;

use canvas::Letters;
use hud::Hud;
use scenes::Scene;
use math::Vec3;
use std::process::ExitCode;
use std::time::Instant;
use tb_backend::{Backend, Config};
use tb_types::{Camera, Headset, Phase, Quad, Texture};

const SIZES: [(u32, u32); 5] = [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160), (3440, 1440)];
/// Only some scenes come in these.
const ODD_SIZES: [(u32, u32); 4] = [(1024, 768), (600, 1000), (320, 180), (64, 64)];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let only_dash = args.len() == 5 && args[4] == "dash";
    let only_boards = args.len() == 5 && args[4] == "boards";
    if args.len() != 4 && !only_dash && !only_boards {
        eprintln!("usage: lab SHADERS CAR FOLDER [dash|boards]");
        return ExitCode::FAILURE;
    }
    match run(&args[1], &args[2], &args[3], only_dash, only_boards) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("lab: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(shaders: &str, car: &str, folder: &str, only_dash: bool, only_boards: bool) -> Result<(), String> {
    let text = std::fs::read_to_string(car).map_err(|error| format!("{car}: {error}"))?;
    let car = car_file::parse_car(&text).map_err(|error| format!("{error}"))?;

    let letters = timed_letters();
    let config =
        Config { width: 64, height: 64, audio_rate: 48000, validation: false, headless: true, audio: false, vsync: false, fullscreen: false, headset: false };
    let mut backend = Backend::start(&config, "hud lab", shaders).map_err(|error| format!("start: {error:?}"))?;
    let texture = backend
        .create_texture(letters.width, letters.height, &letters.rgba)
        .map_err(|error| format!("texture: {error:?}"))?;
    if !only_dash {
        boards::save(&mut backend, texture, folder)?;
    }
    if only_boards {
        return Ok(());
    }
    let begin = Instant::now();
    let mut hud = Hud::new(&sim::info(&car), texture);
    println!("Hud::new takes {} us", begin.elapsed().as_micros());

    dash::save_shapes(&format!("{folder}/dash-letters.ppm"))?;
    save_letters(&letters, &format!("{folder}/letters.ppm"))?;
    draw(&mut backend, &sheet_quads(&letters, texture), (letters.width, letters.height), &format!("{folder}/sheet.ppm"))?;

    let outline = scenes::outline();
    let mut scenes = scenes::all(&car);
    for (i, scene) in scenes.iter_mut().enumerate() {
        prepare(&mut hud, scene, &outline);
        if dash::SCENES.contains(&scene.name) {
            dash::save(&hud, &scene.snapshot, &format!("{folder}/dash-{}.ppm", scene.name))?;
        }
        if only_dash {
            continue;
        }
        for size in SIZES {
            show(&mut backend, &hud, scene, size, folder)?;
        }
        if i < 2 || scene.phase == Phase::Paused || scene.name == "stalled" || scene.name.starts_with("lap-e") {
            for size in ODD_SIZES {
                show(&mut backend, &hud, scene, size, folder)?;
            }
        }
    }
    for name in ["cornering", "lap-better", "lap-error", "lap-error-paused"] {
        for scene in &mut scenes {
            if scene.name == name {
                prepare(&mut hud, scene, &outline);
                time_quads(&hud, scene);
            }
        }
    }
    draw(&mut backend, &hud.sketch(&scenes::sketch(&outline), canvas::area(980.0, 48.0, 892.0, 984.0), (1920, 1080)), (1920, 1080), &format!("{folder}/review.ppm"))?;
    let mut fast = scenes[1].snapshot;
    fast.engine_speed = 0.85 * car.powertrain.speed_limit;
    dash::save_race(&mut hud, &fast, &format!("{folder}/dash-race.ppm"))?;
    let begin = Instant::now();
    let count: usize = (0..1000).map(|_| hud.dash(&scenes[1].snapshot).len()).sum();
    println!("dash() takes {} ns for {} signs", begin.elapsed().as_nanos() / 1000, count / 1000);
    let begin = Instant::now();
    hud.set_map(outline);
    println!("set_map takes {} us", begin.elapsed().as_micros());
    Ok(())
}

fn timed_letters() -> Letters {
    let mut letters = canvas::letters();
    for _ in 0..5 {
        let begin = Instant::now();
        letters = canvas::letters();
        println!("letters() takes {} us for {} x {}", begin.elapsed().as_micros(), letters.width, letters.height);
    }
    letters
}

/// Tells the display what the scene has besides the snapshot, and puts the car on the track.
fn prepare(hud: &mut Hud, scene: &mut Scene, outline: &[Vec3]) {
    hud.set_laps(None, None);
    if let Some((before, now)) = scene.laps {
        hud.set_laps(Some(before), None);
        hud.set_laps(Some(now), None);
    }
    hud.set_race(scene.race);
    hud.set_practice(scene.practice.clone());
    hud.set_notice(scene.notice.map(String::from));
    match scene.place {
        Some(share) => {
            hud.set_map(outline.to_vec());
            let at = (share * outline.len() as f64) as usize % outline.len();
            scene.snapshot.body.position = outline[at];
        }
        None => hud.set_map(Vec::new()),
    }
    hud.set_aids(scene.aids, &scene.snapshot);
}

fn time_quads(hud: &Hud, scene: &Scene) {
    let begin = Instant::now();
    let mut count = 0;
    for _ in 0..1000 {
        count += hud.quads(&scene.snapshot, scene.phase, 144.0, (3840, 2160)).len();
    }
    println!("{}: quads() takes {} ns for {} quads", scene.name, begin.elapsed().as_nanos() / 1000, count / 1000);
}

fn show(backend: &mut Backend, hud: &Hud, scene: &Scene, size: (u32, u32), folder: &str) -> Result<(), String> {
    let mut quads = background(size, scene.is_bright);
    let mut display = hud.quads(&scene.snapshot, scene.phase, scene.frames_per_second, size);
    if scene.phase != Phase::Running {
        display.append(&mut hud.notice(size, None).0);
    }
    let count = display.len();
    for quad in display {
        quads.push(quad);
    }
    let path = format!("{folder}/{}-{}x{}.ppm", scene.name, size.0, size.1);
    println!("{path}: {count} quads");
    draw(backend, &quads, size, &path)
}

/// Sky above, ground below, and a white band where they meet, as a glaring wall might be.
fn background(size: (u32, u32), is_bright: bool) -> Vec<Quad> {
    let (width, height) = (size.0 as f32, size.1 as f32);
    let sky = if is_bright { [0.75, 0.85, 0.95, 1.0] } else { [0.20, 0.42, 0.80, 1.0] };
    let ground = if is_bright { [0.65, 0.62, 0.55, 1.0] } else { [0.09, 0.10, 0.09, 1.0] };
    let horizon = (height * 0.45).round();
    let mut quads = Vec::new();
    quads.push(Quad::plain(0.0, 0.0, width, horizon, sky));
    quads.push(Quad::plain(0.0, horizon, width, height - horizon, ground));
    let (band, line) = ((height * 0.02).round(), (height * 0.01).round());
    quads.push(Quad::plain(0.0, horizon, width, band, [0.9, 0.9, 0.9, 1.0]));
    // White lines on the road, which run under the panels.
    for i in 0..5 {
        quads.push(Quad::plain(0.0, (height * (0.6 + 0.09 * i as f32)).round(), width, line, [0.8, 0.8, 0.8, 1.0]));
    }
    quads
}

fn sheet_quads(letters: &Letters, texture: Texture) -> Vec<Quad> {
    let (width, height) = (letters.width as f32, letters.height as f32);
    let mut quads = Vec::new();
    quads.push(Quad::plain(0.0, 0.0, width, height, [0.02, 0.02, 0.03, 1.0]));
    quads.push(Quad::textured([0.0, 0.0, width, height], [0.0, 0.0, 1.0, 1.0], [0.9, 0.9, 0.9, 1.0], texture));
    quads
}

fn draw(backend: &mut Backend, quads: &[Quad], size: (u32, u32), path: &str) -> Result<(), String> {
    let camera = Camera::blank([0.0, 0.0, 0.0, 1.0]);
    let mut rgba = vec![0; size.0 as usize * size.1 as usize * 4];
    let (mirror, mirror_draws) = (&tb_types::Mirror::NONE, &[]);
    let scene = tb_types::Scene { camera: &camera, draws: &[], lines: &[], quads, mirror, mirror_draws, sides: &[], side_draws: &[], headset: &Headset::NONE };
    backend.draw_offscreen(size.0, size.1, &scene, &mut rgba).map_err(|error| format!("{path}: {error:?}"))?;
    save(path, size, &rgba, false)
}

/// Only the alpha, as shades of grey.
fn save_letters(letters: &Letters, path: &str) -> Result<(), String> {
    save(path, (letters.width, letters.height), &letters.rgba, true)
}

pub fn save(path: &str, size: (u32, u32), rgba: &[u8], only_alpha: bool) -> Result<(), String> {
    let mut bytes = format!("P6\n{} {}\n255\n", size.0, size.1).into_bytes();
    for i in 0..rgba.len() / 4 {
        for j in 0..3 {
            bytes.push(rgba[4 * i + if only_alpha { 3 } else { j }]);
        }
    }
    std::fs::write(path, &bytes).map_err(|error| format!("{path}: {error}"))
}
