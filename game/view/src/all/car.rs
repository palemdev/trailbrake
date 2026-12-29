//! What the picture shows of a car: its parts, how each of them moves, and how it is drawn.

use math::{clamp, vec3, Quat, Vec3, FORWARD, UP};
use tb_types::{CarInfo, Draw, Finish, Material, Mesh, Shape, Snapshot, Vertex};

use super::tread::with_tread;
use super::place::{self, Place};
use super::dash::Display;
use super::pose::Pose;
use super::screens::NOWHERE;
use super::{body, cabin, coupe, wheel};

/// How far the steering wheel turns for each radian of the front wheels, and at most in rad.
const STEERING_RATIO: f64 = 12.0;
const MOST_STEERING: f64 = 7.0;
/// Below this, a foot only rests on the pedal.
const BRAKING: f64 = 0.02;

/// How many zones the paint of a car's model has.
pub const ZONES: usize = 8;
/// The colour of each zone in linear light: the rest, the stripes, the middle between them, a low band, nose, tail, a slanted
/// band before the rear wheel, and the roof. Whatever has only one colour, such as the driver's clothes, has the first.
pub type Livery = [[f32; 3]; ZONES];

const STRIPES: usize = 1;
const DARK: [f32; 3] = [0.016, 0.016, 0.018];

/// One colour with dark stripes.
pub fn plain(colour: [f32; 3]) -> Livery {
    let mut livery = [colour; ZONES];
    livery[STRIPES] = DARK;
    livery
}

/// The player's.
pub fn usual() -> Livery {
    plain(body::livery())
}

/// What a shape is of a car. The axes are the car's: x forward, y left, z up. The origin is the body's centre of mass
/// unless something else is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// With all that is fixed to it.
    Body,
    /// The paint of this zone, on the body and in the cabin. The shape is white. A car that is made up has only the first.
    Livery(u8),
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
    /// Of the red light on a wet road. `CarShapes::new` finds it.
    pub rain_light: Vec3,
    /// The x of the windscreen's foot. `CarShapes::new` finds it too.
    pub windscreen: f64,
    /// It reaches so far above the driver's eyes that they look through it, and so it has a wiper.
    pub has_wiper: bool,
    /// Not every car has one.
    pub display: Option<Display>,
}

/// A car as shapes to upload, or as the meshes that became of them.
#[derive(Clone, Debug)]
pub struct CarShapes<T> {
    /// More than one may be of the same part.
    pub pieces: Vec<(Part, T)>,
    pub places: Places,
}

impl CarShapes<Shape> {
    /// Finds the place of the light at the back by the shapes.
    pub fn new(pieces: Vec<(Part, Shape)>, places: Places) -> CarShapes<Shape> {
        let lamps = pieces.iter().find(|(part, _)| *part == Part::Lamps { are_lit: true });
        let body = pieces.iter().filter(|(part, _)| matches!(part, Part::Body | Part::Livery(_))).map(|(_, shape)| shape);
        let rain_light = lamps.map_or(places.rain_light, |(_, lamps)| super::rain::place_of_lamp(lamps, body));
        let glass = || pieces.iter().filter(|(part, _)| *part == Part::Glass).flat_map(|(_, shape)| &shape.vertices);
        // Headlamps are behind glass too, but not in the middle.
        let middle = glass().filter(|vertex| vertex.position[1].abs() < 0.3);
        let windscreen = middle.map(|vertex| vertex.position[0] as f64).fold(f64::MIN, f64::max);
        let windscreen = if windscreen == f64::MIN { 0.0 } else { windscreen };
        let has_wiper = glass().any(|vertex| vertex.position[2] as f64 > places.eye.z + 0.1);
        CarShapes { pieces, places: Places { rain_light, windscreen, has_wiper, ..places } }
    }
}

/// Takes the paint of this colour out of the body and the driver, in white, so that each car can have its own.
fn split(shapes: CarShapes<Shape>, livery: [f32; 3]) -> CarShapes<Shape> {
    let mut pieces = Vec::with_capacity(shapes.pieces.len() + 2);
    let mut body = Shape { vertices: Vec::new(), indices: Vec::new() };
    let mut driver = body.clone();
    for (part, shape) in shapes.pieces {
        let painted = match part {
            Part::Body => &mut body,
            Part::Driver => &mut driver,
            _ => {
                pieces.push((part, shape));
                continue;
            }
        };
        pieces.push((part, without(shape, livery, painted)));
    }
    for (part, shape) in [(Part::Livery(0), body), (Part::DriverLivery, driver)] {
        if !shape.indices.is_empty() {
            pieces.push((part, shape));
        }
    }
    CarShapes { pieces, places: shapes.places }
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
    // Made around the middle between the axles, and then moved to where the centre of mass is.
    let ahead = coupe::ahead(car);
    let mut around = car.clone();
    around.front.position -= ahead;
    around.rear.position -= ahead;
    let car = &around;
    let from_ground = |place: Vec3| place + vec3(ahead, 0.0, -car.mass_height);
    let mut shapes = CarShapes {
        pieces: vec![
            (Part::Body, body::shape(car)),
            (Part::Wheels(FRONT), with_tread(wheel::shape(&car.front), car, &car.front)),
            (Part::Wheels(REAR), with_tread(wheel::shape(&car.rear), car, &car.rear)),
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
            steering_wheel: cabin::wheel_place(car) + vec3(ahead, 0.0, 0.0),
            steering_axis: cabin::wheel_lean().rotate(FORWARD),
            rain_light: math::ZERO,
            windscreen: 0.0,
            has_wiper: false,
            display: None,
        },
    };
    for (part, shape) in &mut shapes.pieces {
        // The others are around a centre of their own.
        if matches!(part, Part::Body | Part::Driver | Part::Lamps { .. } | Part::Glass) {
            for vertex in &mut shape.vertices {
                vertex.position[0] += ahead as f32;
            }
        }
    }
    let CarShapes { pieces, places } = split(shapes, body::livery());
    CarShapes::new(pieces, places)
}

