//! A car's model: reads the file that `tools/model/convert.py` makes, such as `content/cars/roadster.model`.
//!
//! ```text
//! "TBCM"  version u16  vertices u32  indices u32        How many there are of both in the whole file.
//! front: Wheel  rear: Wheel  driver's eye: Place  bonnet camera: Place  steering wheel: Place  its axis: Direction
//! display u8                                            Whether the car has one, 0 or 1. If so:
//!     its middle: Place  to the driver's right: Direction  up: Direction  half its width and height f32
//! the table, with the 12 parts in the order of `PARTS`, each
//!     number u8, from 0  pieces u8, and for each piece
//!         material u8  colour: red, green, blue f32  vertices u32  indices u32
//! the vertices of all pieces, each
//!     Place  normal: Direction  sky u8                  How much of the sky it sees: 255 is all of it.
//! the indices of all pieces, each u32                   Three for a triangle, from the first vertex of the piece.
//! ```
//!
//! All numbers are little-endian. A Place is x, y and z as f32, in m, and a Direction is the same with length 1. A Wheel
//! is the Place of its centre at rest, its radius f32 and its width f32. The materials are those of `material` below, with
//! numbers of the file's own, so that neither the game's nor the graphics card's can change what a file means. From 8 on
//! they are the zones of the paint, which have other colours on another car. The file has them in white. Body and cabin
//! can have all of them, the driver has the first, and nothing else has any.
//!
//! The axes are the car's: x forward, y left, z up. Places are from its centre of mass. The points of `steering_wheel` are
//! from that wheel's centre, and those of a tyre, a rim and a caliper from the centre of their wheel, which is a left one
//! that stands upright. `mirrored` makes the right one.
//!
//! Each number comes through the codec, whose reader is proved never to panic. A damaged file gives an error, or a model
//! that looks wrong. A checksum would tell, but the file comes with the game, and its maker shouldn't need one.

mod fit;
#[cfg(test)]
mod tests;

use codec::Reader;
use math::{vec3, Vec3};
use tb_types::{Finish, Material, Shape};

/// The file starts with "TBCM", whose first letter is the lowest byte.
const MAGIC: u32 = 0x4d43_4254;
/// Counts up when the format changes.
const VERSION: u16 = 3;
/// More than this is refused before anything is allocated.
pub const MOST_BYTES: usize = 20_000_000;
const MOST_VERTICES: u32 = 300_000;
const MOST_INDICES: u32 = 1_000_000;
/// Of a vertex and of an index in the file.
const VERTEX_BYTES: u64 = 25;
const INDEX_BYTES: u64 = 4;
/// No number is further from 0 than this. For most it is 10 m.
const MOST: f64 = 10.0;

/// The parts by their number in the file.
const PARTS: [&str; 12] = [
    "body",
    "cabin",
    "driver",
    "glass",
    "brake_lamps",
    "steering_wheel",
    "tyre_front",
    "rim_front",
    "caliper_front",
    "tyre_rear",
    "rim_rear",
    "caliper_rear",
];

#[derive(Clone, Debug)]
pub struct Model {
    pub places: Places,
    /// Without their paint.
    pub parts: Parts<Shape>,
    pub paint: Paint,
}

/// How many zones the paint has. `ZONES` in `tools/model/fit.py` names them.
pub const ZONES: usize = 8;

/// What each car has in its own colours. The shapes are white.
#[derive(Clone, Debug)]
pub struct Paint {
    /// Of body and cabin.
    pub zones: [Shape; ZONES],
    /// On the driver's clothes, of the first zone. It can be empty.
    pub driver: Shape,
}

/// In m from the body's centre of mass, in the car's axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Places {
    /// The left wheels, when the car stands on level ground.
    pub front: Wheel,
    pub rear: Wheel,
    /// Between the driver's eyes.
    pub eye: Vec3,
    /// Of the camera above the bonnet.
    pub bonnet_camera: Vec3,
    pub steering_wheel: Vec3,
    /// The steering wheel turns about this, which has length 1 and points away from the driver. So a turn to the left has
    /// a negative angle.
    pub steering_axis: Vec3,
    /// Not every car has one.
    pub display: Option<Display>,
}

