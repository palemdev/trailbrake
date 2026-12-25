//! The box car of `tools/model/box_car.py`, as the converter gives it, and what becomes of it when it is damaged.
//!
//! The places here are worked out by hand from the boxes there: heights are 0.47 m less, since the ground is so far below
//! the centre of mass.

use tb_types::{AxleInfo, CarInfo, Vertex};

use super::*;

/// Bytes before the table, and in it for each part and each piece.
const TABLE: usize = 14 + 88;
const PART: usize = 2;
const PIECE: usize = 21;

fn digit(letter: u8) -> u8 {
    if letter >= b'a' { letter - b'a' + 10 } else { letter - b'0' }
}

fn box_car() -> Vec<u8> {
    let mut digits = Vec::new();
    for line in include_str!("tests/box_car.hex").lines() {
        digits.extend(line.bytes().map(digit));
    }
    digits.chunks_exact(2).map(|pair| pair[0] * 16 + pair[1]).collect()
}

fn all_of(parts: &Parts<Shape>) -> [&Shape; 12] {
    let Parts { body, cabin, driver, glass, brake_lamps, steering_wheel, front, rear } = parts;
    [
        body, cabin, driver, glass, brake_lamps, steering_wheel, &front.tyre, &front.rim, &front.caliper, &rear.tyre, &rear.rim,
        &rear.caliper,
    ]
}

/// From where to where the triangles of this finish reach.
fn reach(shape: &Shape, material: Material, colour: [f32; 3]) -> [[f32; 2]; 3] {
    let mut reach = [[99.0, -99.0]; 3];
    for index in &shape.indices {
        let vertex = &shape.vertices[*index as usize];
        if vertex.surface & 255 == material as u32 && vertex.colour == colour {
            for axis in 0..3 {
                reach[axis][0] = vertex.position[axis].min(reach[axis][0]);
                reach[axis][1] = vertex.position[axis].max(reach[axis][1]);
            }
        }
    }
    reach
}

fn assert_reach(shape: &Shape, material: Material, colour: [f32; 3], wanted: [[f32; 2]; 3]) {
    let found = reach(shape, material, colour);
    for axis in 0..3 {
        for end in 0..2 {
            assert!((found[axis][end] - wanted[axis][end]).abs() < 1e-5, "{found:?} in place of {wanted:?}");
        }
    }
}

fn near(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-5
}

const LAMP: [f32; 3] = [0.55, 0.60, 0.66];
const MIRROR: [f32; 3] = [0.75, 0.78, 0.80];
const CLOTH: [f32; 3] = [0.085, 0.080, 0.080];
const ALLOY: [f32; 3] = [0.42, 0.43, 0.46];
const DISC: [f32; 3] = [0.30, 0.29, 0.28];
const CALIPER: [f32; 3] = [0.70, 0.03, 0.02];

#[test]
fn marks_on_the_body_arrive() {
    let model = read_model(&box_car()).unwrap();
    let body = &model.parts.body;
    // The nose's lamp and the left side's mirror.
    assert_reach(body, Material::Paint, LAMP, [[2.10, 2.12], [0.10, 0.20], [-0.17, -0.12]]);
    assert_reach(body, Material::Metal, MIRROR, [[0.20, 0.30], [0.86, 0.88], [-0.07, -0.02]]);
    for colour in [LAMP, MIRROR] {
        assert!(body.vertices.iter().filter(|v| v.colour == colour).count() == 24);
    }
    // The roof.
    assert_reach(body, Material::Plastic, [0.030, 0.030, 0.034], [[-0.70, -0.66], [0.30, 0.40], [0.76, 0.78]]);
    assert_reach(body, Material::Paint, [0.016, 0.016, 0.018], [[-1.80, -1.70], [-0.10, 0.10], [0.25, 0.255]]);
    assert_reach(body, Material::Paint, [0.78, 0.245, 0.007], [[-1.845, 2.115], [-0.87, 0.87], [-0.35, 0.25]]);
}

