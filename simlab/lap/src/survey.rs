//! Looks for places where the ground itself is wrong: a step or a kink that nobody meant to build.

use math::Vec3;
use tb_types::Segment;

use crate::layout::Layout;

/// In m: how far apart the places are at which it looks, along the track and across it, and how far to each side.
const ALONG: f64 = 0.25;
const ACROSS: f64 = 0.25;
const REACH: f64 = 20.0;
/// Two places of one kind that are nearer than this along the track are one.
const APART: f64 = 30.0;

/// How far the ground is above or below the middle between two places.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bump {
    /// In m, positive for a hump.
    pub height: f64,
    pub distance: f64,
    pub offset: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Survey {
    /// The sharpest ones first, along the track and across it, on the asphalt and beside it.
    pub along: [Vec<Bump>; 2],
    pub across: [Vec<Bump>; 2],
}

pub fn survey<L: Layout>(layout: &L) -> Survey {
    let length = layout.info().length;
    let count = (length / ALONG).round().max(3.0) as usize;
    let lanes = (2.0 * REACH / ACROSS) as usize + 1;
    let mut found = Survey::default();
    let row = |i: usize| {
        let distance = length * (i % count) as f64 / count as f64;
        let centre = layout.centre(distance);
        let mut near = Segment::UNKNOWN;
        let mut points = Vec::with_capacity(lanes);
        for k in 0..lanes {
            let offset = k as f64 * ACROSS - REACH;
            points.push(layout.ground(centre.position + centre.left * offset, &mut near).point);
        }
        (distance, centre.width_left, centre.width_right, points)
    };
    let (mut before, mut own) = (row(count - 1), row(0));
    for i in 0..count {
        let after = row(i + 1);
        let (distance, left, right, points) = &own;
        for k in 0..lanes {
            let offset = k as f64 * ACROSS - REACH;
            let height = above(before.3[k], points[k], after.3[k]);
            // With both neighbours.
            let is_on = offset + ACROSS <= *left && offset - ACROSS >= -*right;
            let side = !is_on as usize;
            note(&mut found.along[side], Bump { height, distance: *distance, offset });
            if k > 0 && k + 1 < lanes {
                let height = above(points[k - 1], points[k], points[k + 1]);
                note(&mut found.across[side], Bump { height, distance: *distance, offset });
            }
        }
        before = std::mem::replace(&mut own, after);
    }
    for list in found.along.iter_mut().chain(&mut found.across) {
        list.sort_by(|a, b| b.height.abs().total_cmp(&a.height.abs()));
        list.truncate(5);
    }
    found
}

fn above(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    b.z - 0.5 * (a.z + c.z)
}

/// Keeps the sharpest one of each stretch.
fn note(list: &mut Vec<Bump>, bump: Bump) {
    match list.last_mut() {
        Some(last) if bump.distance - last.distance < APART => {
            if bump.height.abs() > last.height.abs() {
                *last = bump;
            }
        }
        _ => list.push(bump),
    }
}

pub fn print(survey: &Survey) {
    println!("the ground's sharpest bends, as its height above the middle of two places {:.2} m apart", 2.0 * ALONG);
    for (name, bumps) in [
        ("along the track, on the asphalt", &survey.along[0]),
        ("along the track, beside the asphalt", &survey.along[1]),
        ("across, on the asphalt", &survey.across[0]),
        ("across, beside the asphalt", &survey.across[1]),
    ] {
        println!("  {name}");
        for bump in bumps {
            println!("    {:>+7.1} mm at {:>6.1} m, {:>+6.2} m from the centreline", bump.height * 1000.0, bump.distance, bump.offset);
        }
    }
}
