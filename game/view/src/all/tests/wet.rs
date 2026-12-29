//! What the picture of a wet road takes from the simulation, and rain tyres.

use super::*;
use tb_types::Vertex;

#[test]
fn the_nearest_pools_come_first() {
    let all: Vec<Puddle> =
        (0..12).map(|i| Puddle { middle: vec3(100.0 * i as f64, 0.0, 0.0), on_road: [100.0 * i as f64 + 5.0, -1.0, 8.0, 1.5], depth: 2.0 + i as f64 }).collect();
    let (places, depths) = water::nearest(&all, vec3(610.0, 3.0, 1.0));
    assert!(places[0] == [605.0, -1.0, 8.0, 1.5] && depths[0] == 8.0 && depths[1] == 9.0 && depths[2] == 7.0);
    assert!(depths.iter().all(|depth| *depth > 0.0));
    // The shader stops at the first one without any depth.
    let (_, depths) = water::nearest(&all[..2], ZERO);
    assert!(depths[..3] == [2.0, 3.0, 0.0]);
}

/// A triangle across the end of the count would show all the blocks around the tyre at once.
#[test]
fn only_racing_tyres_have_a_tread_and_it_goes_evenly_around() {
    let (road, racing) = (shape_of(&car(), Part::Wheels(FRONT)), shape_of(&racing_car(), Part::Wheels(FRONT)));
    assert!(road.vertices.iter().all(|vertex| vertex.place == [0.0, 0.0]));
    let is_rubber = |vertex: &Vertex| vertex.surface & 0xff == tb_types::Material::Rubber as u32;
    assert!(racing.vertices.iter().all(|vertex| (vertex.place[1] >= 1.0) == is_rubber(vertex)));
    let mut widest = 0.0f32;
    for corners in racing.indices.chunks_exact(3) {
        let places = [0, 1, 2].map(|i| racing.vertices[corners[i] as usize].place[0]);
        widest = widest.max(places.iter().fold(0.0, |most, a| places.iter().fold(most, |most, b| most.max((a - b).abs()))));
    }
    assert!(widest > 0.5 && widest < 3.0, "{widest}");
}
