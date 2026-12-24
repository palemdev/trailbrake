//! The things that S1 draws. The camera looks along x, with y to the left and z up.

use tb_backend::{Backend, Error};
use tb_types::{Camera, Draw, Light, LineVertex, Mesh, Quad, Vertex};

const NEAR: f32 = 0.1;

pub const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// At depth x, a point (x, y, z) lands on pixel (width / 2 - y / x * height / 2, height / 2 - z / x * height / 2).
pub fn camera(width: u32, height: u32) -> Camera {
    let mut view_projection = [0.0; 16];
    view_projection[3] = 1.0;
    view_projection[4] = -(height.max(1) as f32) / width.max(1) as f32;
    view_projection[9] = -1.0;
    view_projection[14] = NEAR;
    Camera {
        view_projection,
        clear_colour: [0.05, 0.1, 0.2, 1.0],
        light: Light {
            sun_direction: [-1.0, 0.0, 0.0],
            sun_colour: [0.75; 3],
            from_above: [0.25; 3],
            from_below: [0.25; 3],
            ..Light::NONE
        },
    }
}

/// A cube from -1 to 1 with 24 vertices and 36 indices.
pub fn cube(backend: &mut Backend) -> Result<Mesh, Error> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for face in 0..6u32 {
        let axis = (face / 2) as usize;
        let side = if face % 2 == 1 { 1.0 } else { -1.0 };
        for corner in 0..4u32 {
            let mut vertex = Vertex { position: [0.0; 3], normal: [0.0; 3], colour: [1.0; 3], surface: 0 };
            vertex.position[axis] = side;
            vertex.position[(axis + 1) % 3] = if corner % 2 == 1 { 1.0 } else { -1.0 };
            vertex.position[(axis + 2) % 3] = if corner / 2 == 1 { 1.0 } else { -1.0 };
            vertex.normal[axis] = side;
            vertices.push(vertex);
        }
        for corner in [0, 1, 2, 2, 1, 3] {
            indices.push(face * 4 + corner);
        }
    }
    backend.create_mesh(&vertices, &indices)
}

/// The mesh turned by `angle` about the vertical through `position`.
pub fn turned(mesh: Mesh, position: [f32; 3], angle: f32, tint: [f32; 4]) -> Draw {
    let (sin, cos) = (angle.sin(), angle.cos());
    let [x, y, z] = position;
    #[rustfmt::skip]
    let transform = [
        cos, sin, 0.0, 0.0,
        -sin, cos, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        x, y, z, 1.0,
    ];
    Draw::new(mesh, transform, tint)
}

/// A grid on the ground, two units below the eye.
pub fn grid() -> Vec<LineVertex> {
    let colour = [0.3, 0.3, 0.35, 1.0];
    let mut lines = Vec::new();
    for i in 0..21 {
        let at = i as f32 * 2.0;
        for position in [[1.0, at - 20.0, -2.0], [41.0, at - 20.0, -2.0], [1.0 + at, -20.0, -2.0], [1.0 + at, 20.0, -2.0]] {
            lines.push(LineVertex { position, colour });
        }
    }
    lines
}

/// A bar that is filled from its middle or its left end.
pub fn bar(quads: &mut Vec<Quad>, place: [f32; 4], value: f32, from_middle: bool, colour: [f32; 4]) {
    let [x, y, w, h] = place;
    quads.push(Quad::plain(x, y, w, h, [0.1, 0.1, 0.12, 0.8]));
    if from_middle {
        let (middle, length) = (x + w / 2.0, value.clamp(-1.0, 1.0) * w / 2.0);
        quads.push(Quad::plain(middle.min(middle + length), y + 2.0, length.abs(), h - 4.0, colour));
        quads.push(Quad::plain(middle - 1.0, y, 2.0, h, WHITE));
    } else {
        quads.push(Quad::plain(x, y + 2.0, value.clamp(0.0, 1.0) * w, h - 4.0, colour));
    }
}
