//! The world as seen by a camera that follows the car: meshes, transforms and lines. It is data for the backend, and
//! this crate never calls the backend.
//!
//! The ground is taken to be the plane z = 0, as on M1a's flat plane. Positions are `f64` until they are relative to
//! the camera, so a picture is as steady far from the origin as near it.

mod body;
mod camera;
mod follow;
mod ground;
mod landmarks;
mod mesh;
mod place;
mod pose;
#[cfg(test)]
mod tests;
mod wheel;

use follow::Follow;
use landmarks::Landmark;
use play::Snapshot;
use pose::Pose;
use s2_chassis::ChassisParams;
use s2_math::{clamp, divide_or, vec3, Vec3, IDENTITY};
use s2_sim::Car;
use tb_backend::{Camera, Draw, LineVertex, Mesh, Vertex};

/// Towards the sun: (-4, 8, 19) / 21, whose length is 1. It stands high, so that shadows stay small.
const SUN: Vec3 = Vec3 { x: -0.19047619047619047, y: 0.38095238095238093, z: 0.9047619047619048 };
/// How bright a surface is that the sun doesn't reach, against 1 for one that faces the sun.
const AMBIENT: f64 = 0.42;
/// Linear, as all colours here.
const SKY: [f64; 3] = [0.36, 0.56, 0.80];

const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// Vertices and triangles, before they are a `Mesh`.
#[derive(Clone, Debug)]
pub struct Shape {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// The shapes that the caller has to upload, in this order.
pub fn shapes(car: &Car) -> Shapes<Shape> {
    Shapes {
        body: body::shape(&car.chassis),
        wheel: wheel::shape(car.chassis.front.tyre_radius),
        ground: ground::shape(),
        cone: landmarks::shape(),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Shapes<T> {
    /// Its origin is the body's centre of mass.
    pub body: T,
    /// Its axle is y, and it rolls along x.
    pub wheel: T,
    pub ground: T,
    /// A traffic cone that stands on its origin. Its colour is the tint's.
    pub cone: T,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Angle {
    Chase,
    /// From where the driver's head is.
    Cockpit,
    /// From high above.
    Top,
}

/// What one frame shows apart from the HUD.
pub struct Picture {
    pub camera: Camera,
    pub draws: Vec<Draw>,
    pub lines: Vec<LineVertex>,
}

/// One of the shapes in the world. A `Mesh` comes only from the backend, so this is what the tests look at.
struct Item {
    kind: Kind,
    transform: [f32; 16],
    tint: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Body,
    Wheel,
    Ground,
    Cone,
}

/// A picture without the backend's handles.
struct View {
    camera: Camera,
    items: Vec<Item>,
    lines: Vec<LineVertex>,
}

/// The camera, which swings after the car.
pub struct Viewer {
    angle: Angle,
    chassis: ChassisParams,
    landmarks: Vec<Landmark>,
    /// `None` until the first call of `look`.
    follow: Option<Follow>,
}

impl Viewer {
    pub fn new(car: &Car) -> Viewer {
        Viewer { angle: Angle::Chase, chassis: car.chassis.clone(), landmarks: landmarks::all(), follow: None }
    }

    pub fn next_angle(&mut self) {
        self.angle = match self.angle {
            Angle::Chase => Angle::Cockpit,
            Angle::Cockpit => Angle::Top,
            Angle::Top => Angle::Chase,
        };
    }

    pub fn angle(&self) -> Angle {
        self.angle
    }

    /// The car is `share` of the way from `previous` to `latest`, or at `latest` if their epochs differ.
    /// `frame_time` is the seconds since the last call.
    pub fn look(
        &mut self,
        previous: &Snapshot,
        latest: &Snapshot,
        share: f64,
        frame_time: f64,
        size: (u32, u32),
        meshes: &Shapes<Mesh>,
    ) -> Picture {
        let view = self.view(previous, latest, share, frame_time, size);
        let mut draws = Vec::new();
        for item in &view.items {
            let mesh = match item.kind {
                Kind::Body => meshes.body,
                Kind::Wheel => meshes.wheel,
                Kind::Ground => meshes.ground,
                Kind::Cone => meshes.cone,
            };
            draws.push(Draw::new(mesh, item.transform, item.tint));
        }
        Picture { camera: view.camera, draws, lines: view.lines }
    }

    fn view(&mut self, previous: &Snapshot, latest: &Snapshot, share: f64, frame_time: f64, size: (u32, u32)) -> View {
        let start = if previous.epoch == latest.epoch { previous } else { latest };
        let pose = pose::blend(&self.chassis, start, latest, clamp(share, 0.0, 1.0));
        let follow = follow::advance(&self.follow, latest.epoch, &pose.chassis, clamp(frame_time, 0.0, 1.0));
        self.follow = Some(follow);

        let eye = match self.angle {
            Angle::Chase => camera::chase(&pose.chassis, &follow),
            Angle::Cockpit => camera::cockpit(&self.chassis, &pose.chassis),
            Angle::Top => camera::top(&pose.chassis, &follow),
        };
        let lens = camera::lens(eye.field, size);
        View {
            camera: camera::camera(&eye, &lens),
            items: self.items(&pose, eye.position),
            lines: ground::grid(&eye, lens.pixels, pose.chassis.velocity),
        }
    }

    fn items(&self, pose: &Pose, eye: Vec3) -> Vec<Item> {
        let mut items = Vec::new();
        // It goes with the camera. Only the lines and landmarks on it stand still.
        let below = place::Place { position: vec3(0.0, 0.0, -eye.z), orientation: IDENTITY, scale: vec3(1.0, 1.0, 1.0) };
        items.push(Item { kind: Kind::Ground, transform: place::matrix(&below), tint: WHITE });

        let body = place::Place {
            position: pose.chassis.position - eye,
            orientation: pose.chassis.orientation,
            scale: vec3(1.0, 1.0, 1.0),
        };
        with_shadow(&mut items, Kind::Body, &body, eye.z, WHITE);
        // One mesh serves both axles.
        let rear = divide_or(self.chassis.rear.tyre_radius, self.chassis.front.tyre_radius, 1.0);
        for i in 0..4 {
            let size = if i < 2 { 1.0 } else { rear };
            let wheel = place::Place {
                position: pose.wheels[i].position - eye,
                orientation: pose.wheels[i].orientation,
                scale: vec3(size, 1.0, size),
            };
            with_shadow(&mut items, Kind::Wheel, &wheel, eye.z, WHITE);
        }
        for landmark in &self.landmarks {
            let cone = place::Place {
                position: vec3(landmark.x, landmark.y, 0.0) - eye,
                orientation: IDENTITY,
                scale: vec3(landmark.width, landmark.width, landmark.height),
            };
            with_shadow(&mut items, Kind::Cone, &cone, eye.z, landmark.tint);
        }
        items
    }
}

/// The shadow is the mesh itself, pressed flat onto the ground along the sun's rays.
fn with_shadow(items: &mut Vec<Item>, kind: Kind, place: &place::Place, eye_height: f64, tint: [f32; 4]) {
    items.push(Item { kind, transform: place::matrix(place), tint });
    items.push(Item { kind, transform: place::shadow(place, eye_height), tint: BLACK });
}
