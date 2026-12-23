//! The size of each struct that crosses to C and the offset of each field, for `//backend/tb_backend/layout`,
//! which compares them with C's.

use super::ffi::{RawConfig, RawEvent};
use super::stats::Stats;
use std::mem::{offset_of, size_of};
use tb_types::{Camera, Draw, LineVertex, Quad, Vertex};

/// Each struct's size, then its fields' offsets, in the order of `layout.c`.
///
/// A constant, since `offset_of!` in a function has no proof.
pub const LAYOUT: [usize; 50] = [
    size_of::<RawConfig>(),
    offset_of!(RawConfig, width),
    offset_of!(RawConfig, height),
    offset_of!(RawConfig, flags),
    offset_of!(RawConfig, audio_rate),
    size_of::<RawEvent>(),
    offset_of!(RawEvent, time_ns),
    offset_of!(RawEvent, kind),
    offset_of!(RawEvent, device),
    offset_of!(RawEvent, a),
    offset_of!(RawEvent, b),
    offset_of!(RawEvent, x),
    offset_of!(RawEvent, y),
    size_of::<Stats>(),
    offset_of!(Stats, frames),
    offset_of!(Stats, skipped_frames),
    offset_of!(Stats, swapchains_created),
    offset_of!(Stats, validation_errors),
    offset_of!(Stats, audio_underruns),
    offset_of!(Stats, width),
    offset_of!(Stats, height),
    size_of::<Vertex>(),
    offset_of!(Vertex, position),
    offset_of!(Vertex, normal),
    offset_of!(Vertex, colour),
    size_of::<LineVertex>(),
    offset_of!(LineVertex, position),
    offset_of!(LineVertex, colour),
    size_of::<Draw>(),
    offset_of!(Draw, transform),
    offset_of!(Draw, tint),
    offset_of!(Draw, mesh),
    offset_of!(Draw, flags),
    size_of::<Quad>(),
    offset_of!(Quad, x),
    offset_of!(Quad, y),
    offset_of!(Quad, w),
    offset_of!(Quad, h),
    offset_of!(Quad, u0),
    offset_of!(Quad, v0),
    offset_of!(Quad, u1),
    offset_of!(Quad, v1),
    offset_of!(Quad, colour),
    offset_of!(Quad, texture),
    offset_of!(Quad, flags),
    size_of::<Camera>(),
    offset_of!(Camera, view_projection),
    offset_of!(Camera, sun_direction),
    offset_of!(Camera, ambient),
    offset_of!(Camera, clear_colour),
];