/// The cabin's node is turned by a quarter, and the steering wheel is inside it and leans.
#[test]
fn turned_nodes_arrive() {
    let Model { places, parts, .. } = read_model(&box_car()).unwrap();
    assert_reach(&parts.cabin, Material::Plain, CLOTH, [[-0.60, -0.40], [0.10, 0.50], [0.09, 0.33]]);
    // Its top is 0.12 to 0.16 m from the centre and 0.02 m thick, and leans forward by 0.38 rad.
    assert_reach(&parts.steering_wheel, Material::Metal, ALLOY, [[0.035224, 0.068634], [-0.02, 0.02], [0.107731, 0.152296]]);
    assert!(near(places.steering_wheel, vec3(0.315, 0.33, 0.225)));
    assert!(near(places.steering_axis, vec3(0.928665, 0.0, -0.370920)));
    assert!(near(places.eye, vec3(-0.17, 0.33, 0.62)) && near(places.bonnet_camera, vec3(0.825, 0.0, 0.53)));
    assert_reach(&parts.glass, Material::Glass, [0.10, 0.12, 0.12], [[0.70, 0.71], [-0.50, 0.60], [0.13, 0.43]]);
    assert_reach(&parts.brake_lamps, Material::Paint, [0.42, 0.012, 0.010], [[-1.85, -1.84], [0.50, 0.70], [0.13, 0.18]]);
    assert_reach(&parts.driver, Material::Paint, [0.80, 0.80, 0.80], [[-0.40, -0.15], [0.22, 0.44], [0.43, 0.71]]);
}

/// Each corner of the car has a wheel of its own, with a mark on the disc's outer side.
#[test]
fn wheels_arrive_at_all_four_corners() {
    let Model { places, parts, .. } = read_model(&box_car()).unwrap();
    assert!(near(places.front.centre, vec3(1.245, 0.74, -0.1755)) && near(places.rear.centre, vec3(-1.105, 0.75, -0.1764)));
    assert!((places.front.radius - 0.306).abs() < 1e-6 && (places.front.width - 0.205).abs() < 1e-6);
    assert!((places.rear.radius - 0.306).abs() < 1e-6 && (places.rear.width - 0.225).abs() < 1e-6);
    assert_reach(&parts.front.tyre, Material::Rubber, [0.030, 0.030, 0.033], [[-0.306, 0.306], [-0.1025, 0.1025], [-0.306, 0.306]]);
    assert_reach(&parts.rear.tyre, Material::Rubber, [0.030, 0.030, 0.033], [[-0.306, 0.306], [-0.1125, 0.1125], [-0.306, 0.306]]);

    let disc = |shape: &Shape, wanted| assert_reach(shape, Material::Metal, DISC, wanted);
    disc(&parts.front.rim, [[0.15, 0.18], [0.08, 0.09], [0.0, 0.02]]);
    disc(&mirrored(&parts.front.rim), [[0.15, 0.18], [-0.09, -0.08], [0.0, 0.02]]);
    disc(&parts.rear.rim, [[0.0, 0.02], [0.09, 0.10], [0.16, 0.20]]);
    disc(&mirrored(&parts.rear.rim), [[0.0, 0.02], [-0.10, -0.09], [0.16, 0.20]]);
    let caliper = |shape: &Shape, wanted| assert_reach(shape, Material::Paint, CALIPER, wanted);
    caliper(&parts.front.caliper, [[-0.20, -0.16], [-0.03, 0.05], [0.02, 0.08]]);
    caliper(&mirrored(&parts.front.caliper), [[-0.20, -0.16], [-0.05, 0.03], [0.02, 0.08]]);
    caliper(&parts.rear.caliper, [[0.16, 0.20], [-0.04, 0.06], [-0.08, -0.02]]);
    caliper(&mirrored(&parts.rear.caliper), [[0.16, 0.20], [-0.06, 0.04], [-0.08, -0.02]]);
}

/// All triangles face the way their normals point, on both sides of the car.
#[test]
fn triangles_wind_counterclockwise() {
    let model = read_model(&box_car()).unwrap();
    for shape in all_of(&model.parts) {
        for shape in [shape.clone(), mirrored(shape)] {
            assert!(!shape.indices.is_empty() && shape.indices.len() % 3 == 0);
            for triangle in shape.indices.chunks_exact(3) {
                let corner = |i: usize| {
                    let [x, y, z] = shape.vertices[triangle[i] as usize].position;
                    vec3(x as f64, y as f64, z as f64)
                };
                let [x, y, z] = shape.vertices[triangle[0] as usize].normal;
                let out = (corner(1) - corner(0)).cross(corner(2) - corner(0));
                assert!(out.normalized_or(vec3(0.0, 0.0, 0.0)).dot(vec3(x as f64, y as f64, z as f64)) > 0.98);
            }
        }
    }
}

