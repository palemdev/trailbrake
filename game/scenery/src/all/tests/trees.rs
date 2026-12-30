//! The file of trees, and where they stand.

use super::super::images::digest;
use super::*;
use tb_types::{Finish, Material};

/// Two kinds, each with a triangle and a square, and nothing for the last distance.
fn file() -> Vec<u8> {
    let mut dice = Dice(17);
    let mut data = Vec::new();
    for count in [3u32, 3, 4, 6, 0, 0, 3, 3, 4, 6, 0, 0] {
        data.extend_from_slice(&count.to_le_bytes());
    }
    for _ in 0..2 {
        for (corners, indices) in [(3, &[0u32, 1, 2][..]), (4, &[0, 1, 2, 0, 2, 3])] {
            for i in 0..corners {
                for part in [1.5 * i as f32, -0.5, 4.0] {
                    data.extend_from_slice(&part.to_le_bytes());
                }
                data.extend_from_slice(&(if i == 0 { 0u16 } else { 65535 }).to_le_bytes());
                data.extend_from_slice(&13107u16.to_le_bytes());
                data.extend_from_slice(&[0, 0, 127, 51, 255, 0, dice.between(0.0, 256.0) as u8, 2 + (i as u8 & 1)]);
            }
            for index in indices {
                data.extend_from_slice(&index.to_le_bytes());
            }
        }
    }
    data.resize(data.len().next_multiple_of(8), 0);
    sealed(2, data)
}

fn sealed(kinds: u32, data: Vec<u8>) -> Vec<u8> {
    let mut bytes = Vec::from(*b"TBTS");
    for number in [1, kinds, 0] {
        bytes.extend_from_slice(&number.to_le_bytes());
    }
    bytes.extend_from_slice(&digest(&data).to_le_bytes());
    bytes.extend_from_slice(&data);
    bytes
}

#[test]
fn a_file_of_trees_comes_back() {
    let trees = read_trees(&file()).unwrap();
    assert!(trees.len() == 2);
    for tree in &trees {
        assert!(tree.height == 4.0 && (tree.reach - 4.5f64.hypot(0.5)).abs() < 1e-9);
        let [near, middle, far] = &tree.shapes;
        assert!((near.vertices.len(), middle.vertices.len(), far.vertices.len()) == (3, 4, 0));
        assert!(near.indices == [0, 1, 2] && middle.indices == [0, 1, 2, 0, 2, 3] && far.indices.is_empty());
        assert!(middle.vertices[3].position == [4.5, -0.5, 4.0] && middle.vertices[3].normal() == math::UP);
        // The first corner is a leaf of the second sheet, and the next one is bark of the same.
        let expected = |material: Material, at: f64| {
            Finish::new(material, [1.0, 0.0, 0.0]).seeing(0.2).vertex(math::ZERO, math::UP).on_sheet(1, [at, 0.2])
        };
        for (i, vertex) in [expected(Material::Leaves, 0.0), expected(Material::Plain, 1.0)].into_iter().enumerate() {
            assert!(near.vertices[i].surface == vertex.surface && near.vertices[i].place == vertex.place);
        }
    }
}

#[test]
fn a_damaged_file_of_trees_is_refused() {
    let bytes = file();
    for at in 0..bytes.len() {
        assert!(read_trees(&bytes[..at]).is_err());
        for change in [1, 3, 128, 255] {
            let mut other = bytes.clone();
            other[at] ^= change;
            assert!(read_trees(&other).is_err());
        }
    }
}

/// Those of the quality "photo" have sheets of their own, on which bark repeats.
#[test]
fn plants_from_scans_have_other_sheets() {
    let mut bytes = file();
    let plain = read_trees(&bytes).unwrap();
    bytes[4] = 16;
    let photo = read_trees(&bytes).unwrap();
    let corners = |trees: &[crate::TreeShape]| -> Vec<tb_types::Vertex> { trees.iter().flat_map(|tree| &tree.shapes).flat_map(|shape| shape.vertices.clone()).collect() };
    for (a, b) in corners(&plain).iter().zip(corners(&photo)) {
        assert!(b.surface == a.surface + (128 << 16));
        assert!((0..2).all(|i| (b.place[i] - 16.0 * a.place[i]).abs() < 1e-4));
    }
}

/// A town needs more kinds than a forest, but not any number.
#[test]
fn only_photo_may_have_many_kinds() {
    let file = |version: u32, kinds: u32| {
        // Without any corners.
        let mut bytes = sealed(kinds, vec![0; kinds as usize * 24]);
        bytes[4..8].copy_from_slice(&version.to_le_bytes());
        read_trees(&bytes).map(|kinds| kinds.len())
    };
    assert!(file(1, 128) == Ok(128) && file(1, 129).is_err());
    assert!(file(16, 512) == Ok(512) && file(16, 513).is_err());
    let long = |version: u32, length: usize| {
        let mut bytes = sealed(1, vec![0; length - 24]);
        bytes[4..8].copy_from_slice(&version.to_le_bytes());
        read_trees(&bytes).err()
    };
    let wrong = Some("its length is wrong");
    assert!(long(1, 20_000_000) != wrong && long(1, 20_000_008) == wrong);
    assert!(long(16, 60_000_000) != wrong && long(16, 60_000_008) == wrong);
}

