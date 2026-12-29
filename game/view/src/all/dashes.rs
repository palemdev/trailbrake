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
    /// From 0, where the car is slow enough for it, over 1, where it has to brake, to 2, where it is far too fast.
    pub heat: f64,
    /// From 0, where it isn't there, to 1.
    pub solid: f64,
}

/// In m. The road is drawn up to 4 mm beside where it is, and a dash is flat.
const LENGTH: f64 = 3.2;
/// Where one has to brake they are wider, since one has to see them from afar.
const WIDTH: f64 = 0.42;
const BRAKING_WIDTH: f64 = 0.6;
const ABOVE: f64 = 0.02;
/// At most, so that the road shows through.
const SOLID: f64 = 0.85;

/// Of their own light at night, or their colours would only show where a lamp shines.
const SHINE: f64 = 0.3;

/// For a heat of 0, 1 and 2. They differ in brightness too, for whoever can't tell red from green.
const COLOURS: [[f64; 3]; 3] = [[0.50, 0.80, 0.58], [1.0, 0.24, 0.01], [0.50, 0.004, 0.008]];

/// 1 m long and wide.
pub(super) fn shape() -> Shape {
    let mut builder = Builder::new();
    let white = Finish::new(Material::Lantern, [1.0, 1.0, 1.0]);
    let [a, b, c, d] = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(x, y)| builder.vertex(vec3(x, y, 0.0), UP, white));
    builder.joined(a, b, c, d);
    let mut shape = builder.finish();
    for vertex in &mut shape.vertices {
        *vertex = vertex.placed([SHINE, 0.0]);
    }
    shape
}

/// They are see-through, and a ghost car must not follow them directly.
pub(super) fn draws(draws: &mut Vec<Draw>, mesh: Mesh, dashes: &[Dash], eye: Vec3) {
    for dash in dashes {
        let heat = math::clamp(dash.heat, 0.0, 2.0);
        let left = dash.normal.cross(dash.forward);
        let axes = Mat3 { x: dash.forward * LENGTH, y: left * math::blend(WIDTH, BRAKING_WIDTH, heat.min(1.0)), z: dash.normal };
        let (from, share) = if heat < 1.0 { (0, heat) } else { (1, heat - 1.0) };
        let [red, green, blue] = [0, 1, 2].map(|i| math::blend(COLOURS[from][i], COLOURS[from + 1][i], share) as f32);
        let tint = [red, green, blue, (SOLID * math::clamp(dash.solid, 0.0, 1.0)) as f32];
        let place = dash.position + dash.normal * ABOVE - eye;
        draws.push(Draw { flags: Draw::GHOST, ..Draw::new(mesh, Mat4::of(&axes, place).to_f32(), tint) });
    }
}