/// The file has them as bytes, shorts and floats, or not at all.
#[test]
fn skies_arrive() {
    let model = read_model(&box_car()).unwrap();
    let skies = |shape: &Shape, colour: [f32; 3]| {
        let mut own: Vec<u32> = shape.vertices.iter().filter(|v| v.colour == colour).map(|v| v.surface >> 8).collect();
        own.dedup();
        own
    };
    assert!(skies(&model.parts.cabin, CLOTH) == [51]);
    assert!(skies(&model.parts.driver, [0.030, 0.055, 0.20]) == [103]);
    assert!(skies(&model.parts.driver, [0.80, 0.80, 0.80]) == [153]);
    assert!(skies(&model.parts.body, ALLOY) == [255]);
}

#[test]
fn every_material_has_its_number() {
    let known = [
        Material::Plain,
        Material::Glow,
        Material::Paint,
        Material::Plastic,
        Material::Rubber,
        Material::Metal,
        Material::Glass,
        Material::Steel,
        // The livery.
        Material::Paint,
    ];
    // The body's first piece is the livery, whose colour the second one gets too.
    let (first, second) = (TABLE + PART, TABLE + PART + PIECE);
    let mut bytes = box_car();
    assert!(bytes[first] == 8 && bytes[second] != 8);
    let vertex = u32_at(&bytes, first + 13) as usize;
    for number in 0..=255u8 {
        if number == 8 {
            bytes.copy_within(first + 1..first + 13, second + 1);
        }
        bytes[second] = number;
        match known.get(number as usize) {
            Some(material) => {
                let model = read_model(&bytes).unwrap();
                assert!(model.parts.body.vertices[vertex].surface & 255 == *material as u32);
            }
            None => assert_refused(&bytes, "`body` has an unknown material"),
        }
    }
}

fn assert_refused(bytes: &[u8], message: &str) {
    match read_model(bytes) {
        Ok(_) => panic!("the model was accepted, without `{message}`"),
        Err(error) => assert!(error.contains(message), "`{error}` lacks `{message}`"),
    }
}

/// The box car with other bytes at one place.
fn with(at: usize, bytes: &[u8]) -> Vec<u8> {
    let mut changed = box_car();
    changed[at..at + bytes.len()].copy_from_slice(bytes);
    changed
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Where a part starts in the table.
fn table_start(bytes: &[u8], part: usize) -> usize {
    let mut start = TABLE;
    for _ in 0..part {
        start += PART + PIECE * bytes[start + 1] as usize;
    }
    start
}

fn second_part(bytes: &[u8]) -> usize {
    table_start(bytes, 1)
}

fn vertices_start(bytes: &[u8]) -> usize {
    bytes.len() - 25 * u32_at(bytes, 6) as usize - 4 * u32_at(bytes, 10) as usize
}

#[test]
fn a_wrong_start_is_refused() {
    assert_refused(&[], "isn't a car's model");
    assert_refused(&with(0, b"TBCN"), "isn't a car's model");
    assert_refused(&with(4, &[1, 0]), "has format 1");
    assert_refused(&vec![0; 20_000_001], "has 20000001 bytes");
}

/// Before the file's length is looked at, so before anything is allocated for them.
#[test]
fn too_many_are_refused() {
    assert_refused(&with(6, &300_001u32.to_le_bytes()), "300001 vertices");
    assert_refused(&with(10, &1_000_001u32.to_le_bytes()), "1000001 indices");
    assert_refused(&with(6, &300_000u32.to_le_bytes()), "more or fewer");
    assert_refused(&with(6, &u32::MAX.to_le_bytes()), "4294967295 vertices");
    // In the table alone.
    assert_refused(&with(TABLE + PART + 13, &u32::MAX.to_le_bytes()), "more or fewer");
    assert_refused(&with(TABLE + PART + 17, &3_000_000_000u32.to_le_bytes()), "more or fewer");
}

/// A file that says the same everywhere, and yet lacks what it says.
#[test]
fn a_consistent_lie_is_refused() {
    let mut bytes = box_car();
    let (in_all, in_piece) = (u32_at(&bytes, 6), u32_at(&bytes, TABLE + PART + 13));
    bytes[6..10].copy_from_slice(&(in_all + 200_000).to_le_bytes());
    bytes[TABLE + PART + 13..TABLE + PART + 17].copy_from_slice(&(in_piece + 200_000).to_le_bytes());
    assert_refused(&bytes, "5000000 bytes are missing");
}

#[test]
fn wrong_parts_are_refused() {
    let second = second_part(&box_car());
    assert_refused(&with(TABLE, &[1]), "lacks its part `body`");
    assert_refused(&with(second, &[0]), "part 0 twice");
    assert_refused(&with(second, &[2]), "lacks its part `cabin`");
    assert_refused(&with(second, &[12]), "unknown part 12");
    assert_refused(&with(second, &[255]), "unknown part 255");
    assert_refused(&with(TABLE + 1, &[0]), "`body` is empty");
    // Left out altogether.
    let mut bytes = box_car();
    let length = PART + PIECE * bytes[second + 1] as usize;
    bytes.drain(second..second + length);
    assert_refused(&bytes, "lacks its part `cabin`");
}

#[test]
fn wrong_numbers_are_refused() {
    let start = vertices_start(&box_car());
    for wrong in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 10.001, -10.001, f32::MAX] {
        let wrong = wrong.to_le_bytes();
        for (at, place) in [
            (14, "the front wheel"),
            (30, "the front wheel"),
            (34, "the rear wheel"),
            (54, "the driver's eye"),
            (66, "the bonnet camera"),
            (78, "the steering wheel"),
            (90, "the steering axis"),
            (TABLE + PART + 1, "body"),
            (start, "body"),
            (start + 8, "body"),
            (start + 12, "body"),
        ] {
            assert_refused(&with(at, &wrong), "has the number");
            assert_refused(&with(at, &wrong), place);
        }
    }
    assert_refused(&with(26, &0f32.to_le_bytes()), "the front wheel has no size");
    assert_refused(&with(90, &0.9f32.to_le_bytes()), "the steering axis has a direction of length");
    assert_refused(&with(TABLE + PART + 1, &(-0.1f32).to_le_bytes()), "a colour below 0");
    // The first normal points straight back.
    assert!(read_model(&with(start + 12, &1f32.to_le_bytes())).is_ok());
    assert_refused(&with(start + 12, &0.99f32.to_le_bytes()), "body has a direction of length");
    assert_refused(&with(start + 16, &1f32.to_le_bytes()), "body has a direction of length");
}

