//! Which trees are drawn, and in which shape.

use super::world::on_scenery;
use super::*;

const NEAR: Mesh = Mesh(60);
const MIDDLE: Mesh = Mesh(61);
const FAR: Mesh = Mesh(62);
const BUSH: Mesh = Mesh(70);

/// A tree of 12 m and a bush of 1 m.
fn woods(trees: &[(usize, Vec3)]) -> Woods {
    let kinds = vec![
        Kind { meshes: [Some(NEAR), Some(MIDDLE), Some(FAR)], height: 12.0, reach: 3.0, least: 0.0, ends: false },
        Kind { meshes: [Some(BUSH), Some(Mesh(71)), None], height: 1.0, reach: 1.0, least: 0.0, ends: false },
    ];
    let tree = |&(kind, foot): &(usize, Vec3)| Tree { kind, foot, turn: 0.4, size: 1.0, tint: [0.9, 1.0, 1.1], front: None };
    Woods { kinds, trees: trees.iter().map(tree).collect(), photo: Default::default(), has_kits: false }
}

fn leaves(picture: &Picture) -> Vec<Draw> {
    picture.draws.iter().filter(|draw| draw.flags & Draw::LEAVES != 0).copied().collect()
}

/// What is drawn of one thing, so far ahead of the car.
/// With less than 0, it is so far to the left of the camera instead, out of sight. Its shadow falls into the picture.
fn seen(viewer: &mut Viewer, kind: usize, ahead: f64) -> Vec<Draw> {
    viewer.set_woods(woods(&[(kind, if ahead < 0.0 { vec3(-5.0, -ahead, 0.0) } else { vec3(ahead, 0.0, 0.0) })]));
    leaves(&look(viewer, &at_rest(), FRAME))
}

fn maps() -> u32 {
    Draw::MAPS.iter().sum()
}

#[test]
fn no_tree_jumps() {
    let mut viewer = on_scenery();
    let solid = |draws: &[Draw], mesh: Mesh| draws.iter().find(|draw| draw.mesh == mesh).map_or(0.0, |draw| draw.tint[3]);
    let mut before = seen(&mut viewer, 0, 10.0);
    assert!(before.len() == 1 && before[0].mesh == NEAR);
    let mut ahead = 10.0;
    while ahead < 600.0 {
        ahead *= 1.004;
        let now = seen(&mut viewer, 0, ahead);
        // One of them is always whole, or the sky would show through the tree.
        assert!(now.iter().any(|draw| draw.tint[3] == 1.0));
        for mesh in [NEAR, MIDDLE, FAR] {
            assert!((solid(&now, mesh) - solid(&before, mesh)).abs() < 0.08);
        }
        // Two shadows of one tree would be twice as much work.
        let casting = now.iter().filter(|draw| draw.flags & maps() != 0).count();
        assert!(casting == 1 || casting == 0 && ahead > 100.0);
        // They stand in the same place.
        assert!(now.iter().all(|draw| draw.transform == now[0].transform));
        before = now;
    }
    assert!(before.len() == 1 && before[0].mesh == FAR);
}

#[test]
fn small_things_end_early() {
    let mut viewer = on_scenery();
    assert!(seen(&mut viewer, 1, 5.0)[0].mesh == BUSH);
    assert!(!seen(&mut viewer, 1, 50.0).is_empty());
    assert!(seen(&mut viewer, 1, 200.0).is_empty());
    // It goes slowly, and its shadow in the middle of that.
    let (mut whole, mut faint) = (0, 0);
    for i in 0..140 {
        for draw in seen(&mut viewer, 1, 50.0 + 0.5 * i as f64) {
            whole += (draw.tint[3] >= 0.5 && draw.flags & maps() != 0) as u32;
            faint += (draw.tint[3] < 0.5) as u32;
            assert!(draw.tint[3] >= 0.5 || draw.flags & maps() == 0);
        }
    }
    assert!(whole > 10 && faint > 5, "{whole} {faint}");
    // A kind that isn't there is left out.
    assert!(seen(&mut viewer, 2, 5.0).is_empty());
}

