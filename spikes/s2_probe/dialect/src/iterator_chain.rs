//! The usual adapters over telemetry.
fn main() {
    let loads = [3200.0_f64, 3100.0, 2800.0, 2900.0];
    let spins = vec![70.0_f64, 71.0, 69.5, 72.0];
    let power: f64 = loads.iter().zip(spins.iter()).map(|(load, spin)| load * spin * 0.01).sum();
    let fast: Vec<usize> = spins.iter().enumerate().filter(|(_, s)| **s > 70.5).map(|(i, _)| i).collect();
    let most = loads.iter().copied().fold(f64::MIN, f64::max);
    let least = loads.iter().copied().min_by(|a, b| a.partial_cmp(b).unwrap());
    let windows = spins.windows(2).filter(|w| w[1] > w[0]).count();
    let chunked: Vec<f64> = loads.chunks(2).map(|pair| pair.iter().sum()).collect();
    let last = spins.iter().rev().skip(1).step_by(2).take(2).any(|s| *s > 70.0);
    println!("{power:.3} {fast:?} {most} {least:?} {windows} {chunked:?} {last}");
}
