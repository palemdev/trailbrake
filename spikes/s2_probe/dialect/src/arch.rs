//! `core::arch`.
use std::arch::x86_64::{_mm_add_ps, _mm_cvtss_f32, _mm_set1_ps};
fn main() {
    let sum = unsafe { _mm_cvtss_f32(_mm_add_ps(_mm_set1_ps(1.0), _mm_set1_ps(2.0))) };
    println!("{sum}");
}