#[test]
fn a_tree_beside_the_picture_is_there_for_its_shadow() {
    let mut viewer = on_scenery();
    assert!(seen(&mut viewer, 0, 20.0).iter().all(|draw| draw.flags & maps() != 0 && draw.flags & Draw::UNSEEN == 0));
    let behind = seen(&mut viewer, 0, -15.0);
    assert!(behind.len() == 1 && behind[0].flags & maps() != 0 && behind[0].flags & Draw::UNSEEN != 0);
    assert!(seen(&mut viewer, 0, -900.0).is_empty());
    // Also where one shape changes into the next, which a shadow doesn't show.
    for i in 0..40 {
        let behind = seen(&mut viewer, 0, -25.0 - 0.5 * i as f64);
        assert!(behind.len() == 1 && behind[0].tint[3] == 1.0 && behind[0].flags & maps() != 0);
    }
}

/// Such a camera has its shadows around the car, where hundreds of trees may stand beside the picture.
#[test]
fn a_long_lens_makes_only_what_it_sees_finer() {
    let mut viewer = on_scenery();
    viewer.set_shot(Some(Shot::Still { eye: vec3(-90.0, 0.0, 3.0), target: vec3(0.0, 0.0, 1.0), field: 2.0 }));
    viewer.set_woods(woods(&[(0, vec3(10.0, 0.0, 0.0)), (0, vec3(0.0, 45.0, 0.0))]));
    let found = leaves(&look(&mut viewer, &at_rest(), FRAME));
    // The one in the picture is there once more for its shadow.
    assert!(found.len() == 3);
    assert!(found[0].mesh == NEAR && found[0].flags == Draw::LEAVES);
    assert!(found[1..].iter().all(|draw| draw.mesh == MIDDLE && draw.flags & Draw::UNSEEN != 0 && draw.flags & maps() != 0));
}

/// A forest towards a low sun covers the whole map round the car, tree by tree. That took as long as all other shadows.
#[test]
fn at_a_low_sun_every_tree_shades_the_middle_map() {
    let mut viewer = on_scenery();
    viewer.set_sky(18.0, tb_types::Weather::Dry);
    let sun = day::sun_at(18.0);
    // All in one strip, and not on its border.
    let aside = vec3(sun.y, -sun.x, 0.0) * 3.0;
    let places: Vec<(usize, Vec3)> = (0..40).map(|i| (0, vec3(sun.x, sun.y, 0.0) * (10.0 + 1.2 * i as f64) + aside)).collect();
    viewer.set_woods(woods(&places));
    let picture = look(&mut viewer, &at_rest(), FRAME);
    let throwing = |map: usize| leaves(&picture).into_iter().filter(move |draw| draw.flags & Draw::MAPS[map] != 0).collect::<Vec<Draw>>();
    // Each of them once, and nearly all of them flat. The shader looks there for the smallest map too.
    assert!(throwing(0).is_empty() && throwing(1).len() == 40);
    assert!(throwing(1).iter().filter(|draw| draw.mesh != FAR).count() == 2);
    viewer.set_sky(day::AFTERNOON, tb_types::Weather::Dry);
    let picture = look(&mut viewer, &at_rest(), FRAME);
    assert!(leaves(&picture).iter().any(|draw| draw.flags & Draw::MAPS[0] != 0));
}

#[test]
fn the_nearest_trees_come_first() {
    let mut viewer = on_scenery();
    let places = [24.0, 12.0, 300.0, 18.0, 250.0].map(|x| (0, vec3(x, 0.0, 0.0)));
    viewer.set_woods(woods(&places));
    let picture = look(&mut viewer, &at_rest(), FRAME);
    let found: Vec<(Mesh, f64)> = leaves(&picture).iter().map(|draw| (draw.mesh, place_of(draw).x)).collect();
    assert!(found.len() == 5);
    assert!(found.windows(2).all(|pair| pair[0].1 < pair[1].1));
    // Equal ones are in a row, since the backend draws those at once.
    assert!(found.iter().map(|(mesh, _)| *mesh).collect::<Vec<Mesh>>() == [NEAR, NEAR, NEAR, FAR, FAR]);
    // One that isn't seen would break up such a row.
    viewer.set_woods(woods(&[22.0, -14.0, 26.0, -18.0].map(|x: f64| (0, if x < 0.0 { vec3(-5.0, -x, 0.0) } else { vec3(x, 0.0, 0.0) }))));
    let picture = look(&mut viewer, &at_rest(), FRAME);
    let unseen = leaves(&picture).iter().map(|draw| draw.flags & Draw::UNSEEN != 0).collect::<Vec<bool>>();
    assert!(unseen == [false, false, true, true]);
}

