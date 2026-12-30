//! What the backend counts. It crosses to C as it is, as `TbStats`.

use tb_types::Quality;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Stats {
    /// Frames that were shown.
    pub frames: u64,
    pub skipped_frames: u64,
    /// 1 after a start with a window.
    pub swapchains_created: u64,
    pub validation_errors: u64,
    pub audio_underruns: u64,
    /// Of the swapchain, or 0.
    pub width: u32,
    pub height: u32,
    /// How many images had their time taken on the GPU. It stays 0 if the GPU has no clock. The times below are those of
    /// the last one, in ns, and one or two frames old.
    pub timed_images: u64,
    /// All of it.
    pub image_ns: u32,
    pub world_ns: u32,
    pub shadows_ns: u32,
    pub display_ns: u32,
    pub(super) wanted_quality: u32,
    pub(super) used_quality: u32,
    /// In percent, as in `Graphics`, and in use.
    pub scale: u32,
    pub(super) lacks_memory: u32,
}

impl Stats {
    pub(super) const EMPTY: Stats = Stats {
        frames: 0,
        skipped_frames: 0,
        swapchains_created: 0,
        validation_errors: 0,
        audio_underruns: 0,
        width: 0,
        height: 0,
        timed_images: 0,
        image_ns: 0,
        world_ns: 0,
        shadows_ns: 0,
        display_ns: 0,
        wanted_quality: 0,
        used_quality: 0,
        scale: 0,
        lacks_memory: 0,
    };

    /// In use.
    pub fn quality(&self) -> Quality {
        quality_of(self.used_quality)
    }

    /// What was asked for, or what the game chose if that was left to it. The next image has it, if there is the memory.
    pub fn wanted_quality(&self) -> Quality {
        quality_of(self.wanted_quality)
    }

    /// Whether the graphics card had too little memory for what was asked for, so that something else is in use.
    pub fn lacks_memory(&self) -> bool {
        self.lacks_memory != 0
    }
}

fn quality_of(number: u32) -> Quality {
    match number {
        1 => Quality::Low,
        2 => Quality::Medium,
        3 => Quality::High,
        _ => Quality::Photo,
    }
}
