//! What the backend counts. It crosses to C as it is, as `TbStats`.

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
    };
}
