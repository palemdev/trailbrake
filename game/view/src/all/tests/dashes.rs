//! The racing line on the road.

use super::*;
use crate::Dash;

#[test]
fn dashes_lie_on_the_road_before_all_else_that_one_sees_through() {
    let mut viewer = viewer_of(&car());
    let dash = |x: f64, brakes: bool| Dash { position: vec3(x, 1.0, 0.0), forward: FORWARD, normal: UP, brakes, solid: 1.0 };
    let snapshot = at_rest();
    viewer.set_dashes(vec![dash(60.0, false), dash(20.0, true)]);
    let picture = look(&mut viewer, &snapshot, FRAME);
    let eye = viewer.eye().unwrap();
    let seen: Vec<&Draw> = picture.draws.iter().filter(|draw| draw.mesh == WORLD.dash).collect();
    assert!(seen.len() == 2 && seen.iter().all(|draw| draw.flags == Draw::GHOST && draw.tint[3] < 1.0));
    for (draw, x) in seen.iter().zip([60.0, 20.0]) {
        let place = place_of(draw) + eye;
        assert!(are_near(vec3(place.x, place.y, 0.0), vec3(x, 1.0, 0.0), 1e-4) && place.z > 0.004 && place.z < 0.03);
    }
    // Orange has more red than blue, and the pale ones have not.
    assert!(seen[0].tint[0] < seen[0].tint[2] && seen[1].tint[0] > seen[1].tint[2]);
    let first = picture.draws.iter().position(|draw| draw.flags & (Draw::GHOST | Draw::GLASS) != 0);
    assert!(first == picture.draws.iter().position(|draw| draw.mesh == WORLD.dash));
    assert!(!picture.mirror_draws.iter().any(|draw| draw.mesh == WORLD.dash));
    viewer.set_dashes(Vec::new());
    assert!(!look(&mut viewer, &snapshot, FRAME).draws.iter().any(|draw| draw.mesh == WORLD.dash));
}
