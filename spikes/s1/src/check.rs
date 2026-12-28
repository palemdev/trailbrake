//! The automated check. Another process resizes, hides and shows the window meanwhile, since only the compositor can.

use crate::scene;
use crate::simulation::{self, Simulation, State};
use std::thread;
use std::time::{Duration, Instant};
use tb_backend::{Backend, Config, Error, Frame, Stats};
use tb_types::{Draw, Event, Headset, LineVertex, Mesh, Mirror, Quad, Scene};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;
/// After each such interval the offscreen image is read, and the frames in it are counted.
const INTERVAL_MS: u64 = 500;
/// A display shows more frames than this in an interval. The backend goes on trying while the window is hidden, and
/// then the compositor takes a few frames a second at most.
const FEW_FRAMES: u64 = 10;
/// So many intervals in a row with few frames mean that the window is hidden.
const HIDDEN_INTERVALS: u64 = 3;
const AUDIO_RATE: u32 = 48000;

struct Report {
    is_ok: bool,
}

impl Report {
    fn check(&mut self, what: &str, holds: bool, seen: &str) {
        println!("{} {what}: {seen}", if holds { "ok    " } else { "FAILED" });
        self.is_ok &= holds;
    }
}

pub fn run(shaders: &str, seconds: u64) -> bool {
    let mut report = Report { is_ok: true };
    if let Err(error) = checked(shaders, seconds, &mut report) {
        report.check("backend", false, &format!("{error:?}"));
    }
    println!("{}", if report.is_ok { "passed" } else { "failed" });
    report.is_ok
}

/// A scene that never changes, for the image that is read back.
fn draw_fixed(backend: &mut Backend, cube: Mesh, rgba: &mut [u8]) -> Result<(), Error> {
    let draws = [scene::turned(cube, [4.0, 0.0, -2.0], 0.0, scene::WHITE)];
    // At pixel row 90 - 1.5 / 4 * 90 = 56, from column 45 to 275.
    let yellow = [1.0, 1.0, 0.0, 1.0];
    let lines = [
        LineVertex { position: [4.0, 5.1, 1.5], colour: yellow },
        LineVertex { position: [4.0, -5.1, 1.5], colour: yellow },
    ];
    let quads = [Quad::plain(10.0, 10.0, 50.0, 20.0, [1.0, 0.0, 0.0, 1.0])];
    let camera = scene::camera(WIDTH, HEIGHT);
    backend.draw_offscreen(WIDTH, HEIGHT, &Scene { camera: &camera, draws: &draws, lines: &lines, quads: &quads, mirror: &Mirror::NONE, mirror_draws: &[], sides: &[], side_draws: &[], headset: &Headset::NONE }, rgba)
}

fn pixel(rgba: &[u8], x: u32, y: u32) -> [u8; 3] {
    let at = ((y * WIDTH + x) * 4) as usize;
    [rgba[at], rgba[at + 1], rgba[at + 2]]
}

fn is_near(seen: [u8; 3], expected: [u8; 3]) -> bool {
    for i in 0..3 {
        if seen[i].abs_diff(expected[i]) > 2 {
            return false;
        }
    }
    true
}

fn check_pixels(rgba: &[u8], report: &mut Report) {
    // The background is linear 0.05, 0.1, 0.2, and the cube's top is in the shade: 0.25 of white.
    let background = [63, 89, 124];
    for (what, x, y, expected) in [
        ("background", 160, 30, background),
        ("cube's front", 160, 150, [255, 255, 255]),
        ("cube's top", 160, 115, [137, 137, 137]),
        ("quad", 30, 20, [255, 0, 0]),
        ("background beside the quad", 65, 20, background),
    ] {
        let seen = pixel(rgba, x, y);
        report.check(&format!("pixel of the {what}"), is_near(seen, expected), &format!("{seen:?}, expected {expected:?}"));
    }
    // The line is smoothed, so it is a mix of yellow and the background on one or two rows.
    let mut rows = 0;
    for y in 53..60 {
        let [red, green, blue] = pixel(rgba, 160, y);
        if red > 120 && green > 120 && blue < 120 {
            rows += 1;
        }
    }
    report.check("line", rows == 1 || rows == 2, &format!("{rows} rows"));
}

