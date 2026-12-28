//! For the owner: a gamepad's state as bars and squares, rumble on one button and a tone on another.

use crate::scene;
use crate::simulation::{self, Simulation};
use std::thread;
use std::time::Duration;
use tb_backend::{Backend, Config, Error, Frame};
use tb_types::{Event, Headset, Mirror, PadId, Quad, Scene};

const AXES: usize = 6;
const FIRST_TRIGGER: usize = 4;
const BUTTONS: usize = 26;
/// SDL's numbers: A on an Xbox pad, and B.
const RUMBLE_BUTTON: usize = 0;
const TONE_BUTTON: usize = 1;
/// SDL's numbers of the keys Escape, R and T.
const KEY_QUIT: u32 = 41;
const KEY_RUMBLE: u32 = 21;
const KEY_TONE: u32 = 23;

const AUDIO_RATE: u32 = 48000;
const TONE_HZ: f32 = 440.0;
const TONE_SAMPLES: usize = 24000;
const FADE_SAMPLES: usize = 480;
/// Samples that are kept ahead of the output.
const AHEAD: usize = 4800;
const CHUNK: usize = 480;

const GREEN: [f32; 4] = [0.2, 0.9, 0.4, 1.0];
const ORANGE: [f32; 4] = [1.0, 0.5, 0.1, 1.0];
const BLUE: [f32; 4] = [0.2, 0.5, 1.0, 1.0];
const GREY: [f32; 4] = [0.12, 0.12, 0.15, 1.0];

struct Pad {
    id: PadId,
    axes: [f32; AXES],
    buttons: [bool; BUTTONS],
}

struct Player {
    pads: Vec<Pad>,
    /// How much of the tone is still to be made.
    tone_left: usize,
    is_over: bool,
}

pub fn run(shaders: &str) -> bool {
    match played(shaders) {
        Ok(()) => true,
        Err(error) => {
            eprintln!("s1: {error:?}");
            false
        }
    }
}

fn find(pads: &mut [Pad], id: PadId) -> Option<&mut Pad> {
    for pad in pads {
        if pad.id == id {
            return Some(pad);
        }
    }
    None
}

fn rumble(backend: &mut Backend, id: PadId) {
    println!("rumble: {:?}", backend.rumble(id, 0.6, 0.6, 400));
}

fn handle(player: &mut Player, backend: &mut Backend, event: &Event) {
    match *event {
        Event::Quit | Event::Key { scancode: KEY_QUIT, down: true } => player.is_over = true,
        Event::Key { scancode: KEY_TONE, down: true } => player.tone_left = TONE_SAMPLES,
        Event::Key { scancode: KEY_RUMBLE, down: true } => {
            for pad in &player.pads {
                rumble(backend, pad.id);
            }
        }
        Event::PadAdded { pad: id, kind } => {
            println!("added {id:?}, {kind:?}");
            player.pads.push(Pad { id, axes: [0.0; AXES], buttons: [false; BUTTONS] });
        }
        Event::PadRemoved(id) => {
            println!("removed {id:?}");
            player.pads.retain(|pad| pad.id != id);
        }
        Event::PadAxis { pad, axis, value } => {
            if let Some(pad) = find(&mut player.pads, pad) {
                if (axis as usize) < AXES {
                    pad.axes[axis as usize] = value;
                }
            }
        }
        Event::PadButton { pad: id, button, down } => {
            println!("button {button} {}", if down { "down" } else { "up" });
            let button = button as usize;
            if let Some(pad) = find(&mut player.pads, id) {
                if button < BUTTONS {
                    pad.buttons[button] = down;
                }
            }
            if down && button == RUMBLE_BUTTON {
                rumble(backend, id);
            }
            if down && button == TONE_BUTTON {
                player.tone_left = TONE_SAMPLES;
            }
        }
        _ => {}
    }
}

/// Keeps a little of the tone queued, so that it starts soon after the button and has no gap.
fn feed_tone(player: &mut Player, backend: &mut Backend) -> Result<(), Error> {
    while player.tone_left > 0 && backend.queued_audio()? < AHEAD {
        let mut chunk = [0.0f32; CHUNK];
        for sample in &mut chunk {
            if player.tone_left == 0 {
                break;
            }
            let at = TONE_SAMPLES - player.tone_left;
            let edge = at.min(player.tone_left).min(FADE_SAMPLES) as f32 / FADE_SAMPLES as f32;
            let turns = (at as f32 * TONE_HZ / AUDIO_RATE as f32).fract();
            *sample = 0.2 * edge * (turns * std::f32::consts::TAU).sin();
            player.tone_left -= 1;
        }
        backend.push_audio(&chunk)?;
    }
    Ok(())
}

fn draw_pad(quads: &mut Vec<Quad>, pad: &Pad, top: f32) {
    for axis in 0..AXES {
        let is_trigger = axis >= FIRST_TRIGGER;
        let colour = if is_trigger { ORANGE } else { BLUE };
        let place = [20.0, top + axis as f32 * 28.0, 400.0, 22.0];
        scene::bar(quads, place, pad.axes[axis], !is_trigger, colour);
    }
    for button in 0..BUTTONS {
        let (column, row) = (button % 13, button / 13);
        let colour = if pad.buttons[button] { GREEN } else { GREY };
        quads.push(Quad::plain(440.0 + column as f32 * 30.0, top + row as f32 * 30.0, 26.0, 26.0, colour));
    }
}

fn played(shaders: &str) -> Result<(), Error> {
    let config = Config {
        width: 960,
        height: 540,
        audio_rate: AUDIO_RATE,
        validation: false,
        headless: false,
        audio: true,
        vsync: true,
        fullscreen: false,
        headset: false,
    };
    let mut backend = Backend::start(&config, "Trailbrake S1", shaders)?;
    let cube = scene::cube(&mut backend)?;
    let grid = scene::grid();
    let simulation = Simulation::start();
    let mut player = Player { pads: Vec::new(), tone_left: 0, is_over: false };
    let mut events = Vec::new();
    let mut quads = Vec::new();
    println!("ready");

    while !player.is_over {
        events.clear();
        backend.poll(&mut events)?;
        for event in &events {
            handle(&mut player, &mut backend, event);
        }
        feed_tone(&mut player, &mut backend)?;

        let (previous, latest) = simulation.read();
        let angle = simulation::blend(&previous, &latest, 0.5);
        let draws = [scene::turned(cube, [9.0, 0.0, -1.0], angle, [0.8, 0.8, 0.85, 1.0])];
        quads.clear();
        // Red while no pad is connected.
        let colour = if player.pads.is_empty() { [0.8, 0.1, 0.1, 1.0] } else { GREEN };
        quads.push(Quad::plain(20.0, 16.0, 800.0, 6.0, colour));
        for i in 0..player.pads.len() {
            draw_pad(&mut quads, &player.pads[i], 36.0 + i as f32 * 190.0);
        }
        let stats = backend.stats()?;
        let camera = scene::camera(stats.width, stats.height);
        let frame = backend.draw(&Scene { camera: &camera, draws: &draws, lines: &grid, quads: &quads, mirror: &Mirror::NONE, mirror_draws: &[], sides: &[], side_draws: &[], headset: &Headset::NONE })?;
        if frame == Frame::Skipped {
            thread::sleep(Duration::from_millis(5));
        }
    }
    simulation.stop();
    backend.close()
}
