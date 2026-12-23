//! What a HUD and a log print.
#[derive(Debug, Clone, PartialEq)]
struct Lap {
    number: u32,
    time: Option<f64>,
    sectors: [f32; 3],
}
fn main() {
    let lap = Lap { number: 7, time: Some(83.4567), sectors: [27.5, 28.25, 27.75] };
    let width = 10;
    println!("{:>8.3}|{:<8}|{:^8}|{:08.2}|{:+}", 83.4567, "left", "mid", -3.14159, 5);
    println!("{:#06x} {:b} {:e} {:>width$.1} {:.*}", 255, 5, 1234.5, 2.25, 2, 1.0 / 3.0);
    println!("{lap:?}");
    println!("{lap:#?}");
    println!("{:?} {:?} {:?}", "tab\t\"q\"", 'x', (1.0_f64, 1e21_f64, 1e-7_f64, f64::NAN));
    println!("{}:{:02}.{:03}", 1, 23, 457);
}
