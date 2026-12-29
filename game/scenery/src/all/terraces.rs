//! Earth below what stands on a slope. A grandstand is as high all through as the ground at its front, so where the land
//! falls away behind it, its back would hang in the air. Here the ground goes on level below it, and then down to the
//! land. Like the banks it is only in the picture, and only behind the walls, where no car gets.

use super::Piece;
use super::build::{Builder, Coat};
use super::ground::Stations;
use super::plots::Plot;
use super::scene::Scene;
use super::{country, ground, harbour, sea, stands, town};
use math::{UP, Vec3, smooth_step, vec3};
use std::collections::BTreeMap;
use tb_types::Material;
use track::parts::Parts;

/// How far the level ground goes on around a building, in m.
const MARGIN: f64 = 1.5;
/// No earth is further from its building than this, in m. The land would have to be 23 m lower there.
const REACH: f64 = 30.0;
/// How much higher the earth is at most for each m away from where it has to end.
const STEEP: f64 = 1.5;
/// It ends so far behind a wall's face, in m, since boards, lamps, masts and marshals stand on the ground up to there.
const BEHIND_WALL: f64 = 3.5;
/// It ends so far from a house and the sea, in m. That is more than from corner to corner of the mesh, or else a slope
/// would begin in the water. The shade at a house's foot lies on the ground there.
const CLEAR: f64 = 1.5;
/// From one point of the mesh to the next, in m.
pub(super) const STEP: f64 = 1.0;

/// The ground that a building needs, or that a short part of a long one does. The plot's middle is as high as it stands.
#[derive(Clone, Copy)]
pub(super) struct Slab {
    pub plot: Plot,
    /// By how much it rises for each m along the plot's first side.
    pub tilt: f64,
    /// How far the building's own walls go down below this. Only where the land is lower, it needs earth.
    pub deep: f64,
}

impl Slab {
    /// How high it is where it is nearest to a place.
    pub fn high_at(&self, x: f64, y: f64) -> f64 {
        let ([along, _], [long, _]) = self.plot.place(x, y);
        self.plot.middle.z + self.tilt * math::clamp(along, -long, long)
    }

    /// Whether the land is lower than it anywhere below it.
    fn hangs(&self, track: &Parts, scene: &Scene) -> bool {
        self.plot.spots().any(|spot| country::land(track, scene, spot.x, spot.y).z < self.high_at(spot.x, spot.y) - self.deep)
    }
}

/// How high earth may be on the ground at a place, because of the wall and the sea. Houses may leave less.
pub(super) fn most(track: &Parts, scene: &Scene, x: f64, y: f64) -> f64 {
    STEEP * (country::behind_wall(track, x, y) - BEHIND_WALL).min(sea::inland(&scene.shores, x, y) - CLEAR)
}

/// How much lower than its building the earth is, this far away from it: at first not at all, and then more and more.
fn fallen(away: f64) -> f64 {
    let out = (away - MARGIN).max(0.0);
    out * (0.4 + 0.015 * out)
}

pub(super) struct Terraces {
    /// Those that need earth.
    hanging: Vec<Slab>,
    /// The others, and houses, whose walls go down as far as the land does. None of them is buried.
    others: Vec<Slab>,
    houses: Vec<Plot>,
}

impl Terraces {
    pub fn new(track: &Parts, scene: &Scene) -> Terraces {
        let mut slabs = stands::slabs(track);
        slabs.extend(country::slabs(track, scene));
        slabs.extend(harbour::slabs(track, scene));
        let (hanging, others): (Vec<Slab>, Vec<Slab>) = slabs.into_iter().partition(|slab| slab.hangs(track, scene));
        let houses = if hanging.is_empty() { Vec::new() } else { town::lots(track, scene).iter().map(|lot| lot.plot).collect() };
        Terraces { hanging, others, houses }
    }

    /// The ground with the banks and with this earth on it.
    pub fn land(&self, track: &Parts, scene: &Scene, x: f64, y: f64) -> Vec3 {
        let mut land = country::land(track, scene, x, y);
        land.z += self.rise(track, scene, land);
        land
    }

    /// Those that matter within so many metres of a place, for many places near each other.
    fn near(&self, middle: Vec3, wide: f64) -> Terraces {
        let is_near = |plot: &Plot| plot.away(middle.x, middle.y) < REACH + wide;
        let slabs = |slabs: &[Slab]| slabs.iter().copied().filter(|slab| is_near(&slab.plot)).collect();
        let houses = self.houses.iter().copied().filter(is_near).collect();
        Terraces { hanging: slabs(&self.hanging), others: slabs(&self.others), houses }
    }

