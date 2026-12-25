//! What the picture shows of a car: its parts, how each of them moves, and how it is drawn.

use math::{clamp, vec3, Quat, Vec3, FORWARD};
use tb_types::{CarInfo, Draw, Finish, Material, Mesh, Shape, Snapshot, Vertex};

use super::place::{self, Place};
use super::pose::Pose;
use super::{body, cabin, wheel};

/// How far the steering wheel turns for each radian of the front wheels, and at most in rad.
const STEERING_RATIO: f64 = 12.0;
const MOST_STEERING: f64 = 7.0;
/// Below this, a foot only rests on the pedal.
const BRAKING: f64 = 0.02;
/// The player's car is in the smallest shadow map, which goes with it.
pub(super) const CASTS: u32 = Draw::MAPS[0];

/// What a shape is of a car. The axes are the car's: x forward, y left, z up. The origin is the body's centre of mass
/// unless something else is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// With all that is fixed to it.
    Body,
    /// The paint on the body that has the car's own colour. The shape is white.
    Livery,
    /// What is inside, which nobody misses from far away.
    Cabin,
    /// Hidden from the cockpit camera.
    Driver,
    /// On the driver's clothes, as `Livery`.
    DriverLivery,
    /// Around its own centre, turned as it is in the car when it steers straight ahead.
    SteeringWheel,
    /// The brake lamps as they are while the car brakes, or while it doesn't.
    Lamps { are_lit: bool },
    /// See-through.
    Glass,
    /// Around the centre of a wheel, and turns with it. These wheels have one, in the order of `Snapshot::wheels`.
    Wheels([bool; 4]),
    /// The same for what steers and leans with the wheel but doesn't turn.
    Calipers([bool; 4]),
}

pub const FRONT: [bool; 4] = [true, true, false, false];
pub const REAR: [bool; 4] = [false, false, true, true];

/// In m from the body's centre of mass.
#[derive(Clone, Copy, Debug)]
pub struct Places {
    /// Between the driver's eyes.
    pub eye: Vec3,
    pub bonnet_camera: Vec3,
    pub steering_wheel: Vec3,
    /// The steering wheel turns about this. It has length 1 and points away from the driver.
    pub steering_axis: Vec3,
}

/// A car as shapes to upload, or as the meshes that became of them.
#[derive(Clone, Debug)]
pub struct CarShapes<T> {
    /// More than one may be of the same part.
    pub pieces: Vec<(Part, T)>,
    pub places: Places,
    /// The player's, in linear light.
    pub livery: [f32; 3],
}

/// Takes the paint of this colour out of the body, the cabin and the driver, in white, so that each car can have its own.
pub fn split(shapes: CarShapes<Shape>, livery: [f32; 3]) -> CarShapes<Shape> {
    let mut pieces = Vec::with_capacity(shapes.pieces.len() + 2);
    let mut body = Shape { vertices: Vec::new(), indices: Vec::new() };
    let mut driver = body.clone();
    for (part, shape) in shapes.pieces {
        let painted = match part {
            Part::Body | Part::Cabin => &mut body,
            Part::Driver => &mut driver,
            _ => {
                pieces.push((part, shape));
                continue;
            }
        };
        pieces.push((part, without(shape, livery, painted)));
    }
    for (part, shape) in [(Part::Livery, body), (Part::DriverLivery, driver)] {
        if !shape.indices.is_empty() {
            pieces.push((part, shape));
        }
    }
    CarShapes { pieces, places: shapes.places, livery }
}

/// Moves what has this paint to the end of `painted`, and gives the rest.
fn without(shape: Shape, livery: [f32; 3], painted: &mut Shape) -> Shape {
    let mut rest = Shape { vertices: Vec::new(), indices: Vec::new() };
    let mut places = Vec::with_capacity(shape.vertices.len());
    let is_livery =
        |vertex: &Vertex| vertex.colour == livery && vertex.surface & 255 == Material::Paint as u32;
    for vertex in &shape.vertices {
        let to = if is_livery(vertex) { &mut *painted } else { &mut rest };
        places.push(to.vertices.len() as u32);
        to.vertices.push(if is_livery(vertex) { Vertex { colour: [1.0; 3], ..*vertex } } else { *vertex });
    }
    // All corners of a triangle have the same finish.
    for triangle in shape.indices.chunks_exact(3) {
        let is_painted = is_livery(&shape.vertices[triangle[0] as usize]);
        let to = if is_painted { &mut *painted } else { &mut rest };
        to.indices.extend(triangle.iter().map(|index| places[*index as usize]));
    }
    rest
}

