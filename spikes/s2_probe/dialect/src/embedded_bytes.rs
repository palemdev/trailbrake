//! A file in the program, as a shader would be.
static SHADER: &[u8] = include_bytes!("text.rs");
fn main() {
    println!("{}", SHADER[0]);
}
