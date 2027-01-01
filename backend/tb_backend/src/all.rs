//! The window, the GPU, gamepads, steering wheels and sound, through the C backend.
//!
//! `Backend` stands for the running backend. It can't leave the thread that started it, so the backend only ever
//! sees one thread, except by a `WheelPort`. No foreign function, raw result code or raw event is visible outside this crate. What it draws and
//! reports is in `tb_types`, so that only the program itself has to depend on this crate.

mod computer;
mod event;
mod ffi;
mod headset;
mod layout;
mod stats;
mod wheel;

pub use computer::{Computer, SiteFile};
pub use headset::{HeadsetState, Wear, WhyNot};
pub use layout::LAYOUT;
pub use stats::Stats;
pub use wheel::{WheelAbout, WheelForce, WheelPort, WheelStats};

use event::event_of;
use ffi::{RawConfig, RawEvent};
use headset::RawState;
use std::marker::PhantomData;
use tb_types::{Event, Graphics, HeadEye, Images, Mesh, PadId, Scene, Texture, Vertex};

/// How many events cross at a time.
const EVENT_BATCH: usize = 64;
/// One `poll` takes no more than this many batches, so that it ends even if events arrive as fast as they are read.
const MAX_BATCHES: usize = 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error {
    /// The backend was started before, or has no window or no sound.
    State,
    /// Another thread owns the backend. A `Backend` can't be on that thread, so only `start` gives this.
    Thread,
    /// A stale handle, a wrong size, or a float that isn't finite.
    Argument,
    /// A fixed limit is reached.
    Limit,
    /// SDL failed. The details are on standard error, as for the next three.
    Platform,
    /// Vulkan failed.
    Graphics,
    DeviceLost,
    /// A shader file is missing or malformed.
    File,
    /// A code that this crate doesn't know.
    Unknown(i32),
}

impl Error {
    fn of(code: i32) -> Error {
        match code {
            -1 => Error::State,
            -2 => Error::Thread,
            -3 => Error::Argument,
            -4 => Error::Limit,
            -5 => Error::Platform,
            -6 => Error::Graphics,
            -7 => Error::DeviceLost,
            -8 => Error::File,
            _ => Error::Unknown(code),
        }
    }
}

/// For a function that gives a handle or a count.
fn value(code: i32) -> Result<i32, Error> {
    if code < 0 { Err(Error::of(code)) } else { Ok(code) }
}