#[test]
fn wrong_indices_are_refused() {
    let bytes = box_car();
    let first = bytes.len() - 4 * u32_at(&bytes, 10) as usize;
    let in_piece = u32_at(&bytes, TABLE + PART + 13);
    assert!(read_model(&with(first, &(in_piece - 1).to_le_bytes())).is_ok());
    // It is a vertex of the body, but of another material.
    assert_refused(&with(first, &in_piece.to_le_bytes()), "`body` has the index");
    assert_refused(&with(first, &u32::MAX.to_le_bytes()), "`body` has the index 4294967295");
    assert_refused(&with(bytes.len() - 4, &u32::MAX.to_le_bytes()), "`caliper_rear` has the index");
    assert_refused(&with(TABLE + PART + 17, &4u32.to_le_bytes()), "make no triangles");
    assert_refused(&with(TABLE + PART + 17, &0u32.to_le_bytes()), "make no triangles");
}

#[test]
fn every_cut_is_refused() {
    let bytes = box_car();
    for length in 0..bytes.len() {
        assert!(read_model(&bytes[..length]).is_err());
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert_refused(&longer, "1 bytes too many");
}

/// Marsaglia's xorshift.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % limit
    }
}

/// What a reader may promise of any model that it gives.
fn assert_sound(model: &Model) {
    for shape in all_of(&model.parts) {
        assert!(shape.indices.iter().all(|index| (*index as usize) < shape.vertices.len()));
        for vertex in &shape.vertices {
            assert!(vertex.position.iter().chain(&vertex.normal).chain(&vertex.colour).all(|x| x.abs() <= 10.0));
        }
        assert!(mirrored(shape).indices.len() == shape.indices.len());
    }
}

#[test]
fn changed_bytes_never_panic() {
    let bytes = box_car();
    let start = vertices_start(&bytes);
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    let (mut good, mut bad) = (0, 0);
    for round in 0..20_000 {
        let mut changed = bytes.clone();
        for _ in 0..=random.below(3) {
            // Most of what can go wrong is before the vertices.
            let at = random.below(if round % 2 == 0 { start } else { bytes.len() });
            changed[at] = match random.below(4) {
                0 => 0,
                1 => 255,
                2 => changed[at] ^ 1 << random.below(8),
                _ => random.below(256) as u8,
            };
        }
        match read_model(&changed) {
            Ok(model) => {
                assert_sound(&model);
                good += 1;
            }
            Err(error) => {
                assert!(!error.is_empty());
                bad += 1;
            }
        }
    }
    assert!(good > 1000 && bad > 1000);
}

