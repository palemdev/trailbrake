//! The file of the trees' shapes, `content/images/trees.shapes`. `assets/trees/trees.py` makes it.
//!
//! ```text
//! "TBTS"  version u32  kinds u32  0 u32  digest u64
//! for each kind, for each of three distances from near to far: vertices u32  indices u32
//! for each of those again: the vertices, and then the indices as u32
//! ```
//!
//! A vertex is its place in m from the tree's foot, as three `f32`, and then where it is on its sheet, from 0 to 65535 as
//! two `u16`, its normal times 127 as three `i8`, how much of the sky it sees, the square roots of its colour, and what it
//! is: bit 0 tells bark from leaves, and the others are the sheet. All of these are a byte each, and the colour is three.
//! All numbers are little-endian. In version 16, which only the plants of the quality "photo" have, 65535 on a sheet is 16 times
//! its width, since bark repeats, and the sheets are those from `Images::PLANTS` on. The digest is that of files of images, so that a damaged file is told of.

use super::images::digest;
use math::vec3;
use tb_types::{Images, Finish, Material, Shape, Vertex};

const MAGIC: u32 = 0x5354_4254;
const VERSION: u32 = 1;
/// Far from the other in its bits, so that a damaged file of one is not taken for the other.
const PHOTO_VERSION: u32 = 16;
const HEADER: usize = 24;
const VERTEX_BYTES: usize = 24;
/// So many shapes has each kind of tree: from near, from further away, and from far away. The last ones may be empty.
pub const DISTANCES: usize = 3;
/// Of kinds and of bytes. A whole town of the quality "photo" needs more than a forest.
const MOST_KINDS: usize = 128;
const MOST_FILE: usize = 20_000_000;
const MOST_PHOTO_KINDS: usize = 512;
const MOST_PHOTO_FILE: usize = 60_000_000;
/// Of one shape. A larger number is refused before anything is calculated with it.
const MOST: u32 = 100_000;

/// One kind of tree, standing at the origin.
#[derive(Clone, Debug)]
pub struct TreeShape {
    /// All of its shapes are within this height above the foot, and no further from the trunk than `reach`, in m.
    pub height: f64,
    pub reach: f64,
    pub shapes: [Shape; DISTANCES],
}

/// Takes any bytes without panicking.
pub fn read_trees(bytes: &[u8]) -> Result<Vec<TreeShape>, &'static str> {
    if bytes.len() < HEADER || bytes.len() > MOST_PHOTO_FILE || bytes.len() % 8 != 0 {
        return Err("its length is wrong");
    }
    if number(bytes, 0) != MAGIC {
        return Err("it isn't a file of trees");
    }
    let (wide, first, most_kinds, most_bytes) = match number(bytes, 4) {
        VERSION => (1.0, 0, MOST_KINDS, MOST_FILE),
        PHOTO_VERSION => (16.0, Images::PLANTS, MOST_PHOTO_KINDS, MOST_PHOTO_FILE),
        _ => return Err("it is of another version"),
    };
    if bytes.len() > most_bytes {
        return Err("its length is wrong");
    }
    if number(bytes, 12) != 0 {
        return Err("it is of another version");
    }
    let told = number(bytes, 16) as u64 | (number(bytes, 20) as u64) << 32;
    if told != digest(&bytes[HEADER..]) {
        return Err("it is damaged");
    }
    let kinds = number(bytes, 8) as usize;
    if kinds < 1 || kinds > most_kinds || bytes.len() < HEADER + kinds * DISTANCES * 8 {
        return Err("it has an impossible number of trees");
    }
    let mut at = HEADER + kinds * DISTANCES * 8;
    let mut trees = Vec::new();
    for kind in 0..kinds {
        let mut shapes = Vec::new();
        let (mut height, mut reach): (f64, f64) = (0.0, 0.0);
        for distance in 0..DISTANCES {
            let entry = HEADER + (kind * DISTANCES + distance) * 8;
            let (vertices, indices) = (number(bytes, entry), number(bytes, entry + 4));
            if vertices > MOST || indices > MOST || indices % 3 != 0 {
                return Err("a tree is too large");
            }
            let (from, middle) = (at, at + vertices as usize * VERTEX_BYTES);
            at = middle + indices as usize * 4;
            if at > bytes.len() {
                return Err("it is too short");
            }
            let mut shape = Shape { vertices: Vec::new(), indices: Vec::new() };
            for i in 0..vertices as usize {
                let vertex = vertex(&bytes[from + i * VERTEX_BYTES..from + (i + 1) * VERTEX_BYTES], wide, first)?;
                let [x, y, z] = vertex.position;
                height = height.max(z as f64);
                reach = reach.max((x as f64).hypot(y as f64));
                shape.vertices.push(vertex);
            }
            for i in 0..indices as usize {
                let index = number(bytes, middle + i * 4);
                if index >= vertices {
                    return Err("a triangle has no corner");
                }
                shape.indices.push(index);
            }
            shapes.push(shape);
        }
        let Ok(shapes) = shapes.try_into() else { return Err("a tree has no shapes") };
        trees.push(TreeShape { height, reach, shapes });
    }
    if bytes.len() - at >= 8 {
        return Err("it is too long");
    }
    Ok(trees)
}

/// `at` is in the bytes.
fn number(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// `wide` and `first` are what its place on a sheet is times, and the first of the file's sheets.
fn vertex(bytes: &[u8], wide: f64, first: u32) -> Result<Vertex, &'static str> {
    let part = |i: usize| f32::from_bits(number(bytes, 4 * i)) as f64;
    let place = vec3(part(0), part(1), part(2));
    // No tree is larger, and the comparison refuses what isn't a number.
    if !(place.length() < 100.0) {
        return Err("a tree is too large");
    }
    let across = number(bytes, 12);
    let normal = |i: usize| bytes[16 + i] as i8 as f64;
    let colour = |i: usize| (bytes[20 + i] as f64 / 255.0) * (bytes[20 + i] as f64 / 255.0);
    let what = bytes[23] as u32;
    let material = if what & 1 == 1 { Material::Plain } else { Material::Leaves };
    let finish = Finish::new(material, [colour(0), colour(1), colour(2)]).seeing(bytes[19] as f64 / 255.0);
    let vertex = finish.vertex(place, vec3(normal(0), normal(1), normal(2)));
    let on = [(across & 0xffff) as f64 / 65535.0 * wide, (across >> 16) as f64 / 65535.0 * wide];
    Ok(vertex.on_sheet(first + (what >> 1), on))
}