#[test]
fn trees_behind_are_in_the_mirror() {
    let mut viewer = on_scenery();
    viewer.set_mirror(Some([700, 30, 480, 120]));
    viewer.set_woods(woods(&[(0, vec3(-30.0, 0.0, 0.0)), (0, vec3(30.0, 0.0, 0.0))]));
    let picture = look(&mut viewer, &at_rest(), FRAME);
    let mirrored: Vec<&Draw> = picture.mirror_draws.iter().filter(|draw| draw.flags & Draw::LEAVES != 0).collect();
    // The mirror is small, so a simpler shape is enough. The picture itself has cast the shadows.
    assert!(mirrored.len() == 1 && mirrored[0].mesh == MIDDLE && mirrored[0].flags == Draw::LEAVES);
    assert!(place_of(mirrored[0]).x < 0.0);
}

/// The low quality is for slow graphics cards, and trees are what takes them the longest.
#[test]
fn the_low_quality_has_simpler_trees_and_no_undergrowth() {
    let mut viewer = on_scenery();
    let mut shapes = |quality: Quality, kind: usize, ahead: f64| -> Vec<Mesh> {
        viewer.set_quality(quality);
        seen(&mut viewer, kind, ahead).iter().map(|draw| draw.mesh).collect()
    };
    for (ahead, usual, low) in [(4.0, NEAR, NEAR), (22.0, NEAR, MIDDLE), (80.0, MIDDLE, FAR), (900.0, FAR, FAR)] {
        assert!(shapes(Quality::Medium, 0, ahead) == [usual] && shapes(Quality::High, 0, ahead) == [usual]);
        assert!(shapes(Quality::Low, 0, ahead) == [low]);
    }
    assert!(shapes(Quality::Medium, 1, 5.0) == [BUSH] && shapes(Quality::Low, 1, 5.0).is_empty());
}

#[test]
fn the_low_quality_has_simpler_trees_through_a_long_lens_too() {
    let mut viewer = on_scenery();
    viewer.set_quality(Quality::Low);
    viewer.set_shot(Some(Shot::Still { eye: vec3(-90.0, 0.0, 3.0), target: vec3(0.0, 0.0, 1.0), field: 2.0 }));
    viewer.set_woods(woods(&[(0, vec3(10.0, 0.0, 0.0)), (0, vec3(0.0, 45.0, 0.0))]));
    let found = leaves(&look(&mut viewer, &at_rest(), FRAME));
    let meshes = |is_unseen: bool| -> Vec<Mesh> {
        found.iter().filter(|draw| (draw.flags & Draw::UNSEEN != 0) == is_unseen).map(|draw| draw.mesh).collect()
    };
    // It fades from one to the other there.
    assert!(meshes(false) == [MIDDLE, FAR]);
    // This level has no middle map, and in the furthest one a flat shape is fine enough.
    assert!(meshes(true).contains(&MIDDLE) && meshes(true).contains(&FAR));
}

/// What one sees only from the air would take the graphics card a millisecond at the wheel.
#[test]
fn the_inside_of_a_forest_is_only_drawn_from_above() {
    let mut viewer = on_scenery();
    viewer.set_quality(Quality::Photo);
    let mut all = woods(&[]);
    let inside = Kind { meshes: [None, None, Some(FAR)], height: 16.0, reach: 9.0, least: 0.0, ends: false };
    all.add_photo(&[inside], &[Tree { kind: 0, foot: vec3(60.0, 0.0, 0.0), turn: 0.0, size: 1.0, tint: [1.0; 3], front: None }], true);
    viewer.set_woods(all);
    let mut solid = |height: f64| {
        viewer.set_shot(Some(Shot::Still { eye: vec3(0.0, 0.0, height), target: vec3(60.0, 0.0, 5.0), field: 1.0 }));
        let found = leaves(&look(&mut viewer, &at_rest(), FRAME));
        assert!(found.iter().all(|draw| draw.mesh == FAR && draw.flags & maps() == 0) && found.len() < 2);
        found.first().map_or(0.0, |draw| draw.tint[3])
    };
    assert!(solid(1.2) == 0.0 && solid(13.0) == 0.0 && solid(40.0) == 1.0);
    let half = solid(16.5);
    assert!(half > 0.3 && half < 0.7);
}

