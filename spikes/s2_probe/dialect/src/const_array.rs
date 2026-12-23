//! A ring buffer whose size is a constant parameter.
#[derive(Clone, Debug)]
struct Ring<T, const N: usize> {
    items: [T; N],
    next: usize,
}
impl<T: Copy + Default, const N: usize> Ring<T, N> {
    fn new() -> Self {
        Ring { items: [T::default(); N], next: 0 }
    }
    fn push(&mut self, item: T) {
        self.items[self.next % N] = item;
        self.next += 1;
    }
    fn latest(&self) -> T {
        self.items[(self.next + N - 1) % N]
    }
}
fn sum<const R: usize, const C: usize>(table: &[[f32; C]; R]) -> f32 {
    let mut sum = 0.0;
    for row in table {
        for cell in row {
            sum += *cell;
        }
    }
    sum
}
fn main() {
    let mut ring: Ring<f32, 8> = Ring::new();
    for i in 0..11 {
        ring.push(i as f32);
    }
    println!("{} {:?} {}", ring.latest(), ring.items, sum(&[[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]));
}
