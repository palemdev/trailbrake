//! Speed, gear, revs, pedals and messages, as rectangles on the screen. STUB: signatures are fixed.

use play::{Phase, Snapshot};
use s2_sim::Car;
use tb_backend::{Quad, Texture};

/// An image with all the letters, for the caller to upload.
pub struct Letters {
    pub width: u32,
    pub height: u32,
    /// Four bytes for each pixel.
    pub rgba: Vec<u8>,
}

pub fn letters() -> Letters {
    Letters { width: 1, height: 1, rgba: vec![255; 4] }
}

pub struct Hud {
    letters: Texture,
}

impl Hud {
    pub fn new(_car: &Car, letters: Texture) -> Hud {
        Hud { letters }
    }

    /// The rectangles of one frame, for a window of `size` pixels.
    pub fn quads(&self, _snapshot: &Snapshot, _phase: Phase, _frames_per_second: f64, _size: (u32, u32)) -> Vec<Quad> {
        let _ = self.letters;
        Vec::new()
    }
}
