//! The functions of `backend/include/tb_backend.h`.
//!
//! Each is declared `safe`, so every proof above assumes that it is safe for any arguments on any thread, that it
//! returns, and that it doesn't end the process. `backend/src/api.c` argues that for each one. `//backend/tb_backend/layout`
//! checks that the structs match the header. A `&[T]` is an address and a length, as two arguments of C.

use tb_types::{AllWheelAxes, Camera, Draw, HeadEye, Headset, LineVertex, Mirror, Quad, Side, Vertex};

use super::computer::RawComputer;
use super::headset::RawState;
use super::stats::Stats;
use super::wheel::{RawAbout, WheelStats};

pub const INIT_VALIDATION: u32 = 1;
pub const INIT_HEADLESS: u32 = 2;
pub const INIT_NO_AUDIO: u32 = 4;
pub const INIT_VSYNC: u32 = 8;
pub const INIT_FULLSCREEN: u32 = 16;
pub const INIT_VR: u32 = 32;

pub const SKIPPED: i32 = 1;

/// `TbConfig`
#[derive(Clone, Copy)]
#[repr(C)]
pub struct RawConfig {
    pub width: u32,
    pub height: u32,
    pub flags: u32,
    pub audio_rate: u32,
}

/// `TbEvent`
#[derive(Clone, Copy)]
#[repr(C)]
pub struct RawEvent {
    pub time_ns: u64,
    pub kind: u32,
    pub device: u32,
    pub a: i32,
    pub b: i32,
    pub x: f32,
    pub y: f32,
}

impl RawEvent {
    pub const EMPTY: RawEvent = RawEvent { time_ns: 0, kind: 0, device: 0, a: 0, b: 0, x: 0.0, y: 0.0 };
}

unsafe extern "C" {
    pub safe fn tb_init(config: &RawConfig, title: &[u8], shader_dir: &[u8]) -> i32;
    pub safe fn tb_shutdown() -> i32;

    pub safe fn tb_poll_events(out: &mut [RawEvent]) -> i32;
    pub safe fn tb_pad_rumble(device: u32, low: f32, high: f32, duration_ms: u32) -> i32;
    /// `out` is the array that C expects.
    pub safe fn tb_wheel_swap(level: f32, out: &mut AllWheelAxes) -> i32;
    pub safe fn tb_wheel_use(device: u32, most: f32) -> i32;
    pub safe fn tb_wheel_about(device: u32, out: &mut RawAbout) -> i32;
    pub safe fn tb_wheel_stats(out: &mut WheelStats) -> i32;
    pub safe fn tb_window_set_size(width: u32, height: u32) -> i32;
    pub safe fn tb_window_minimise() -> i32;
    pub safe fn tb_window_restore() -> i32;
    pub safe fn tb_window_set_fullscreen(on: u32) -> i32;
    pub safe fn tb_mouse_mode(mode: u32) -> i32;
    pub safe fn tb_typing(on: u32) -> i32;
    pub safe fn tb_key_name(scancode: u32, out: &mut [u8]) -> i32;
    pub safe fn tb_copy_text(text: &[u8]) -> i32;
    pub safe fn tb_site_ask(file: u32) -> i32;
    pub safe fn tb_site_read(out: &mut [u8]) -> i32;
    pub safe fn tb_open_downloads() -> i32;
    pub safe fn tb_computer(out: &mut RawComputer) -> i32;
    pub safe fn tb_stats(out: &mut Stats) -> i32;

    pub safe fn tb_graphics_set(quality: u32, scale: u32) -> i32;
    pub safe fn tb_mesh_create(vertices: &[Vertex], indices: &[u32]) -> i32;
    pub safe fn tb_mesh_destroy(mesh: i32) -> i32;
    pub safe fn tb_texture_create(width: u32, height: u32, rgba: &[u8]) -> i32;
    pub safe fn tb_texture_destroy(texture: i32) -> i32;
    pub safe fn tb_images_set(kind: u32, side: u32, layers: u32, blocks: &[u8]) -> i32;
    pub safe fn tb_frame_draw(
        camera: &Camera,
        draws: &[Draw],
        lines: &[LineVertex],
        quads: &[Quad],
        mirror: &Mirror,
        mirror_draws: &[Draw],
        sides: &[Side],
        side_draws: &[Draw],
        headset: &Headset,
    ) -> i32;
    pub safe fn tb_frame_wait() -> i32;
    pub safe fn tb_draw_offscreen(
        width: u32,
        height: u32,
        camera: &Camera,
        draws: &[Draw],
        lines: &[LineVertex],
        quads: &[Quad],
        mirror: &Mirror,
        mirror_draws: &[Draw],
        sides: &[Side],
        side_draws: &[Draw],
        headset: &Headset,
        rgba: &mut [u8],
    ) -> i32;
    pub safe fn tb_debug_provoke_validation() -> i32;

    pub safe fn tb_vr_state(out: &mut RawState) -> i32;
    pub safe fn tb_vr_eyes(out: &mut [HeadEye]) -> i32;
    pub safe fn tb_vr_centre() -> i32;

    pub safe fn tb_audio_push(samples: &[f32]) -> i32;
    pub safe fn tb_audio_queued() -> i32;
}