/// The dark glass in the cabin on which the game shows its signs. It is flat and has right angles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    pub middle: Vec3,
    /// To the driver's right, and up. Both have length 1.
    pub right: Vec3,
    pub up: Vec3,
    /// Half its width and its height, in m.
    pub half: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    pub centre: Vec3,
    /// Of the unloaded tyre in m, and so is the width.
    pub radius: f64,
    pub width: f64,
}

/// What the car is made of, as shapes, or as what became of them.
#[derive(Clone, Copy, Debug)]
pub struct Parts<T> {
    pub body: T,
    pub cabin: T,
    /// Hidden from the cockpit camera.
    pub driver: T,
    /// See-through.
    pub glass: T,
    /// As they look while the car doesn't brake.
    pub brake_lamps: T,
    /// Around its own centre, turned as it is in the car when it steers straight ahead.
    pub steering_wheel: T,
    pub front: WheelParts<T>,
    pub rear: WheelParts<T>,
}

/// Of a left wheel, around its centre.
#[derive(Clone, Copy, Debug)]
pub struct WheelParts<T> {
    /// Tyre and rim turn about y.
    pub tyre: T,
    /// And the brake disc.
    pub rim: T,
    /// It steers and leans with the wheel, and doesn't turn.
    pub caliper: T,
}

/// What the table says of the triangles of one finish.
struct Piece {
    finish: Finish,
    /// Of the paint.
    zone: Option<usize>,
    vertices: u32,
    indices: u32,
}

/// Reads a whole file. The error is a sentence for the log that says what is wrong with it.
pub fn read_model(bytes: &[u8]) -> Result<Model, String> {
    if bytes.len() > MOST_BYTES {
        return Err(format!("the model has {} bytes, and at most {MOST_BYTES} are allowed", bytes.len()));
    }
    let mut reader = Reader::new(bytes);
    let from = &mut reader;
    let Some(version) = from.read_header(MAGIC) else {
        return Err(String::from("the file isn't a car's model"));
    };
    if version != VERSION {
        return Err(format!("the model has format {version}, and this game reads format {VERSION}"));
    }
    let (vertices, indices) = (count(from)?, count(from)?);
    if vertices > MOST_VERTICES || indices > MOST_INDICES {
        return Err(format!(
            "the model has {vertices} vertices and {indices} indices, and at most {MOST_VERTICES} and {MOST_INDICES} are allowed"
        ));
    }
    let places = read_places(from)?;
    let table = read_table(from, vertices, indices)?;

    let expected = vertices as u64 * VERTEX_BYTES + indices as u64 * INDEX_BYTES;
    let left = from.remaining() as u64;
    if left < expected {
        return Err(format!("the model is cut off: {} bytes are missing", expected - left));
    }
    if left > expected {
        return Err(format!("the model has {} bytes too many", left - expected));
    }

    let mut shapes: Vec<Shape> = PARTS.iter().map(|_| empty()).collect();
    let mut paint = Paint { zones: std::array::from_fn(|_| empty()), driver: empty() };
    // The indices come after all vertices. So for each piece this remembers where its vertices went.
    let mut firsts = Vec::new();
    for ((pieces, name), shape) in table.iter().zip(PARTS).zip(shapes.iter_mut()) {
        for piece in pieces {
            let shape = paint.shape_of(piece, name).unwrap_or(&mut *shape);
            firsts.push(shape.vertices.len() as u32);
            read_vertices(from, piece, name, shape)?;
        }
    }
    let mut firsts = firsts.into_iter();
    for ((pieces, name), shape) in table.iter().zip(PARTS).zip(shapes.iter_mut()) {
        for (piece, first) in pieces.iter().zip(&mut firsts) {
            let shape = paint.shape_of(piece, name).unwrap_or(&mut *shape);
            read_indices(from, piece, name, first, shape)?;
        }
    }
    if reader.finish().is_none() {
        return Err(String::from("the model has bytes left over"));
    }
    for (shape, name) in shapes.iter().zip(PARTS) {
        if shape.indices.is_empty() {
            return Err(format!("`{name}` is nothing but paint"));
        }
    }
    if let Some(zone) = paint.zones.iter().position(|shape| shape.indices.is_empty()) {
        return Err(format!("the paint has nothing in zone {zone}"));
    }

    let mut shapes = shapes.into_iter();
    let mut next = || shapes.next().ok_or_else(|| String::from("the model lacks a part"));
    let parts = Parts {
        body: next()?,
        cabin: next()?,
        driver: next()?,
        glass: next()?,
        brake_lamps: next()?,
        steering_wheel: next()?,
        front: WheelParts { tyre: next()?, rim: next()?, caliper: next()? },
        rear: WheelParts { tyre: next()?, rim: next()?, caliper: next()? },
    };
    Ok(Model { places, parts, paint })
}

