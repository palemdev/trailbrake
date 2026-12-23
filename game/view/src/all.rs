//! The world as seen by a camera that follows the car: meshes, transforms and lines, as plain data.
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
use math::{clamp, divide_or, vec3, Vec3, IDENTITY};
use pose::Pose;
use tb_types::{Camera, CarInfo, Draw, LineVertex, Mesh, Shape, Snapshot};

/// Towards the sun: (-4, 8, 19) / 21, whose length is 1. It stands high, so that shadows stay small.
const SUN: Vec3 = Vec3 { x: -0.19047619047619047, y: 0.38095238095238093, z: 0.9047619047619048 };
/// How bright a surface is that the sun doesn't reach, against 1 for one that faces the sun.
const AMBIENT: f64 = 0.42;
/// Linear, as all colours here.
const SKY: [f64; 3] = [0.36, 0.56, 0.80];

const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// The shapes that the caller has to upload, in this order.
pub fn shapes(car: &CarInfo) -> Shapes<Shape> {
    Shapes {
        body: body::shape(car),
        wheel: wheel::shape(&car.front),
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

/// A part of the world that stands still, such as a piece of a track.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub mesh: Mesh,
    /// Of the mesh, in the world.
    pub origin: Vec3,
    /// No point of the mesh is further from the origin than this, in m.
    pub radius: f64,
}

/// What one frame shows apart from the HUD.
pub struct Picture {
    pub camera: Camera,
    pub draws: Vec<Draw>,
    pub lines: Vec<LineVertex>,
}

/// The camera, which swings after the car.
pub struct Viewer {
    angle: Angle,
    car: CarInfo,
    landmarks: Vec<Landmark>,
    scenery: Vec<Placed>,
    /// `None` until the first call of `look`.
    follow: Option<Follow>,
}

impl Viewer {
    pub fn new(car: &CarInfo) -> Viewer {
        Viewer { angle: Angle::Chase, car: car.clone(), landmarks: landmarks::all(), scenery: Vec::new(), follow: None }
    }

    /// What to show in place of the endless plane with its cones. Without any, it shows that plane. STUB: not shown yet.
    pub fn set_scenery(&mut self, scenery: Vec<Placed>) {
        self.scenery = scenery;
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
        let start = if previous.epoch == latest.epoch { previous } else { latest };
        let pose = pose::blend_snapshots(start, latest, clamp(share, 0.0, 1.0));
        let follow = follow::advance(&self.follow, latest.epoch, &pose.body, clamp(frame_time, 0.0, 1.0));
        self.follow = Some(follow);

        let eye = match self.angle {
            Angle::Chase => camera::chase(&pose.body, &follow),
            Angle::Cockpit => camera::cockpit(&self.car, &pose.body),
            Angle::Top => camera::top(&pose.body, &follow),
        };
        let lens = camera::lens(eye.field, size);
        Picture {
            camera: camera::camera(&eye, &lens),
            draws: self.draws(&pose, eye.position, meshes),
            lines: ground::grid(&eye, lens.pixels, pose.body.velocity),
        }
    }

    fn draws(&self, pose: &Pose, eye: Vec3, meshes: &Shapes<Mesh>) -> Vec<Draw> {
        let mut draws = Vec::new();
        // It goes with the camera. Only the lines and landmarks on it stand still.
        let below = place::Place { position: vec3(0.0, 0.0, -eye.z), orientation: IDENTITY, scale: vec3(1.0, 1.0, 1.0) };
        draws.push(Draw::new(meshes.ground, place::matrix(&below), WHITE));

        let body = place::Place {
            position: pose.body.position - eye,
            orientation: pose.body.orientation,
            scale: vec3(1.0, 1.0, 1.0),
        };
        with_shadow(&mut draws, meshes.body, &body, eye.z, WHITE);
        // One mesh serves both axles.
        let rear = divide_or(self.car.rear.wheel_radius, self.car.front.wheel_radius, 1.0);
        for i in 0..4 {
            let size = if i < 2 { 1.0 } else { rear };
            let wheel = place::Place {
                position: pose.wheels[i].position - eye,
                orientation: pose.wheels[i].orientation,
                scale: vec3(size, 1.0, size),
            };
            with_shadow(&mut draws, meshes.wheel, &wheel, eye.z, WHITE);
        }
        for landmark in &self.landmarks {
            let cone = place::Place {
                position: vec3(landmark.x, landmark.y, 0.0) - eye,
                orientation: IDENTITY,
                scale: vec3(landmark.width, landmark.width, landmark.height),
            };
            with_shadow(&mut draws, meshes.cone, &cone, eye.z, landmark.tint);
        }
        draws
    }
}

/// The shadow is the mesh itself, pressed flat onto the ground along the sun's rays.
fn with_shadow(draws: &mut Vec<Draw>, mesh: Mesh, place: &place::Place, eye_height: f64, tint: [f32; 4]) {
    draws.push(Draw::new(mesh, place::matrix(place), tint));
    draws.push(Draw::new(mesh, place::shadow(place, eye_height), BLACK));
}
