//! A frame as a file.

use std::fs::File;
use std::io::Write;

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
