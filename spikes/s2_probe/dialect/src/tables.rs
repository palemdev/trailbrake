//! Tables that a `const fn` works out, a macro and a lazy static.
use std::sync::OnceLock;
const fn squares() -> [u32; 64] {
    let mut table = [0; 64];
    let mut i = 0;
    while i < 64 {
        table[i] = (i * i) as u32;
        i += 1;
    }
    table
}
static SQUARES: [u32; 64] = squares();
const NAMES: &[(&str, f64)] = &[("tarmac", 1.0), ("grass", 0.4)];
macro_rules! channels {
    ($($name:ident: $unit:literal),* $(,)?) => {
        #[derive(Default)]
        struct Channels { $($name: f64),* }
        impl Channels {
            const UNITS: &'static [&'static str] = &[$($unit),*];
            fn all(&self) -> Vec<f64> { vec![$(self.$name),*] }
        }
    };
}
channels! { speed: "m/s", yaw: "rad/s" }
static SINES: OnceLock<Vec<f64>> = OnceLock::new();
fn main() {
    let sines = SINES.get_or_init(|| (0..4).map(|i| (i as f64).sin()).collect());
    let channels = Channels { speed: 3.0, ..Default::default() };
    println!("{} {:?} {:?} {:?} {:.4}", SQUARES[9], NAMES[1], channels.all(), Channels::UNITS, sines[1]);
}
