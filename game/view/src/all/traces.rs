//! What driving leaves behind, as the picture shows it: flat pieces of smoke that face the camera, and marks on the road.

use effects::{Kind, Mark, Seen};
use math::{clamp, smooth_step, vec3, Mat3, Mat4, UP};
use tb_types::{Draw, Finish, Material, Mesh, Shape};

use super::screens::{Views, NOWHERE};

/// Eight corners round a circle of radius 1. Those of a square would cost the graphics card a quarter more, for nothing.
pub(super) fn puff() -> Shape {
    const OUT: f64 = 1.0824; // so that the circle fits
    let corner = |i: u32| {
        let angle = (i as f64 + 0.5) * std::f64::consts::FRAC_PI_4;
        [OUT * angle.cos(), OUT * angle.sin()]
    };
    flat(Material::Glow, &[0, 1, 2, 3, 4, 5, 6, 7].map(corner))
}

/// From 0 to 1 along the mark, and from -1 to 1 across.
pub(super) fn mark() -> Shape {
    flat(Material::Rubber, &[[0.0, -1.0], [1.0, -1.0], [1.0, 1.0], [0.0, 1.0]])
}

/// Its corners go round it.
fn flat(material: Material, corners: &[[f64; 2]]) -> Shape {
    let indices = (2..corners.len() as u32).flat_map(|i| [0, i - 1, i]).collect();
    let mut shape = Shape { vertices: Vec::new(), indices };
    for &[x, y] in corners {
        let mut vertex = Finish::new(material, [1.0, 1.0, 1.0]).vertex(vec3(x, y, 0.0), UP);
        vertex.place = [x as f32, y as f32];
        shape.vertices.push(vertex);
    }
    shape
}

/// Smoke right before the camera would fill the picture. It fades in between these distances, in m.
const NEAREST: (f64, f64) = (0.8, 3.0);
/// What is thinner isn't drawn.
const THINNEST: f64 = 0.012;
/// The pieces cost by the area that they cover, and with a long lens behind many cars they lie many deep. From the first to the
/// second of these, in pictures full of smoke, fewer of them are left, down to `FEWEST`, and each hides more for it.
const CROWDED: (f64, f64) = (3.0, 16.0);
const FEWEST: f64 = 0.5;
/// So wide is the band of `lot` in which a piece fades as there are fewer, so that none is gone at once.
const FADES: f64 = 0.1;

/// From 0 to 1, and those with a high one go first. `chance` itself also says how high and large a piece gets, so without the
/// high ones the whole cloud would be lower.
pub(super) fn lot(chance: f64) -> f64 {
    (chance * 977.0).fract()
}

/// Smoke and dust in the picture, each with its distance from the camera, from the furthest to the nearest.
pub(super) fn puffs(all: &[Seen], mesh: Mesh, views: &Views) -> Vec<(f64, Draw)> {
    let eye = &views.eye;
    let mut shown = Vec::with_capacity(all.len());
    let mut covered = 0.0;
    for puff in all {
        let middle = puff.middle - eye.position;
        let far = middle.length();
        let thick = puff.thick * clamp((far - NEAREST.0) / (NEAREST.1 - NEAREST.0), 0.0, 1.0);
        let hidden = views.hidden(middle, puff.radius);
        if thick < THINNEST || hidden == NOWHERE {
            continue;
        }
        // Of the picture, without what lies beyond its edge.
        let across = puff.radius / far.max(puff.radius);
        covered += (0.25 * std::f64::consts::PI * across * across * views.lens.across * views.lens.upward).min(1.0);
        shown.push((puff, middle, far, thick, hidden));
    }
    let left = 1.0 + (FEWEST - 1.0) * smooth_step(CROWDED.0, CROWDED.1, covered);
    let mut draws = Vec::with_capacity(shown.len());
    for (puff, middle, far, thick, hidden) in shown {
        let stays = clamp((left * (1.0 + FADES) - lot(puff.chance)) / FADES, 0.0, 1.0);
        let thick = (1.0 - (1.0 - thick.min(1.0)).powf(1.0 / left)) * stays;
        if thick < THINNEST {
            continue;
        }
        let (forward, radius) = (middle.normalized_or(eye.forward), puff.radius);
        let right = forward.cross(UP).normalized_or(-eye.left);
        let axes = Mat3 { x: right * radius, y: right.cross(forward) * radius, z: forward * radius };
        // The kind, what tells one from another, the ground below, and how thick it is.
        let kind = match puff.kind {
            Kind::Smoke => 0.0,
            Kind::Dust => 1.0,
            Kind::Gravel => 2.0,
            Kind::Spray => 3.0,
        };
        let tint = [kind, puff.chance as f32, (puff.ground - eye.position.z) as f32, thick as f32];
        draws.push((far, Draw { flags: Draw::GLASS | hidden, ..Draw::new(mesh, Mat4::of(&axes, middle).to_f32(), tint) }));
    }
    draws.sort_by(|a, b| b.0.total_cmp(&a.0));
    draws
}

/// So much nearer to the camera are marks drawn than they are, as a share of their distance, and so high above the road, in
/// m. The first changes nothing in the picture but what hides what.
const PULLED: f64 = 0.003;
const RAISED: f64 = 0.008;
/// About as wide as a mark, in m.
const WIDTH: f64 = 0.2;

/// Marks on the road.
pub(super) fn marks(draws: &mut Vec<Draw>, all: &[Mark], mesh: Mesh, views: &Views) {
    let position = views.eye.position;
    // The width of a mark is less than a pixel beyond this.
    let sight = views.lens.pixels * WIDTH;
    for mark in all {
        let [from, to] = mark.ends;
        let (along, start) = (to - from, from - position);
        let middle = start + along * 0.5;
        if middle.length() > sight {
            continue;
        }
        let hidden = views.hidden(middle, 0.5 * along.length() + WIDTH);
        if hidden == NOWHERE {
            continue;
        }
        let near = 1.0 - PULLED;
        let axes = Mat3 { x: along * near, y: mark.side * near, z: UP };
        let place = (start + vec3(0.0, 0.0, RAISED)) * near;
        let tint = [1.0, 1.0, 1.0, mark.dark as f32];
        draws.push(Draw { flags: Draw::GLASS | hidden, ..Draw::new(mesh, Mat4::of(&axes, place).to_f32(), tint) });
    }
}

/// Of all pieces that are left, those further away than this.
pub(super) fn beyond(puffs: &mut Vec<(f64, Draw)>, distance: f64, draws: &mut Vec<Draw>) {
    let count = puffs.iter().position(|(far, _)| *far < distance).unwrap_or(puffs.len());
    draws.extend(puffs.drain(..count).map(|(_, draw)| draw));
}
