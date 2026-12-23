//! A plain f32 loop that a compiler could turn into vector code.
#[inline(never)]
fn mix(out: &mut [f32], from: &[f32], gain: f32) {
    let count = out.len().min(from.len());
    let (out, from) = (&mut out[..count], &from[..count]);
    for i in 0..count {
        out[i] = out[i] * 0.5 + from[i] * gain;
    }
}
fn main() {
    let mut out = vec![1.0_f32; 4096];
    let from: Vec<f32> = (0..4096).map(|i| i as f32 * 0.25).collect();
    let start = std::time::Instant::now();
    for _ in 0..20_000 {
        mix(&mut out, &from, 0.1);
    }
    let took = start.elapsed().as_secs_f64() * 1e9 / (20_000.0 * 4096.0);
    eprintln!("{took:.3} ns for each sample");
    println!("{}", out[4095]);
}