#[derive(Default)]
struct Seen {
    resized: u64,
    /// Of the swapchain, by its area.
    largest: (u32, u32),
    shown: u64,
    skipped: u64,
    /// Intervals in a row with few frames, up to now and at most.
    hidden: u64,
    longest_hidden: u64,
    /// Frames since the window was last hidden.
    shown_since: u64,
    images: u64,
    images_while_hidden: u64,
    changed_images: u64,
    torn: u64,
    backwards: u64,
    quit: bool,
    slowest_call_ms: u64,
}

fn check_handoff(seen: &mut Seen, before: &State, previous: &State, latest: &State) {
    if latest.tick > 1 && latest.tick != previous.tick + 1 {
        seen.torn += 1;
    }
    if latest.tick < before.tick || latest.epoch < before.epoch {
        seen.backwards += 1;
    }
}

fn millis(since: &Instant) -> u64 {
    since.elapsed().as_millis() as u64
}

/// What a whole run shows about the window.
fn check_window(seen: &Seen, stats: &Stats, seconds: u64, report: &mut Report) {
    report.check("frames shown", seen.shown > seconds * 10, &format!("{}, and {} skipped", seen.shown, seen.skipped));
    report.check("frames counted by the backend", stats.frames == seen.shown, &format!("{}", stats.frames));
    report.check("resizes", seen.resized >= 4, &format!("{}", seen.resized));
    let swapchains = stats.swapchains_created;
    report.check("swapchains created", swapchains >= 4, &format!("{swapchains}, the last {} x {}", stats.width, stats.height));
    println!("largest swapchain: {} x {}", seen.largest.0, seen.largest.1);
    let hidden = seen.longest_hidden;
    report.check("hidden", hidden >= HIDDEN_INTERVALS, &format!("for {} ms", hidden * INTERVAL_MS));
    report.check("shown again", seen.shown_since >= 60, &format!("{} frames since", seen.shown_since));
    report.check("slowest call of draw", seen.slowest_call_ms < 600, &format!("{} ms", seen.slowest_call_ms));
    let images = format!("{} read, {} of them while hidden, {} differ", seen.images, seen.images_while_hidden, seen.changed_images);
    report.check("offscreen images", seen.images_while_hidden > 0 && seen.changed_images == 0, &images);
}