/// Someone may have made the digest fit.
#[test]
fn nothing_wrong_in_a_file_of_trees_gets_through() {
    let bytes = file();
    let mut dice = Dice(5);
    let mut read = 0;
    for _ in 0..20_000 {
        let mut data = Vec::from(&bytes[24..]);
        for _ in 0..2 {
            let at = 4 * dice.between(0.0, (data.len() / 4) as f64) as usize;
            let odd = [0, 1, 3, 4, 6, 99_999, u32::MAX, f32::NAN.to_bits(), f32::INFINITY.to_bits(), 1 << 31];
            let new = odd[dice.between(0.0, odd.len() as f64) as usize];
            data[at..at + 4].copy_from_slice(&new.to_le_bytes());
        }
        let Ok(trees) = read_trees(&sealed(2, data)) else { continue };
        read += 1;
        for shape in trees.iter().flat_map(|tree| &tree.shapes) {
            assert!(shape.indices.iter().all(|index| (*index as usize) < shape.vertices.len()));
            assert!(shape.vertices.iter().all(|vertex| vertex.position.iter().all(|part| part.abs() < 100.0)));
        }
    }
    assert!(read > 1000);
}

#[test]
fn trees_stand_on_the_ground_and_beside_the_road() {
    // The second one has walls and a road in the middle of its forests.
    let more = "[walls]\ncolumns = from, to, side, offset, height\n0, 0, 1, 12, 1\n0, 0, -1, 15, 1\n\
        [trees]\ncolumns = from, to, side, offset, depth, density\n0, 290, -1, 7, 30, 0.05\n0, 290, 1, 7, 30, 0.05\n";
    for track in [oval(), parse_track(&hairpins(60.0, more)).unwrap()] {
        let mut counts = [0; KINDS];
        for tree in trees(&track, &Scene::default()) {
            counts[tree.kind] += 1;
            let mut near = Segment::UNKNOWN;
            let ground = track.ground(tree.foot, &mut near).point;
            assert!((ground.z - tree.foot.z).abs() < 0.02);
            let place = track.place(tree.foot, &mut near).unwrap();
            let centre = track.centre(place.distance);
            let side = if place.offset > 0.0 { 0 } else { 1 };
            let edge = [centre.width_left, centre.width_right][side];
            // No bush comes through a wall.
            let gap = if tree.kind < 8 { 3.9 } else { 2.9 };
            assert!(place.offset.abs() > edge + 3.9);
            assert!(track.walls(place.distance)[side].is_none_or(|wall| place.offset.abs() > wall + gap));
            assert!(tree.size > 0.5 && tree.size < 1.5 && tree.tint.iter().all(|part| *part > 0.5 && *part < 2.5));
        }
        assert!(counts.iter().all(|count| *count > 0));
    }
}

/// How much of the sky the drawn ground sees: little in a forest, and nearly all of it on the road beside.
#[test]
fn a_forest_shades_the_ground_below_it() {
    let more = "[trees]\ncolumns = from, to, side, offset, depth, density\n0, 290, -1, 12, 40, 0.05\n";
    let track = parse_track(&hairpins(60.0, more)).unwrap();
    let trees = trees(&track, &Scene::default());
    let away = |one: Vec3, two: Vec3| (one.x - two.x).hypot(one.y - two.y);
    let (mut road, mut floor, mut meadow) = ([0.0; 2], [0.0; 2], [0.0; 2]);
    for piece in only_ground(&track) {
        for vertex in &piece.shape.vertices {
            let [x, y, z] = vertex.position;
            let place = piece.origin + vec3(x as f64, y as f64, z as f64);
            let near = trees.iter().filter(|tree| tree.kind < 8 && away(tree.foot, place) < 6.0).count();
            let far = trees.iter().all(|tree| away(tree.foot, place) > 25.0);
            let open = (vertex.surface >> 8 & 0xff) as f64 / 255.0;
            let sum = match vertex.surface & 0xff {
                material if material == Material::Asphalt as u32 && near == 0 => &mut road,
                material if material == Material::Grass as u32 && near >= 4 => &mut floor,
                material if material == Material::Grass as u32 && far => &mut meadow,
                _ => continue,
            };
            sum[0] += open;
            sum[1] += 1.0;
        }
    }
    let mean = |sum: [f64; 2]| if sum[1] > 100.0 { sum[0] / sum[1] } else { f64::NAN };
    assert!(mean(meadow) == 1.0 && mean(road) > 0.8 && mean(floor) < 0.55);
}
