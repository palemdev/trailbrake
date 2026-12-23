//! The same as text.
static SHADER: &str = include_str!("text.rs");
fn main() {
    println!("{}", SHADER.as_bytes()[0]);
}
