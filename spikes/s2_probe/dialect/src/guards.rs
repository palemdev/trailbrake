//! Guards, ranges, `let else`, `if let` chains, `matches!` and labelled breaks.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Gear {
    Reverse,
    Neutral,
    Forward(u8),
}
fn next(gear: Gear, speed: f64) -> Gear {
    match gear {
        Gear::Forward(n @ 1..=5) if speed > 10.0 * n as f64 => Gear::Forward(n + 1),
        Gear::Forward(1) if speed < 0.5 => Gear::Neutral,
        Gear::Reverse | Gear::Neutral if speed.abs() < 0.1 => Gear::Forward(1),
        other => other,
    }
}
fn ratio(gear: Gear, ratios: &[f64]) -> Option<f64> {
    let Gear::Forward(n) = gear else { return None };
    if let Some(ratio) = ratios.get(n as usize) && *ratio > 0.0 {
        return Some(*ratio);
    }
    None
}
fn main() {
    let found = 'search: {
        for i in 0..10 {
            for j in 0..10 {
                if i * j == 42 {
                    break 'search Some((i, j));
                }
            }
        }
        None
    };
    println!("{:?} {:?} {:?}", next(Gear::Forward(2), 25.0), next(Gear::Neutral, 0.0), next(Gear::Reverse, -3.0));
    println!("{:?} {found:?} {}", ratio(Gear::Forward(1), &[0.0, 3.2]), matches!(next(Gear::Forward(1), 0.0), Gear::Neutral));
}
