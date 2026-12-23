//! `std::simd`, which needs nightly in stock Rust.
use std::simd::Simd;
use std::simd::num::SimdFloat;
fn mix(out: &mut [f32], gain: f32) {
    let gains = Simd::<f32, 8>::splat(gain);
    for chunk in out.chunks_exact_mut(8) {
        let lanes = Simd::<f32, 8>::from_slice(chunk) * gains;
        lanes.copy_to_slice(chunk);
    }
}
fn main() {
    let mut samples: Vec<f32> = (0..64).map(|i| i as f32).collect();
    mix(&mut samples, 0.5);
    println!("{} {}", samples[63], Simd::<f32, 8>::from_slice(&samples[..8]).reduce_sum());
}