/// The same shape for the car's other side: left and right change places, and it still winds counterclockwise.
pub fn mirrored(shape: &Shape) -> Shape {
    let mut vertices = shape.vertices.clone();
    for vertex in vertices.iter_mut() {
        let ([x, y, z], normal) = (vertex.position, vertex.normal());
        *vertex = vertex.facing(vec3(normal.x, -normal.y, normal.z));
        vertex.position = [x, -y, z];
    }
    let mut indices = Vec::with_capacity(shape.indices.len());
    for triangle in shape.indices.chunks_exact(3) {
        if let [a, b, c] = triangle {
            indices.extend_from_slice(&[*a, *c, *b]);
        }
    }
    Shape { vertices, indices }
}

impl Paint {
    /// Where a piece belongs, unless it isn't paint.
    fn shape_of(&mut self, piece: &Piece, part: &str) -> Option<&mut Shape> {
        let zone = piece.zone?;
        if part == "driver" { Some(&mut self.driver) } else { self.zones.get_mut(zone) }
    }
}

fn empty() -> Shape {
    Shape { vertices: Vec::new(), indices: Vec::new() }
}

/// The game's material for a number in the file. `MATERIALS` in `convert.py` is the same list.
fn material(number: u8) -> Option<Material> {
    match number {
        0 => Some(Material::Plain),
        1 => Some(Material::Glow),
        2 => Some(Material::Paint),
        3 => Some(Material::Plastic),
        4 => Some(Material::Rubber),
        5 => Some(Material::Metal),
        6 => Some(Material::Glass),
        7 => Some(Material::Steel),
        8.. if number < 8 + ZONES as u8 => Some(Material::Paint),
        // On the dials.
        16 => Some(Material::Lantern),
        _ => None,
    }
}

fn cut_off() -> String {
    String::from("the model is cut off")
}

fn byte(from: &mut Reader) -> Result<u8, String> {
    from.read_u8().ok_or_else(cut_off)
}

fn count(from: &mut Reader) -> Result<u32, String> {
    from.read_u32().ok_or_else(cut_off)
}

/// `what` says for the log where the number is.
fn number(from: &mut Reader, what: &str) -> Result<f64, String> {
    let value = from.read_f32().ok_or_else(cut_off)? as f64;
    // This way round, it is false for what isn't a number too.
    if value.abs() <= MOST { Ok(value) } else { Err(format!("{what} has the number {value}")) }
}

fn place(from: &mut Reader, what: &str) -> Result<Vec3, String> {
    Ok(vec3(number(from, what)?, number(from, what)?, number(from, what)?))
}

fn direction(from: &mut Reader, what: &str) -> Result<Vec3, String> {
    let value = place(from, what)?;
    let length = value.length();
    if (length - 1.0).abs() <= 0.001 { Ok(value) } else { Err(format!("{what} has a direction of length {length}")) }
}

fn read_wheel(from: &mut Reader, what: &str) -> Result<Wheel, String> {
    let wheel = Wheel { centre: place(from, what)?, radius: number(from, what)?, width: number(from, what)? };
    if wheel.radius <= 0.0 || wheel.width <= 0.0 {
        return Err(format!("{what} has no size"));
    }
    Ok(wheel)
}

fn read_places(from: &mut Reader) -> Result<Places, String> {
    Ok(Places {
        front: read_wheel(from, "the front wheel")?,
        rear: read_wheel(from, "the rear wheel")?,
        eye: place(from, "the driver's eye")?,
        bonnet_camera: place(from, "the bonnet camera")?,
        steering_wheel: place(from, "the steering wheel")?,
        steering_axis: direction(from, "the steering axis")?,
        display: read_display(from)?,
    })
}

