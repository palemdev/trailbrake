//! Surfaces of several types behind `dyn`, as a track's zones would be.
trait Surface {
    fn height(&self, x: f64) -> f64;
    fn grip(&self) -> f64 {
        1.0
    }
}
struct Flat;
struct Bump {
    at: f64,
    size: f64,
}
impl Surface for Flat {
    fn height(&self, _x: f64) -> f64 {
        0.0
    }
}
impl Surface for Bump {
    fn height(&self, x: f64) -> f64 {
        if (x - self.at).abs() < 1.0 { self.size } else { 0.0 }
    }
    fn grip(&self) -> f64 {
        0.8
    }
}
fn total(zones: &[Box<dyn Surface>], x: f64) -> f64 {
    let mut sum = 0.0;
    for zone in zones {
        sum += zone.height(x) * zone.grip();
    }
    sum
}
fn first(zone: &dyn Surface) -> f64 {
    zone.height(0.0)
}
fn main() {
    let zones: Vec<Box<dyn Surface>> = vec![Box::new(Flat), Box::new(Bump { at: 2.0, size: 0.05 })];
    println!("{} {}", total(&zones, 2.5), first(&Flat));
}
