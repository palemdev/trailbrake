//! Frames as files.

use crate::painter::graphics;
use std::fs::File;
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

/// `rgba` has four bytes for each pixel, from the top row down. The file is a binary PPM, which has no alpha.
pub fn write(path: &str, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let mut bytes = format!("P6\n{width} {height}\n255\n").into_bytes();
    for i in 0..rgba.len() {
        if i % 4 != 3 {
            bytes.push(rgba[i]);
        }
    }
    match File::create(path) {
        Ok(mut file) => match file.write_all(&bytes) {
            Ok(()) => Ok(()),
            Err(error) => Err(format!("can't write the picture {path}: {error}")),
        },
        Err(error) => Err(format!("can't create the picture {path}: {error}")),
    }
}
