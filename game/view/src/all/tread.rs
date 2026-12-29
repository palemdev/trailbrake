//! Where on its tread each corner of a tyre is, so that the shader can cut the grooves of a rain tyre into it while the ground
//! is wet. A racing car's tyres have none in the dry.

use std::f64::consts::PI;
use tb_types::{AxleInfo, CarInfo, Material, Shape};

use super::coupe;

/// Blocks in a row around the tyre. `cut_tread` in `light.glsl` cuts between them at each whole number.
const BLOCKS: f64 = 44.0;

/// The same tyre or wheel, whose rubber has a `place`: the blocks around it, and from 1 to 3 across it, with 2 in the middle. A
/// car on road tyres gets it back as it was.
pub fn with_tread(shape: Shape, car: &CarInfo, axle: &AxleInfo) -> Shape {
    if !coupe::is_racing(car) {
        return shape;
    }
    let half = 0.5 * axle.wheel_width;
    let Shape { mut vertices, mut indices } = shape;
    // From 0 to 1 around the axle, which is y. `None` for what isn't rubber.
    let mut turns = Vec::with_capacity(vertices.len());
    for vertex in &mut vertices {
        let [x, y, z] = vertex.position;
        if vertex.surface & 0xff != Material::Rubber as u32 {
            turns.push(None);
            continue;
        }
        let turn = (z as f64).atan2(x as f64) / (2.0 * PI) + 0.5;
        vertex.place = [(turn * BLOCKS) as f32, (2.0 + (y as f64 / half).clamp(-1.0, 1.0)) as f32];
        turns.push(Some(turn));
    }
    // Where the turn is over, a triangle has corners at both ends of the count. Those at its beginning get a twin at the end.
    let mut twins: Vec<Option<u32>> = vec![None; vertices.len()];
    for corners in indices.chunks_exact_mut(3) {
        let turn_of = |corner: u32| turns.get(corner as usize).copied().flatten();
        let is_late = corners.iter().any(|corner| turn_of(*corner).is_some_and(|turn| turn > 0.75));
        for corner in corners {
            let is_early = turn_of(*corner).is_some_and(|turn| turn < 0.25);
            if !is_late || !is_early {
                continue;
            }
            let old = *corner as usize;
            if twins[old].is_none() {
                let mut twin = vertices[old];
                twin.place[0] += BLOCKS as f32;
                twins[old] = Some(vertices.len() as u32);
                vertices.push(twin);
            }
            *corner = twins[old].unwrap_or(*corner);
        }
    }
    Shape { vertices, indices }
}