/// The view finds the paint to change by its colour.
#[test]
fn only_the_livery_has_its_colour() {
    let good = box_car();
    assert!(read_model(&good).unwrap().livery == [0.78, 0.245, 0.007]);
    let mut others = Vec::new();
    let mut liveries = Vec::new();
    for part in 0..PARTS.len() {
        let start = table_start(&good, part);
        for piece in 0..good[start + 1] as usize {
            let at = start + PART + PIECE * piece;
            if good[at] == 8 { liveries.push(at) } else { others.push(at) }
        }
    }
    assert!(!liveries.is_empty() && others.len() > 10);
    for at in &others {
        assert_refused(&with(*at, &[8]), "the livery has two colours");
        let mut same = good.clone();
        same.copy_within(liveries[0] + 1..liveries[0] + 13, at + 1);
        // The same colour as metal or cloth is another finish.
        assert!(good[*at] == 2 || read_model(&same).is_ok());
        same[*at] = 2;
        assert_refused(&same, "something else has the livery's colour");
    }
    let mut none = good.clone();
    for at in &liveries {
        none[*at] = 2;
    }
    assert_refused(&none, "the model has no livery");
}

/// Pieces that are lost, doubled or moved, so that all behind them is at the wrong place.
#[test]
fn moved_bytes_never_panic() {
    let bytes = box_car();
    let start = vertices_start(&bytes);
    let mut random = Random(77);
    for round in 0..5000 {
        let from = random.below(if round % 2 == 0 { start } else { bytes.len() - 100 });
        let piece = bytes[from..from + 1 + random.below(99)].to_vec();
        let mut changed = bytes.clone();
        if round % 3 != 0 {
            changed.drain(from..from + piece.len());
        }
        if round % 3 != 1 {
            let to = random.below(changed.len());
            let rest = changed.split_off(to);
            changed.extend_from_slice(&piece);
            changed.extend_from_slice(&rest);
        }
        if let Ok(model) = read_model(&changed) {
            assert_sound(&model);
        }
    }
}

fn axle(position: f64, track: f64, width: f64) -> AxleInfo {
    AxleInfo {
        position,
        track,
        wheel_radius: 0.306,
        wheel_width: width,
        load_at_rest: 2500.0,
        peak_slip_ratio: 0.1,
        peak_slip_tangent: 0.1,
        warm_from: 30.0,
        warm_to: 80.0,
    }
}

fn car() -> CarInfo {
    CarInfo {
        front: axle(1.245, 1.48, 0.205),
        rear: axle(-1.105, 1.50, 0.225),
        mass_height: 0.47,
        steering_lock: 0.5585,
        idle_speed: 89.0,
        speed_limit: 785.4,
        peak_torque: 215.0,
        cylinders: 4,
        shift_speeds: Vec::new(),
        gear_ratios: Vec::new(),
    }
}

#[test]
fn a_model_fits_its_own_car_only() {
    let model = read_model(&box_car()).unwrap();
    assert!(model.check_fit(&car()).is_ok());
    let changes: [(&str, fn(&mut CarInfo, f64)); 9] = [
        ("front wheel's place forward", |car, by| car.front.position += by),
        ("front wheel's place to the left", |car, by| car.front.track += 2.0 * by),
        ("front wheel's radius", |car, by| {
            // The ground comes nearer too.
            car.front.wheel_radius += by;
            car.mass_height += by;
        }),
        ("front wheel's width", |car, by| car.front.wheel_width += by),
        ("rear wheel's place forward", |car, by| car.rear.position += by),
        ("rear wheel's place to the left", |car, by| car.rear.track += 2.0 * by),
        ("rear wheel's width", |car, by| car.rear.wheel_width += by),
        ("rear wheel's height", |car, by| car.rear.wheel_radius += by),
        ("front wheel's height", |car, by| car.mass_height += by),
    ];
    for (what, change) in changes {
        for by in [0.019, -0.019, 0.021, -0.021, f64::NAN, f64::INFINITY] {
            let mut other = car();
            change(&mut other, by);
            match model.check_fit(&other) {
                Ok(()) => assert!(by.abs() < 0.02, "{what} by {by}"),
                Err(error) => assert!(!(by.abs() < 0.02) && error.contains(what.split(' ').next().unwrap()), "{what} by {by}: {error}"),
            }
        }
    }
}