/// A car that is made up from what the simulation knows of it, for when there is no model.
pub fn generated(car: &CarInfo) -> CarShapes<Shape> {
    let from_ground = |place: Vec3| place - vec3(0.0, 0.0, car.mass_height);
    let livery = body::livery();
    let shapes = CarShapes {
        pieces: vec![
            (Part::Body, body::shape(car)),
            (Part::Wheels(FRONT), wheel::shape(&car.front)),
            (Part::Wheels(REAR), wheel::shape(&car.rear)),
            (Part::Calipers(FRONT), wheel::caliper(&car.front)),
            (Part::Calipers(REAR), wheel::caliper(&car.rear)),
            (Part::Driver, cabin::driver(car)),
            (Part::SteeringWheel, cabin::steering_wheel()),
            // The body has the dark ones, and these are over them.
            (Part::Lamps { are_lit: true }, body::brake_lights(car)),
            (Part::Glass, body::windscreen(car)),
        ],
        places: Places {
            eye: from_ground(cabin::EYES),
            bonnet_camera: from_ground(vec3(car.front.position - 0.42, 0.0, 1.0)),
            steering_wheel: cabin::wheel_place(car),
            steering_axis: cabin::wheel_lean().rotate(FORWARD),
        },
        livery,
    };
    split(shapes, livery)
}

/// The same lamps while they shine.
pub fn lit(lamps: &Shape) -> Shape {
    const GLOW: Finish = Finish::new(Material::Glow, [1.0, 0.030, 0.018]);
    let wide = |[x, y, z]: [f32; 3]| vec3(x as f64, y as f64, z as f64);
    let vertices = lamps.vertices.iter().map(|vertex| GLOW.vertex(wide(vertex.position), wide(vertex.normal))).collect();
    Shape { vertices, indices: lamps.indices.clone() }
}

/// How the parts of a car are drawn: with these flags, and others for the driver.
pub(super) struct Look {
    pub flags: u32,
    pub driver: u32,
    pub tint: [f32; 4],
    pub livery: [f32; 3],
    /// So far away that nobody misses the small parts.
    pub is_far: bool,
    /// How far its steering wheel is turned in rad, if somebody knows. It goes by the front wheels otherwise.
    pub rim: Option<f64>,
}

/// A car to draw.
pub(super) struct Drawn<'a> {
    pub pose: &'a Pose,
    pub latest: &'a Snapshot,
    pub look: Look,
}

/// All but the glass. The same parts of all cars come in a row, which the graphics card draws at once.
pub(super) fn draws(draws: &mut Vec<Draw>, shapes: &CarShapes<Mesh>, cars: &[Drawn], eye: Vec3) {
    for (part, mesh) in &shapes.pieces {
        for car in cars {
            piece(draws, &shapes.places, *part, *mesh, car, eye);
        }
    }
}

fn piece(draws: &mut Vec<Draw>, places: &Places, part: Part, mesh: Mesh, car: &Drawn, eye: Vec3) {
    let Drawn { pose, latest, look } = car;
    let whole = |position: Vec3, orientation: Quat| Place { position, orientation, scale: vec3(1.0, 1.0, 1.0) };
    let body = whole(pose.body.position - eye, pose.body.orientation);
    let brakes = latest.control.brake > BRAKING;
    let mut add = |place: &Place, flags: u32, tint: [f32; 4]| {
        draws.push(Draw { flags, ..Draw::new(mesh, place::matrix(place), tint) });
    };
    let [red, green, blue, solid] = look.tint;
    let livery = [red * look.livery[0], green * look.livery[1], blue * look.livery[2], solid];
    match part {
        Part::Body => add(&body, look.flags, look.tint),
        Part::Livery => add(&body, look.flags, livery),
        Part::Driver => add(&body, look.driver, look.tint),
        Part::DriverLivery => add(&body, look.driver, livery),
        Part::Cabin | Part::SteeringWheel | Part::Calipers(_) if look.is_far => {}
        Part::Cabin => add(&body, look.flags, look.tint),
        Part::SteeringWheel => {
            let Places { steering_wheel, steering_axis, .. } = *places;
            // To the left, which is against the clock for the driver.
            let turned = look.rim.unwrap_or(clamp(pose.steer * STEERING_RATIO, -MOST_STEERING, MOST_STEERING));
            let orientation = body.orientation.times(Quat::about(steering_axis, -turned));
            add(&whole(body.position + body.orientation.rotate(steering_wheel), orientation), look.flags, look.tint);
        }
        // On the skin, whose shadow is enough.
        Part::Lamps { are_lit } if are_lit == brakes && look.flags & Draw::UNSEEN == 0 => {
            add(&body, look.flags & Draw::GHOST, look.tint)
        }
        Part::Lamps { .. } | Part::Glass => {}
        Part::Wheels(which) => {
            for (wheel, is_one) in pose.wheels.iter().zip(which) {
                if is_one {
                    add(&whole(wheel.position - eye, wheel.orientation), look.flags, look.tint);
                }
            }
        }
        Part::Calipers(which) => {
            for (wheel, is_one) in pose.wheels.iter().zip(which) {
                if is_one {
                    add(&whole(wheel.position - eye, wheel.hub), look.flags, look.tint);
                }
            }
        }
    }
}

pub(super) fn glass(draws: &mut Vec<Draw>, shapes: &CarShapes<Mesh>, pose: &Pose, eye: Vec3) {
    let body = Place { position: pose.body.position - eye, orientation: pose.body.orientation, scale: vec3(1.0, 1.0, 1.0) };
    for (part, mesh) in &shapes.pieces {
        if let Part::Glass = part {
            draws.push(Draw { flags: Draw::GLASS, ..Draw::new(*mesh, place::matrix(&body), super::WHITE) });
        }
    }
}