/// An edge of the grass that goes along with the car distracts the driver.
#[test]
fn a_lawn_ends_far_away_and_slowly() {
    let mut viewer = on_scenery();
    viewer.set_quality(Quality::Photo);
    let lawn = Kind { meshes: [Some(NEAR), Some(MIDDLE), None], height: 0.14, reach: 1.4, least: 0.0, ends: false };
    let mut solid = |ahead: f64| {
        let mut all = woods(&[]);
        all.add_photo(&[lawn], &[Tree { kind: 0, foot: vec3(ahead, 0.0, 0.0), turn: 0.0, size: 1.0, tint: [1.0; 3], front: None }], true);
        viewer.set_woods(all);
        leaves(&look(&mut viewer, &at_rest(), FRAME)).iter().map(|draw| draw.tint[3]).fold(0.0, f32::max)
    };
    assert!(solid(5.0) == 1.0 && solid(20.0) > 0.3 && solid(90.0) == 0.0);
    let mut before = 1.0;
    for i in 5..90 {
        let now = solid(i as f64);
        assert!(now <= before && before - now < 0.08, "{i}: {before} {now}");
        before = now;
    }
}

/// Its third shape takes over 15 m away without a gap, and gets thinner and ends just as the second one of another lawn.
#[test]
fn a_lawn_with_a_thinner_shape_ends_as_any_other() {
    let mut viewer = on_scenery();
    viewer.set_quality(Quality::Photo);
    let mut shown = |last: Option<Mesh>, ahead: f64| {
        let lawn = Kind { meshes: [Some(NEAR), Some(MIDDLE), last], height: 0.14, reach: 1.4, least: 0.0, ends: last.is_some() };
        let mut all = woods(&[]);
        all.add_photo(&[lawn], &[Tree { kind: 0, foot: vec3(ahead, 0.0, 0.0), turn: 0.0, size: 1.0, tint: [1.0; 3], front: None }], true);
        viewer.set_woods(all);
        let picture = look(&mut viewer, &at_rest(), FRAME);
        let solid = |mesh: Mesh| leaves(&picture).iter().filter(|draw| draw.mesh == mesh).map(|draw| draw.tint[3]).fold(0.0, f32::max);
        [solid(MIDDLE), solid(FAR)]
    };
    let (mut thinner, mut both) = (0, 0);
    for i in 10..180 {
        let ahead = 0.5 * i as f64;
        let ([usual, _], [middle, far]) = (shown(None, ahead), shown(Some(FAR), ahead));
        assert!(if far > 0.0 && middle == 0.0 { far == usual } else { middle.max(far) >= usual }, "{ahead}: {usual} {middle} {far}");
        thinner += (far > 0.0 && middle == 0.0) as usize;
        both += (far > 0.0 && middle > 0.0) as usize;
    }
    assert!(both > 2 && thinner > 30, "{both} {thinner}");
    assert!(shown(Some(FAR), 5.0)[1] == 0.0 && shown(Some(FAR), 90.0) == [0.0; 2]);
}

/// By its own height, a person would already be a rough shape 2.2 m away.
#[test]
fn small_solid_things_keep_their_near_shape_for_longer() {
    let mut viewer = on_scenery();
    viewer.set_quality(Quality::Photo);
    let mut nearest = |least: f64, ahead: f64| {
        let mut all = woods(&[]);
        let person = Kind { meshes: [Some(NEAR), Some(MIDDLE), Some(FAR)], height: 1.75, reach: 0.4, least, ends: false };
        all.add_photo(&[person], &[Tree { kind: 0, foot: vec3(ahead, 0.0, 0.0), turn: 0.0, size: 1.0, tint: [1.0; 3], front: None }], true);
        viewer.set_woods(all);
        let picture = look(&mut viewer, &at_rest(), FRAME);
        let seen = leaves(&picture).iter().any(|draw| draw.mesh == NEAR);
        seen
    };
    assert!(!nearest(0.0, 3.0) && nearest(5.0, 3.0) && !nearest(5.0, 12.0));
}

/// Two shapes of one house have many walls in the same plane. While both are there, the next one is a little further away and as much
/// larger, or they would flicker. A tree's leaves lie nowhere twice.
#[test]
fn a_solid_shape_that_comes_stands_behind_the_one_that_goes() {
    let further = |least: f64, ahead: f64| {
        let mut viewer = on_scenery();
        viewer.set_quality(Quality::Photo);
        let mut all = woods(&[]);
        let hut = Kind { meshes: [Some(NEAR), Some(MIDDLE), Some(FAR)], height: 6.0, reach: 3.0, least, ends: false };
        all.add_photo(&[hut], &[Tree { kind: 0, foot: vec3(ahead, 0.0, 0.0), turn: 0.4, size: 1.0, tint: [1.0; 3], front: None }], true);
        viewer.set_woods(all);
        let seen: Vec<Draw> = leaves(&look(&mut viewer, &at_rest(), FRAME)).into_iter().filter(|draw| draw.flags & Draw::UNSEEN == 0).collect();
        let one = |mesh: Mesh| seen.iter().find(|draw| draw.mesh == mesh).map(|draw| draw.transform);
        let (Some(goes), Some(comes)) = (one(NEAR), one(MIDDLE)) else { return None };
        // The same for its place and its size, as seen from the camera.
        Some([0, 12].map(|i| comes[i] / goes[i]))
    };
    let both = |least: f64| (20..200).find_map(|i| further(least, 0.1 * i as f64)).unwrap();
    assert!(both(5.0).iter().all(|more| (1.0002..1.001).contains(more)) && both(0.0) == [1.0; 2]);
}