fn read_display(from: &mut Reader) -> Result<Option<Display>, String> {
    const NAME: &str = "the display";
    match byte(from)? {
        0 => return Ok(None),
        1 => {}
        found => return Err(format!("{NAME} is there {found} times")),
    }
    let display = Display {
        middle: place(from, NAME)?,
        right: direction(from, NAME)?,
        up: direction(from, NAME)?,
        half: [number(from, NAME)?, number(from, NAME)?],
    };
    if display.right.dot(display.up).abs() > 0.001 {
        return Err(format!("{NAME} has no right angles"));
    }
    if display.half.iter().any(|half| *half <= 0.0) {
        return Err(format!("{NAME} has no size"));
    }
    Ok(Some(display))
}

/// The pieces of each part. Together they have to have as many vertices and indices as the file says at its start.
fn read_table(from: &mut Reader, vertices: u32, indices: u32) -> Result<Vec<Vec<Piece>>, String> {
    let (mut all_vertices, mut all_indices) = (0, 0);
    let mut table = Vec::new();
    for (expected, name) in PARTS.iter().enumerate() {
        let found = byte(from)? as usize;
        if found >= PARTS.len() {
            return Err(format!("the model has an unknown part {found}"));
        }
        // They are in order, so the next one is either the right one, an earlier one or a later one.
        if found < expected {
            return Err(format!("the model has part {found} twice, or in the wrong order"));
        }
        if found > expected {
            return Err(format!("the model lacks its part `{name}`"));
        }
        let mut pieces = Vec::new();
        for _ in 0..byte(from)? {
            let piece = read_piece(from, name)?;
            all_vertices += piece.vertices as u64;
            all_indices += piece.indices as u64;
            pieces.push(piece);
        }
        if pieces.is_empty() {
            return Err(format!("`{name}` is empty"));
        }
        table.push(pieces);
    }
    if all_vertices != vertices as u64 || all_indices != indices as u64 {
        return Err(String::from("the parts have more or fewer vertices or indices than the model"));
    }
    Ok(table)
}

fn read_piece(from: &mut Reader, name: &str) -> Result<Piece, String> {
    let found = byte(from)?;
    let Some(material) = material(found) else {
        return Err(format!("`{name}` has an unknown material {found}"));
    };
    let colour = [number(from, name)?, number(from, name)?, number(from, name)?];
    if colour.iter().any(|part| *part < 0.0) {
        return Err(format!("`{name}` has a colour below 0"));
    }
    let (vertices, indices) = (count(from)?, count(from)?);
    if indices == 0 || indices % 3 != 0 {
        return Err(format!("`{name}` has {indices} indices, which make no triangles"));
    }
    let zone = found.checked_sub(8).map(|zone| zone as usize).filter(|zone| *zone < ZONES);
    if let Some(zone) = zone {
        if !matches!((name, zone), ("body" | "cabin", _) | ("driver", 0)) {
            return Err(format!("`{name}` has paint of zone {zone}"));
        }
        if colour != [1.0; 3] {
            return Err(format!("`{name}` has paint of zone {zone} that isn't white"));
        }
    }
    Ok(Piece { finish: Finish::new(material, colour), zone, vertices, indices })
}

fn read_vertices(from: &mut Reader, piece: &Piece, name: &str, shape: &mut Shape) -> Result<(), String> {
    shape.vertices.reserve(piece.vertices as usize);
    for _ in 0..piece.vertices {
        let position = place(from, name)?;
        let normal = direction(from, name)?;
        let sky = byte(from)? as f64 / 255.0;
        shape.vertices.push(piece.finish.seeing(sky).vertex(position, normal));
    }
    Ok(())
}

/// `first` is where the piece's vertices start in the shape.
fn read_indices(from: &mut Reader, piece: &Piece, name: &str, first: u32, shape: &mut Shape) -> Result<(), String> {
    shape.indices.reserve(piece.indices as usize);
    for _ in 0..piece.indices {
        let index = count(from)?;
        // So a triangle also has just one material.
        if index >= piece.vertices {
            return Err(format!("`{name}` has the index {index} among {} vertices", piece.vertices));
        }
        shape.indices.push(first + index);
    }
    Ok(())
}
