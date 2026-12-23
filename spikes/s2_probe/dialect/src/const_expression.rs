//! A constant that is worked out from a constant parameter.
struct Ring<const N: usize> {
    items: [u32; N],
}
impl<const N: usize> Ring<N> {
    const MASK: usize = N - 1;
    fn at(&self, i: usize) -> u32 {
        self.items[i & Self::MASK]
    }
}
fn main() {
    let ring = Ring::<4> { items: [5, 6, 7, 8] };
    println!("{}", ring.at(6));
}