/// Its two crossed pictures would shade half of its own crown. A step along the sun's way changes nothing in a map but the depth, and a
/// house, which has no such pictures, stays where it is.
#[test]
fn far_off_a_tree_stands_further_from_the_sun_in_the_shadow_map() {
    let moved = |least: f64, map: usize| {
        let mut viewer = on_scenery();
        viewer.set_quality(Quality::Photo);
        let mut all = woods(&[]);
        let tree = Kind { meshes: [Some(NEAR), Some(MIDDLE), Some(FAR)], height: 10.0, reach: 4.0, least, ends: false };
        all.add_photo(&[tree], &[Tree { kind: 0, foot: vec3(45.0, 0.0, 0.0), turn: 0.0, size: 1.0, tint: [1.0; 3], front: None }], true);
        all.has_kits = true;
        viewer.set_woods(all);
        let picture = look(&mut viewer, &at_rest(), FRAME);
        let seen = leaves(&picture);
        let foot = |draw: &Draw| vec3(draw.transform[12] as f64, draw.transform[13] as f64, draw.transform[14] as f64);
        let real = seen.iter().find(|draw| draw.flags & Draw::UNSEEN == 0).map(foot).unwrap();
        let [x, y, z] = picture.camera.light.sun_direction;
        let sun = vec3(x as f64, y as f64, z as f64);
        let shift = foot(seen.iter().find(|draw| draw.flags & Draw::MAPS[map] != 0).unwrap()) - real;
        assert!((shift + sun * shift.length()).length() < 1e-3);
        shift.length()
    };
    assert!((3.0..4.0).contains(&moved(0.0, 2)) && moved(0.0, 1) < 1e-3 && moved(5.0, 2) < 1e-3);
}

/// One sees a window from before its wall and from beside it, also in the mirror, but not from behind, and it throws no shadow. Turned
/// round, or without a wall, all of it is the other way.
#[test]
fn a_window_is_only_there_from_before_its_wall() {
    let window = Kind { meshes: [Some(NEAR), Some(NEAR), Some(NEAR)], height: 3.0, reach: 1.0, least: 0.0, ends: false };
    let shown = |foot: Vec3, front: Option<Vec3>| {
        let mut viewer = on_scenery();
        viewer.set_quality(Quality::Photo);
        viewer.set_mirror(Some([700, 30, 480, 120]));
        let mut all = woods(&[]);
        all.add_photo(&[window], &[Tree { kind: 0, foot, turn: 0.0, size: 1.0, tint: [1.0; 3], front }], true);
        viewer.set_woods(all);
        let picture = look(&mut viewer, &at_rest(), FRAME);
        let casts = leaves(&picture).iter().any(|draw| draw.flags & maps() != 0);
        let is_seen = leaves(&picture).iter().any(|draw| draw.flags & Draw::UNSEEN == 0);
        (is_seen, picture.mirror_draws.iter().any(|draw| draw.flags & Draw::LEAVES != 0), casts)
    };
    let (ahead, back) = (vec3(20.0, 0.0, 0.0), vec3(-30.0, 0.0, 0.0));
    let to_the_camera = vec3(-1.0, 0.0, 0.0);
    assert!(shown(ahead, None) == (true, false, true) && shown(back, None).1);
    assert!(shown(ahead, Some(to_the_camera)) == (true, false, false) && shown(ahead, Some(-to_the_camera)) == (false, false, false));
    assert!(shown(back, Some(-to_the_camera)).1 && !shown(back, Some(to_the_camera)).1);
    // Far off and a little behind the wall, its frame still shows past the corner of the house.
    let aslant = |angle: f64| shown(vec3(80.0, 0.0, 0.0), Some(vec3(angle.sin(), angle.cos(), 0.0))).0;
    assert!(aslant(0.3) && !aslant(0.5));
}
