//! What `const_expression` does, with a function in place of the constant.
struct Ring<const N: usize> {
    items: [u32; N],
}
impl<const N: usize> Ring<N> {
    fn mask() -> usize {
        N - 1
    }
    fn at(&self, i: usize) -> u32 {
        self.items[i & Self::mask()]
    }
}
fn main() {
    let ring = Ring::<4> { items: [5, 6, 7, 8] };
    println!("{}", ring.at(6));
}