fn checked(shaders: &str, seconds: u64, report: &mut Report) -> Result<(), Error> {
    let config = Config {
        width: 640,
        height: 360,
        audio_rate: AUDIO_RATE,
        validation: true,
        headless: false,
        audio: true,
        vsync: true,
        fullscreen: false,
        headset: false,
    };
    let mut backend = Backend::start(&config, "Trailbrake S1", shaders)?;
    let cube = scene::cube(&mut backend)?;
    let grid = scene::grid();

    let mut reference = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    draw_fixed(&mut backend, cube, &mut reference)?;
    check_pixels(&reference, report);
    let mut image = vec![0u8; reference.len()];

    let simulation = Simulation::start();
    let start = Instant::now();
    let end_ms = seconds * 1000;
    let mut seen = Seen::default();
    let mut events = Vec::new();
    let mut quads = Vec::new();
    let mut before = simulation.read().1;
    let (mut interval_ms, mut shown_before) = (0, 0);
    let mut has_asked = false;
    // check.sh waits for this line.
    println!("ready");

    loop {
        let now = millis(&start);
        if now >= end_ms || seen.quit {
            break;
        }
        events.clear();
        backend.poll(&mut events)?;
        for event in &events {
            match event {
                Event::Resized { .. } => seen.resized += 1,
                Event::Quit => seen.quit = true,
                _ => {}
            }
        }
        if !has_asked && now >= end_ms / 10 {
            // Compositors may ignore these, but they have to be harmless.
            backend.set_window_size(800, 450)?;
            backend.minimise()?;
            backend.restore()?;
            has_asked = true;
        }

        let (previous, latest) = simulation.read();
        check_handoff(&mut seen, &before, &previous, &latest);
        before = latest;

        let stats = backend.stats()?;
        if stats.width as u64 * stats.height as u64 > seen.largest.0 as u64 * seen.largest.1 as u64 {
            seen.largest = (stats.width, stats.height);
        }
        let angle = simulation::blend(&previous, &latest, 0.5);
        let draws: [Draw; 2] = [
            scene::turned(cube, [6.0, 1.5, 0.0], angle, [1.0, 0.5, 0.2, 1.0]),
            scene::turned(cube, [9.0, -3.0, -1.0], -angle, [0.2, 0.6, 1.0, 1.0]),
        ];
        quads.clear();
        scene::bar(&mut quads, [20.0, 20.0, 200.0, 16.0], now as f32 / end_ms as f32, false, [0.3, 0.9, 0.4, 1.0]);
        let camera = scene::camera(stats.width, stats.height);
        let call = Instant::now();
        let frame = backend.draw(&Scene { camera: &camera, draws: &draws, lines: &grid, quads: &quads, mirror: &Mirror::NONE, mirror_draws: &[], sides: &[], side_draws: &[], headset: &Headset::NONE })?;
        seen.slowest_call_ms = seen.slowest_call_ms.max(millis(&call));

        if frame == Frame::Shown {
            seen.shown += 1;
            seen.shown_since += 1;
        } else {
            seen.skipped += 1;
            thread::sleep(Duration::from_millis(5));
        }

        let now = millis(&start);
        if now - interval_ms >= INTERVAL_MS {
            seen.hidden = if seen.shown - shown_before <= FEW_FRAMES { seen.hidden + 1 } else { 0 };
            seen.longest_hidden = seen.longest_hidden.max(seen.hidden);
            if seen.hidden >= HIDDEN_INTERVALS {
                seen.shown_since = 0;
                seen.images_while_hidden += 1;
            }
            (interval_ms, shown_before) = (now, seen.shown);
            draw_fixed(&mut backend, cube, &mut image)?;
            seen.images += 1;
            seen.changed_images += (image != reference) as u64;
            backend.push_audio(&[0.0; 4800])?;
        }
    }
    let ran_ms = millis(&start);
    let timing = simulation.stop();

    let stats = backend.stats()?;
    if seen.quit {
        // What needs the whole run is left out, and the check counts as failed.
        println!("told to quit after {ran_ms} ms");
        report.is_ok = false;
    } else {
        check_window(&seen, &stats, seconds, report);
    }

    let steps = timing.steps + timing.dropped;
    let is_on_time = steps.abs_diff(ran_ms) <= 50;
    let detail = format!("{} in {ran_ms} ms, {} dropped, woken at most {} us late", timing.steps, timing.dropped, timing.latest_us);
    report.check("simulation steps", is_on_time, &detail);
    report.check("sleeps cut short", timing.early == 0, &format!("{}", timing.early));
    report.check("handoff", seen.torn == 0 && seen.backwards == 0, &format!("{} torn, {} backwards", seen.torn, seen.backwards));
    let queued = backend.queued_audio()?;
    report.check("sound is played", queued <= AUDIO_RATE as usize, &format!("{queued} samples wait, {} gaps", stats.audio_underruns));

    report.check("validation errors", stats.validation_errors == 0, &format!("{}", stats.validation_errors));
    println!("provoking");
    backend.provoke_validation()?;
    let provoked = backend.stats()?.validation_errors;
    report.check("validation is active", provoked > 0, &format!("{provoked} after the deliberate mistake"));
    draw_fixed(&mut backend, cube, &mut image)?;
    backend.destroy_mesh(cube)?;
    let stale = backend.destroy_mesh(cube);
    report.check("a stale handle", stale == Err(Error::Argument), &format!("{stale:?}"));
    let after = backend.stats()?.validation_errors;
    report.check("validation errors since", after == provoked, &format!("{}", after - provoked));

    println!("closing");
    let closing = Instant::now();
    let closed = backend.close();
    let took = millis(&closing);
    report.check("shutdown", closed.is_ok() && took < 3000, &format!("{closed:?} in {took} ms"));
    Ok(())
}
