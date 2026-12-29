//! The racing line: dashes that lie on the road, for the player's eyes only.

use math::{vec3, Mat3, Mat4, Vec3, UP};
use tb_types::{Draw, Finish, Material, Mesh, Shape};

use super::mesh::Builder;

/// One dash on the road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dash {
    /// Of its middle on the road, in the world.
    pub position: Vec3,
    /// Of length 1: along it, and up from the road.
    pub forward: Vec3,
    pub normal: Vec3,
    /// It shows where to brake.
    pub brakes: bool,
    /// From 0, where it isn't there, to 1.
    pub solid: f64,
}

/// In m. The road is drawn up to 4 mm beside where it is, and a dash is flat.
const LENGTH: f64 = 3.2;
/// Those for braking are wider, since one has to see them from afar.
const WIDTH: f64 = 0.28;
const BRAKING_WIDTH: f64 = 0.55;
const ABOVE: f64 = 0.02;
/// At most, so that the road shows through.
const SOLID: f64 = 0.85;

const BRAKING: [f32; 3] = [1.0, 0.24, 0.01];
const PLAIN: [f32; 3] = [0.62, 0.72, 0.78];

/// 1 m long and wide.
pub(super) fn shape() -> Shape {
    let mut builder = Builder::new();
    let white = Finish::new(Material::Plain, [1.0, 1.0, 1.0]);
    let [a, b, c, d] = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(x, y)| builder.vertex(vec3(x, y, 0.0), UP, white));
    builder.joined(a, b, c, d);
    builder.finish()
}

/// They are see-through, so they come after all that is solid.
pub(super) fn draws(draws: &mut Vec<Draw>, mesh: Mesh, dashes: &[Dash], eye: Vec3) {
    for dash in dashes {
        let left = dash.normal.cross(dash.forward);
        let axes = Mat3 { x: dash.forward * LENGTH, y: left * if dash.brakes { BRAKING_WIDTH } else { WIDTH }, z: dash.normal };
        let [red, green, blue] = if dash.brakes { BRAKING } else { PLAIN };
        let tint = [red, green, blue, (SOLID * math::clamp(dash.solid, 0.0, 1.0)) as f32];
        let place = dash.position + dash.normal * ABOVE - eye;
        draws.push(Draw { flags: Draw::GHOST, ..Draw::new(mesh, Mat4::of(&axes, place).to_f32(), tint) });
    }
}
