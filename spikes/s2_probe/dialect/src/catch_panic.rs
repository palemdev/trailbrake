//! Going on after a panic.
fn main() {
    let result = std::panic::catch_unwind(|| {
        let empty: Vec<u32> = Vec::new();
        empty[0]
    });
    println!("{}", result.is_err());
}