    /// How high the earth is on the land, which has its banks already.
    fn rise(&self, track: &Parts, scene: &Scene, land: Vec3) -> f64 {
        let Vec3 { x, y, z } = land;
        let mut top = f64::NEG_INFINITY;
        for slab in &self.hanging {
            let away = slab.plot.away(x, y);
            if away < REACH {
                top = top.max(slab.high_at(x, y) - fallen(away));
            }
        }
        if top <= z {
            return 0.0;
        }
        for slab in self.hanging.iter().chain(&self.others) {
            let away = slab.plot.away(x, y);
            if away < REACH {
                top = top.min(slab.high_at(x, y) + STEEP * away);
            }
        }
        let mut most = most(track, scene, x, y);
        for house in &self.houses {
            most = most.min(STEEP * (house.away(x, y).min(REACH) - CLEAR));
        }
        (top - z).min(most).max(0.0)
    }
}

/// Like the ground around it: in a town and on a quay it is paved, and elsewhere there is grass, or a forest's floor. It is
/// as dark below trees and stands.
fn coat(track: &Parts, scene: &Scene, stations: &Stations, point: Vec3, normal: Vec3) -> Coat {
    let mut grass = country::grass(point, normal);
    grass.finish = grass.finish.seeing(stations.canopy.open_at(point.x, point.y));
    if scene.paved > 0.0 {
        let offset = track.lay.line.search(point.x, point.y).across.abs();
        return Coat { over: (Material::Paving, ground::paving(scene.paved, &scene.shores, offset, point.x, point.y)), ..grass };
    }
    grass.over.1 = grass.over.1.max(ground::FLOOR * stations.canopy.floor_at(point.x, point.y));
    grass
}

/// A mesh over the land, where there is earth on it.
pub(super) fn terraces(track: &Parts, scene: &Scene, stations: &Stations, terraces: &Terraces, pieces: &mut Vec<Piece>) {
    /// So many points are along one side of a piece.
    const SQUARE: i64 = 40;
    /// One more on each side, for the normals.
    const COUNT: usize = SQUARE as usize + 3;
    let mut squares: BTreeMap<(i64, i64), Builder> = BTreeMap::new();
    for slab in &terraces.hanging {
        let Plot { middle, sides: [a, b] } = slab.plot;
        let (wide, long) = (a.x.abs() + b.x.abs() + REACH, a.y.abs() + b.y.abs() + REACH);
        let number = |at: f64| (at / (STEP * SQUARE as f64)).floor() as i64;
        for i in number(middle.x - wide)..number(middle.x + wide) + 1 {
            for j in number(middle.y - long)..number(middle.y + long) + 1 {
                squares.entry((i, j)).or_insert_with(Builder::new);
            }
        }
    }
    for ((i, j), mut builder) in squares {
        let half = 0.5 * SQUARE as f64 * STEP;
        let middle = vec3(2.0 * half * i as f64 + half, 2.0 * half * j as f64 + half, 0.0);
        // To its corners, with the points around it.
        let near = terraces.near(middle, 1.5 * half);
        let mut points = Vec::with_capacity(COUNT * COUNT);
        for row in 0..COUNT as i64 {
            for column in 0..COUNT as i64 {
                let land = country::land(track, scene, (i * SQUARE + column - 1) as f64 * STEP, (j * SQUARE + row - 1) as f64 * STEP);
                let rise = near.rise(track, scene, land);
                // Where nothing rises, it is just below the ground, and else as high as `land` says.
                points.push((land + UP * (rise - 0.25 * (1.0 - smooth_step(0.0, 0.1, rise))), rise));
            }
        }
        let mut vertices: Vec<Option<u32>> = vec![None; COUNT * COUNT];
        for row in 1..COUNT - 2 {
            for column in 1..COUNT - 2 {
                let first = row * COUNT + column;
                let corners = [first, first + 1, first + COUNT + 1, first + COUNT];
                if corners.iter().all(|&corner| points[corner].1 <= 0.0) {
                    continue;
                }
                let [a, b, c, d] = corners.map(|corner| {
                    *vertices[corner].get_or_insert_with(|| {
                        let ahead = points[corner + 1].0 - points[corner - 1].0;
                        let normal = ahead.cross(points[corner + COUNT].0 - points[corner - COUNT].0).normalized_or(UP);
                        builder.coated(points[corner].0, normal, coat(track, scene, stations, points[corner].0, normal))
                    })
                });
                builder.quad(a, b, c, d);
            }
        }
        builder.finish(pieces);
    }
}