/// For a function that gives nothing.
fn done(code: i32) -> Result<(), Error> {
    if code == 0 { Ok(()) } else { Err(Error::of(code)) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Frame {
    Shown,
    /// The window has no area or isn't visible. This can return at once, so a loop has to pace itself.
    Skipped,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MouseMode {
    /// As it is at the start.
    Shown,
    /// No pointer above the window, which it can leave.
    Hidden,
    /// The pointer is hidden and stays in the window, so that a mouse can steer without reaching an edge.
    Captured,
}

#[derive(Clone, Copy)]
pub struct Config {
    /// Of the window, in pixels. The window system may choose another size, which comes as `Event::Resized`.
    pub width: u32,
    pub height: u32,
    /// Samples per second.
    pub audio_rate: u32,
    /// Vulkan's validation layer. `Backend::start` fails if it isn't installed.
    pub validation: bool,
    /// No window, and only `draw_offscreen` works.
    pub headless: bool,
    pub audio: bool,
    pub vsync: bool,
    /// The window covers the monitor, and has the size above once it no longer does.
    pub fullscreen: bool,
    /// Look for a headset too, which can take 10 s and may start its software. Not together with `headless`. `headset` says
    /// what came of it, and none is no error.
    pub headset: bool,
}

/// The running backend, which ends when this is dropped.
pub struct Backend {
    /// A raw pointer is neither `Send` nor `Sync`, so this isn't either.
    stays_on_its_thread: PhantomData<*mut u8>,
}

impl Backend {
    /// Works once in the life of a process, unless it refuses the arguments.
    pub fn start(config: &Config, title: &str, shader_dir: &str) -> Result<Backend, Error> {
        let mut flags = 0;
        if config.validation {
            flags |= ffi::INIT_VALIDATION;
        }
        if config.headless {
            flags |= ffi::INIT_HEADLESS;
        }
        if !config.audio {
            flags |= ffi::INIT_NO_AUDIO;
        }
        if config.vsync {
            flags |= ffi::INIT_VSYNC;
        }
        if config.fullscreen {
            flags |= ffi::INIT_FULLSCREEN;
        }
        if config.headset {
            flags |= ffi::INIT_VR;
        }
        let raw = RawConfig { width: config.width, height: config.height, flags, audio_rate: config.audio_rate };
        done(ffi::tb_init(&raw, title.as_bytes(), shader_dir.as_bytes()))?;
        Ok(Backend { stays_on_its_thread: PhantomData })
    }

    /// Ends the backend as a drop does, and says how that went.
    pub fn close(self) -> Result<(), Error> {
        // The drop that follows shuts down again, which the backend refuses without doing anything.
        done(ffi::tb_shutdown())
    }

    /// Adds all pending events to `events`.
    pub fn poll(&mut self, events: &mut Vec<Event>) -> Result<(), Error> {
        let mut raw = [RawEvent::EMPTY; EVENT_BATCH];
        for _ in 0..MAX_BATCHES {
            let count = value(ffi::tb_poll_events(&mut raw))? as usize;
            for i in 0..count.min(EVENT_BATCH) {
                if let Some(event) = event_of(&raw[i]) {
                    events.push(event);
                }
            }
            if count < EVENT_BATCH {
                break;
            }
        }
        Ok(())
    }

    /// Strengths are 0 to 1, and a duration of 0 stops the pad.
    pub fn rumble(&mut self, pad: PadId, low: f32, high: f32, milliseconds: u32) -> Result<(), Error> {
        done(ffi::tb_pad_rumble(pad.0, low, high, milliseconds))
    }

    pub fn set_window_size(&mut self, width: u32, height: u32) -> Result<(), Error> {
        done(ffi::tb_window_set_size(width, height))
    }

    pub fn minimise(&mut self) -> Result<(), Error> {
        done(ffi::tb_window_minimise())
    }

    pub fn restore(&mut self) -> Result<(), Error> {
        done(ffi::tb_window_restore())
    }

    /// Covers the monitor or goes back to a window. `Event::Fullscreen` tells what became of it.
    pub fn set_fullscreen(&mut self, on: bool) -> Result<(), Error> {
        done(ffi::tb_window_set_fullscreen(if on { 1 } else { 0 }))
    }

    pub fn set_mouse(&mut self, mode: MouseMode) -> Result<(), Error> {
        done(ffi::tb_mouse_mode(match mode {
            MouseMode::Shown => 0,
            MouseMode::Hidden => 1,
            MouseMode::Captured => 2,
        }))
    }

    /// Whether the player writes something. Only then there are `Event::Typed`.
    pub fn set_typing(&mut self, on: bool) -> Result<(), Error> {
        done(ffi::tb_typing(if on { 1 } else { 0 }))
    }

    /// What the player's keyboard layout calls the key at a place, by SDL's number of it. `None` if it has no name.
    pub fn key_name(&self, scancode: u32) -> Option<String> {
        let mut bytes = [0u8; 64];
        let length = ffi::tb_key_name(scancode, &mut bytes);
        if length <= 0 || length as usize > bytes.len() {
            return None;
        }
        let mut name = Vec::new();
        for i in 0..length as usize {
            name.push(bytes[i]);
        }
        String::from_utf8(name).ok()
    }

    pub fn stats(&self) -> Result<Stats, Error> {
        let mut stats = Stats::EMPTY;
        done(ffi::tb_stats(&mut stats))?;
        Ok(stats)
    }

    /// From the next image on, also offscreen. If there isn't enough memory for it, everything stays as it was, and `stats`
    /// tells. A scale outside of its limits is an `Argument` error.
    pub fn set_graphics(&mut self, graphics: Graphics) -> Result<(), Error> {
        let quality = graphics.quality.map_or(0, |quality| quality as u32);
        done(ffi::tb_graphics_set(quality, graphics.scale.unwrap_or(0)))
    }

    /// `indices` are triangles.
    pub fn create_mesh(&mut self, vertices: &[Vertex], indices: &[u32]) -> Result<Mesh, Error> {
        Ok(Mesh(value(ffi::tb_mesh_create(vertices, indices))?))
    }

    pub fn destroy_mesh(&mut self, mesh: Mesh) -> Result<(), Error> {
        done(ffi::tb_mesh_destroy(mesh.0))
    }

    /// `rgba` has four bytes for each pixel, in sRGB, from the top row down.
    pub fn create_texture(&mut self, width: u32, height: u32, rgba: &[u8]) -> Result<Texture, Error> {
        Ok(Texture(value(ffi::tb_texture_create(width, height, rgba))?))
    }

    pub fn destroy_texture(&mut self, texture: Texture) -> Result<(), Error> {
        done(ffi::tb_texture_destroy(texture.0))
    }

    /// Puts these images in place of all of their kind, or takes them away with no layers and no blocks. `tb_backend.h` has
    /// their form. It waits for the graphics card, so call it while nothing moves. A `Limit` error means that the card can't
    /// read such images, and `Graphics` that it has no memory for them. Then all stays as it was.
    pub fn set_images(&mut self, kind: Images, side: u32, layers: u32, blocks: &[u8]) -> Result<(), Error> {
        done(ffi::tb_images_set(kind as u32, side, layers, blocks))
    }

    /// Waits for the moment to begin the next frame, so that `draw` needn't. Call it before `poll`, and the picture shows
    /// the newest input. `Skipped` means that nobody sees the window. Draw then too, since only that can tell later.
    pub fn wait(&mut self) -> Result<Frame, Error> {
        let code = value(ffi::tb_frame_wait())?;
        Ok(if code == ffi::SKIPPED { Frame::Skipped } else { Frame::Shown })
    }

    /// How the headset is. After `wait`, it is as of then.
    pub fn headset(&self) -> Result<HeadsetState, Error> {
        let mut raw = RawState::EMPTY;
        done(ffi::tb_vr_state(&mut raw))?;
        Ok(HeadsetState::of(&raw))
    }

    /// Where the left and the right eye will be when one sees the picture that the headset wants, or where they were last. The
    /// later this is called, the better it knows. `None` if nothing is known, and the picture is for the window then.
    pub fn eyes(&mut self) -> Result<Option<[HeadEye; 2]>, Error> {
        let mut eyes = [HeadEye::NONE; 2];
        let code = value(ffi::tb_vr_eyes(&mut eyes))?;
        Ok(if code == ffi::SKIPPED { None } else { Some(eyes) })
    }

    /// Brings the seat to where the head is, as soon as that is known.
    pub fn centre(&mut self) -> Result<(), Error> {
        done(ffi::tb_vr_centre())
    }

    /// Draws one frame in the window. With `Scene::headset` it goes there, if `HeadsetState::wants_picture`, and has to be for the
    /// last `eyes`. The window then shows what the left eye sees.
    pub fn draw(&mut self, scene: &Scene) -> Result<Frame, Error> {
        let Scene { camera, draws, lines, quads, mirror, mirror_draws, sides, side_draws, headset } = *scene;
        let code = value(ffi::tb_frame_draw(camera, draws, lines, quads, mirror, mirror_draws, sides, side_draws, headset))?;
        Ok(if code == ffi::SKIPPED { Frame::Skipped } else { Frame::Shown })
    }

    /// Draws into `rgba`, which has to have `width * height * 4` bytes. It needs no visible window.
    pub fn draw_offscreen(&mut self, width: u32, height: u32, scene: &Scene, rgba: &mut [u8]) -> Result<(), Error> {
        let Scene { camera, draws, lines, quads, mirror, mirror_draws, sides, side_draws, headset } = *scene;
        done(ffi::tb_draw_offscreen(
            width, height, camera, draws, lines, quads, mirror, mirror_draws, sides, side_draws, headset, rgba,
        ))
    }

    /// Makes one harmless mistake, which `Stats::validation_errors` then counts if validation works.
    pub fn provoke_validation(&mut self) -> Result<(), Error> {
        done(ffi::tb_debug_provoke_validation())
    }

    /// Queues mono samples from -1 to 1: all of them, or none and `Error::Limit`.
    pub fn push_audio(&mut self, samples: &[f32]) -> Result<(), Error> {
        done(ffi::tb_audio_push(samples))
    }

    /// Samples that wait to be played.
    pub fn queued_audio(&self) -> Result<usize, Error> {
        Ok(value(ffi::tb_audio_queued())? as usize)
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        let _ = ffi::tb_shutdown();
    }
}
