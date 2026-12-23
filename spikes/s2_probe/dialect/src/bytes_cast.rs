//! Vertices as bytes for the GPU, without a copy.
#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    position: [f32; 3],
    colour: u32,
}
fn bytes(vertices: &[Vertex]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(vertices.as_ptr() as *const u8, vertices.len() * 16) }
}
fn main() {
    let vertices = [Vertex { position: [1.0, 2.0, 3.0], colour: 0xff00_ff00 }];
    println!("{} {}", vertices[0].position[0] as u32 + vertices[0].colour % 2, bytes(&vertices).len());
}