/// The same lamps while they shine.
pub fn lit(lamps: &Shape) -> Shape {
    const GLOW: Finish = Finish::new(Material::Glow, [1.0, 0.030, 0.018]);
    let wide = |[x, y, z]: [f32; 3]| vec3(x as f64, y as f64, z as f64);
    let lit = |vertex: &Vertex| Vertex { packed_normal: vertex.packed_normal, ..GLOW.vertex(wide(vertex.position), UP) };
    let vertices = lamps.vertices.iter().map(lit).collect();
    Shape { vertices, indices: lamps.indices.clone() }
}

/// How the parts of a car are drawn: its body with these flags, and others for the rest and for the driver. They may have the
/// marks of `Views::hidden`.
pub(super) struct Look {
    pub flags: u32,
    /// Of what isn't its body.
    pub small: u32,
    pub driver: u32,
    pub tint: [f32; 4],
    pub livery: Livery,
    /// So far away that nobody misses the small parts.
    pub is_far: bool,
    /// How far its steering wheel is turned in rad, if somebody knows. It goes by the front wheels otherwise.
    pub rim: Option<f64>,
    /// They glow while it is dark, and far less than the brake lamps, which are the same ones.
    pub has_tail_lamps: bool,
}

/// How much of the brake lamps' light tail lamps have.
const TAIL: f32 = 0.16;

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
        // Neither seen nor in a shadow map.
        if flags == NOWHERE {
            return;
        }
        draws.push(Draw { flags, ..Draw::new(mesh, place::matrix(place), tint) });
    };
    let [red, green, blue, solid] = look.tint;
    let paint = |zone: u8| {
        let [r, g, b] = look.livery.get(zone as usize).copied().unwrap_or(look.livery[0]);
        [red * r, green * g, blue * b, solid]
    };
    match part {
        Part::Body => add(&body, look.flags, look.tint),
        Part::Livery(zone) => add(&body, look.flags, paint(zone)),
        Part::Driver => add(&body, look.driver, look.tint),
        Part::DriverLivery => add(&body, look.driver, paint(0)),
        Part::Cabin | Part::SteeringWheel | Part::Calipers(_) if look.is_far => {}
        Part::Cabin => add(&body, look.small, look.tint),
        Part::SteeringWheel => {
            let Places { steering_wheel, steering_axis, .. } = *places;
            // To the left, which is against the clock for the driver.
            let turned = look.rim.unwrap_or(clamp(pose.steer * STEERING_RATIO, -MOST_STEERING, MOST_STEERING));
            let orientation = body.orientation.times(Quat::about(steering_axis, -turned));
            add(&whole(body.position + body.orientation.rotate(steering_wheel), orientation), look.small, look.tint);
        }
        // On the skin, whose shadow is enough.
        Part::Lamps { are_lit } if are_lit == (brakes || look.has_tail_lamps) && look.flags & NOWHERE != NOWHERE => {
            let share = if are_lit && !brakes { TAIL } else { 1.0 };
            add(&body, look.flags & (Draw::GHOST | NOWHERE), [share * red, share * green, share * blue, solid])
        }
        Part::Lamps { .. } | Part::Glass => {}
        Part::Wheels(which) => {
            for (wheel, is_one) in pose.wheels.iter().zip(which) {
                if is_one {
                    add(&whole(wheel.position - eye, wheel.orientation), look.small, look.tint);
                }
            }
        }
        Part::Calipers(which) => {
            for (wheel, is_one) in pose.wheels.iter().zip(which) {
                if is_one {
                    add(&whole(wheel.position - eye, wheel.hub), look.small, look.tint);
                }
            }
        }
    }
}

/// `hidden` is from `Views::hidden`.
pub(super) fn glass(draws: &mut Vec<Draw>, shapes: &CarShapes<Mesh>, pose: &Pose, hidden: u32, eye: Vec3) {
    let body = Place { position: pose.body.position - eye, orientation: pose.body.orientation, scale: vec3(1.0, 1.0, 1.0) };
    for (part, mesh) in &shapes.pieces {
        if let Part::Glass = part {
            draws.push(Draw { flags: Draw::GLASS | hidden, ..Draw::new(*mesh, place::matrix(&body), super::WHITE) });
        }
    }
}
