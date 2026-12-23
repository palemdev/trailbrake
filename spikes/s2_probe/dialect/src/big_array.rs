//! A megabyte in a `Vec`, a `Box` of an array and a two-dimensional grid.
fn main() {
    let grid = vec![[0.0_f32; 64]; 4096];
    let boxed: Box<[u8; 1 << 20]> = Box::new([1; 1 << 20]);
    let slice: Box<[u64]> = vec![2; 1000].into_boxed_slice();
    println!("{} {} {}", grid.len() * grid[0].len(), boxed[77], slice[999]);
}
