use super::*;
use crate::all::pools::{Lamp, of_lamps};
use tb_types::Material;

/// Of the light at a place in the world, where 1 is white.
fn light_at(pools: &Pools, x: f64, y: f64) -> f64 {
    let pixel = |at: f64, low: f64| ((at - low) / pools.width * pools.side as f64) as usize;
    let root = pools.bytes[pixel(y, pools.corner[1]) * pools.side as usize + pixel(x, pools.corner[0])] as f64 / 255.0;
    root * root
}

#[test]
fn a_lamp_lights_the_ground_around_it() {
    assert!(of_lamps(&[]).is_none());
    let lamp = |x: f64, y: f64| Lamp { x, y, height: 4.0, power: 1.0 };
    let pools = of_lamps(&[lamp(-100.0, 30.0), lamp(200.0, 90.0)]).unwrap();
    // As many bytes as a packed image with its smaller sizes.
    let mut bytes = 0;
    let mut side = pools.side as usize;
    while side > 0 {
        bytes += 16 * side.div_ceil(4) * side.div_ceil(4);
        side /= 2;
    }
    assert!(pools.bytes.len() == bytes);
    // By the square of the height, straight below.
    for (x, y) in [(-100.0, 30.0), (200.0, 90.0)] {
        assert!((light_at(&pools, x, y) - 5.0 / 16.0).abs() < 0.01);
        assert!((light_at(&pools, x + 6.0, y) - light_at(&pools, x, y - 6.0)).abs() < 0.01);
        assert!(light_at(&pools, x + 6.0, y) < 0.3 * light_at(&pools, x, y) && light_at(&pools, x, y + 6.0) > 0.0);
    }
    assert!(light_at(&pools, 200.0, 30.0) == 0.0 && light_at(&pools, 50.0, 60.0) == 0.0);
}

/// Whatever shines has light around it.
#[test]
fn the_light_is_where_the_lanterns_are() {
    for (text, scene, least, most) in [
        (include_str!("falkenbruch.track"), include_str!("falkenbruch.scene"), 0.02, 0.3),
        (include_str!("moewenkai.track"), include_str!("moewenkai.scene"), 0.2, 0.4),
    ] {
        let track = parse_track(text).unwrap();
        let mut scene = read_scene(scene, track.info().length).unwrap();
        let pools = pools(&track, &scene).unwrap();
        // Under a lamp it must stay well below daylight, or all that stands there looks as if it shone by itself.
        let root = *pools.bytes.iter().max().unwrap() as f64 / 255.0;
        assert!(root * root < most, "{}", root * root);
        let mut pieces = Vec::new();
        signs::masts(&track.parts(), &scene, &mut pieces);
        harbour::lamps(&track.parts(), &scene, &mut pieces);
        let mut count = 0;
        for piece in &pieces {
            for vertex in piece.shape.vertices.iter().filter(|vertex| vertex.surface & 255 == Material::Lantern as u32) {
                let [x, y, _] = vertex.position;
                let light = light_at(&pools, piece.origin.x + x as f64, piece.origin.y + y as f64);
                assert!(light > least, "{light}");
                count += 1;
            }
        }
        assert!(count > 0);
        scene.lamps.clear();
        scene.masts.clear();
        assert!(super::pools(&track, &scene).is_none());
    }
}
