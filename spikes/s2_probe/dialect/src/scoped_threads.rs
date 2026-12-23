//! Work on parts of one buffer at once.
use std::thread;
fn main() {
    let mut pixels = vec![0u32; 1000];
    let offset = 7;
    thread::scope(|scope| {
        for (i, part) in pixels.chunks_mut(250).enumerate() {
            scope.spawn(move || {
                for (j, pixel) in part.iter_mut().enumerate() {
                    *pixel = (i * 1000 + j) as u32 + offset;
                }
            });
        }
    });
    println!("{}", pixels.iter().map(|p| *p as u64).sum::<u64>());
}
