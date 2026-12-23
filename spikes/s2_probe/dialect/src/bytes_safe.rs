//! Vertices as bytes for the GPU, copied number by number.
#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    position: [f32; 3],
    colour: u32,
}
fn bytes(vertices: &[Vertex]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vertices.len() * 16);
    for vertex in vertices {
        for x in vertex.position {
            out.extend_from_slice(&x.to_le_bytes());
        }
        out.extend_from_slice(&vertex.colour.to_le_bytes());
    }
    out
}
fn main() {
    let all = bytes(&[Vertex { position: [1.0, 2.0, 3.0], colour: 0xff00_ff00 }]);
    let back = f32::from_le_bytes(all[4..8].try_into().unwrap());
    println!("{} {back} {}", all.len(), u32::from_le_bytes([all[12], all[13], all[14], all[15]]));
}
