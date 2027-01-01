//! Frames as a film.

use crate::painter::graphics;
use std::io::Write;
use tb_backend::Backend;
use tb_types::Scene;

/// The frames of `--film`, which all have the size of the first.
pub struct Film {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Film {
    pub fn new(width: u32, height: u32) -> Film {
        Film { width, height, rgba: vec![0u8; width as usize * height as usize * 4] }
    }

    /// Draws the scene again, since nothing can read back what the window got.
    pub fn take(&mut self, backend: &mut Backend, scene: &Scene, size: (u32, u32)) -> Result<(), String> {
        if size != (self.width, self.height) {
            return Err(String::from("the window has changed its size, and a film can't"));
        }
        backend.draw_offscreen(self.width, self.height, scene, &mut self.rgba).map_err(graphics)?;
        std::io::stdout().write_all(&self.rgba).map_err(|error| format!("can't write the film: {error}"))
    }
}
