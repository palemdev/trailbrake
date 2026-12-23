//! The world as seen by a camera that follows the car: meshes, transforms and lines, as plain data.
//!
//! There are two worlds. Without scenery, the ground is the plane z = 0 with a grid and cones, as on M1a's flat plane.
//! With scenery, it is what the scenery shows, and the shadows and cameras go by a `Road` or by the wheels. Positions
//! are `f64` until they are relative to the camera, so a picture is as steady far from the origin as near it.

mod body;
mod cabin;
mod camera;
mod feel;
mod follow;
mod ground;
mod hull;
mod landmarks;
mod mesh;
mod place;
mod pose;
mod scenery;
mod site;
mod sky;
#[cfg(test)]
mod tests;
mod wheel;

use camera::{Eye, Lens};
use feel::Feel;
use follow::Follow;
use landmarks::Landmark;
use math::{clamp, divide_or, vec3, Quat, Vec3, IDENTITY};
use place::Place;
use pose::Pose;
use site::{Footing, Site};
use tb_types::{Camera, CarInfo, Draw, Ground, LineVertex, Mesh, Plane, Road, Segment, Shape, Snapshot};

/// Towards the sun: (-6, 6, 7) / 11, whose length is 1. It stands 40 degrees high in the afternoon, so that slopes and
/// the car's sides differ in brightness.
pub const SUN: Vec3 = Vec3 { x: -0.5454545454545454, y: 0.5454545454545454, z: 0.6363636363636364 };
/// How bright a surface is that the sun doesn't reach, against 1 for one that faces the sun.
pub const AMBIENT: f64 = 0.42;

const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// How far the steering wheel turns for each radian of the front wheels, and at most in rad.
const STEERING_RATIO: f64 = 12.0;
const MOST_STEERING: f64 = 7.0;
/// Below this, a foot only rests on the pedal.
const BRAKING: f64 = 0.02;
/// How much nearer to the camera the shadows are on scenery, by their distance. See `place::shadow`.
const SHADOW_PULL: f64 = 0.01;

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

/// More shapes to upload, for `Viewer::set_details`.
pub fn details(car: &CarInfo) -> Details<Shape> {
    Details {
        sky: sky::sky(),
        land: sky::land(),
        driver: cabin::driver(car),
        steering_wheel: cabin::steering_wheel(),
        brake_lights: body::brake_lights(car),
        caliper: wheel::caliper(&car.front),
        body_shadow: body::shadow(car),
        wheel_shadow: wheel::outline(&car.front),
        gloom: body::gloom(car),
    }
}

/// What a picture has beyond the least. Some of the shapes have normals of length 0, which take no light from the sun.
#[derive(Clone, Copy, Debug)]
pub struct Details<T> {
    /// Round the camera.
    pub sky: T,
    /// Around the scenery, up to the horizon.
    pub land: T,
    /// The rest is part of the car, or its shadow.
    pub driver: T,
    pub steering_wheel: T,
    pub brake_lights: T,
    pub caliper: T,
    pub body_shadow: T,
    pub wheel_shadow: T,
    pub gloom: T,
}

impl<T> Details<T> {
    /// Uploads each of them, for example. It stops at the first error.
    pub fn try_map<U, E>(self, mut change: impl FnMut(T) -> Result<U, E>) -> Result<Details<U>, E> {
        Ok(Details {
            sky: change(self.sky)?,
            land: change(self.land)?,
            driver: change(self.driver)?,
            steering_wheel: change(self.steering_wheel)?,
            brake_lights: change(self.brake_lights)?,
            caliper: change(self.caliper)?,
            body_shadow: change(self.body_shadow)?,
            wheel_shadow: change(self.wheel_shadow)?,
            gloom: change(self.gloom)?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Angle {
    Chase,
    /// From where the driver's head is.
    Cockpit,
    /// From above the bonnet, without anything of the car near by.
    Bonnet,
    /// From high above.
    Top,
}

/// Another car that one sees through, in the same shapes as the player's. It throws no shadow.
#[derive(Clone, Debug)]
pub struct Ghost {
    pub car: Snapshot,
    /// From 0, where it isn't there, to 1.
    pub solid: f64,
}

/// A part of the world that stands still, such as a piece of a track.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub mesh: Mesh,
    /// Of the mesh, in the world. The ground in it isn't more than 3 m below this.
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
    details: Option<Details<Mesh>>,
    scenery: Vec<Placed>,
    /// Of the land around the scenery.
    land_height: f64,
    has_motion: bool,
    ghost: Option<Ghost>,
    /// Where the camera was in the last picture.
    eye: Option<Vec3>,
    /// These are `None` until the first call of `look`.
    follow: Option<Follow>,
    feel: Option<Feel>,
    footing: Option<Footing>,
    /// The epoch that it is of, and where the car was on the road.
    near: Option<(u64, Segment)>,
}

impl Viewer {
    pub fn new(car: &CarInfo) -> Viewer {
        Viewer {
            angle: Angle::Chase,
            car: car.clone(),
            landmarks: landmarks::all(),
            details: None,
            scenery: Vec::new(),
            land_height: 0.0,
            has_motion: true,
            ghost: None,
            eye: None,
            follow: None,
            feel: None,
            footing: None,
            near: None,
        }
    }

    /// What to show in place of the endless plane with its cones. Without any, it shows that plane.
    pub fn set_scenery(&mut self, scenery: Vec<Placed>) {
        self.land_height = scenery::land_height(&scenery);
        self.scenery = scenery;
    }

    /// The meshes of `details`. Without them there is no sky, no driver, no steering wheel, no brake light and
    /// nothing dark under the car.
    pub fn set_details(&mut self, details: Details<Mesh>) {
        self.details = Some(details);
    }

    /// Whether the driver's head gives way to the acceleration, and kerbs shake the chase camera. They do at first.
    pub fn set_motion(&mut self, has_motion: bool) {
        self.has_motion = has_motion;
    }

    /// The ghost is there until this is called again.
    pub fn set_ghost(&mut self, ghost: Option<Ghost>) {
        self.ghost = ghost;
    }

    /// Where the camera was in the last picture, in the world.
    pub fn eye(&self) -> Option<Vec3> {
        self.eye
    }

    pub fn next_angle(&mut self) {
        self.angle = match self.angle {
            Angle::Chase => Angle::Cockpit,
            Angle::Cockpit => Angle::Bonnet,
            Angle::Bonnet => Angle::Top,
            Angle::Top => Angle::Chase,
        };
    }

    pub fn angle(&self) -> Angle {
        self.angle
    }

    /// The car is `share` of the way from `previous` to `latest`, or at `latest` if their epochs differ.
    /// `frame_time` is the seconds since the last call.
    ///
    /// With scenery, the ground is taken to be a plane through where the wheels touch it, and walls aren't known.
    /// `look_on` knows better.
    pub fn look(
        &mut self,
        previous: &Snapshot,
        latest: &Snapshot,
        share: f64,
        frame_time: f64,
        size: (u32, u32),
        meshes: &Shapes<Mesh>,
    ) -> Picture {
        let pose = pose_between(previous, latest, share);
        let footing = site::footing(&self.footing, latest.epoch, &self.car, &pose);
        self.footing = Some(footing);
        self.look_on(&footing, previous, latest, share, frame_time, size, meshes)
    }

    /// The same on a road that the scenery shows, such as a `Track`. It keeps the cameras above its ground and out of its
    /// walls, and the shadows lie on its ground. Without scenery, the road doesn't count.
    pub fn look_on<R: Road>(
        &mut self,
        road: &R,
        previous: &Snapshot,
        latest: &Snapshot,
        share: f64,
        frame_time: f64,
        size: (u32, u32),
        meshes: &Shapes<Mesh>,
    ) -> Picture {
        let pose = pose_between(previous, latest, share);
        if self.scenery.is_empty() {
            self.paint(&Plane::FLAT, &pose, latest, frame_time, size, meshes)
        } else {
            self.paint(road, &pose, latest, frame_time, size, meshes)
        }
    }

    fn paint<R: Road>(
        &mut self,
        road: &R,
        pose: &Pose,
        latest: &Snapshot,
        frame_time: f64,
        size: (u32, u32),
        meshes: &Shapes<Mesh>,
    ) -> Picture {
        let mut near = match self.near {
            Some((epoch, near)) if epoch == latest.epoch => near,
            _ => Segment::UNKNOWN,
        };
        road.ground(pose.body.position, &mut near);
        self.near = Some((latest.epoch, near));
        let site = Site { road, near };

        let seconds = clamp(frame_time, 0.0, 1.0);
        let below = site.ground(pose.body.position);
        let follow = follow::advance(&self.follow, latest.epoch, &pose.body, below.normal, seconds);
        self.follow = Some(follow);
        let mut feel = feel::advance(&self.feel, latest, seconds);
        self.feel = Some(feel);
        if !self.has_motion {
            feel = feel.still();
        }

        let eye = match self.angle {
            Angle::Chase => camera::chase(&pose.body, &follow, &feel, &site),
            Angle::Cockpit => camera::onboard(&self.car, &pose.body, &feel, &site, false),
            Angle::Bonnet => camera::onboard(&self.car, &pose.body, &feel, &site, true),
            Angle::Top => camera::top(&pose.body, &follow, &site),
        };
        self.eye = Some(eye.position);
        let lens = camera::lens(eye.field, size);
        let has_scenery = !self.scenery.is_empty();
        Picture {
            camera: camera::camera(&eye, &lens),
            draws: self.draws(pose, latest, &eye, &lens, &site, meshes),
            lines: if has_scenery { Vec::new() } else { ground::grid(&eye, lens.pixels, pose.body.velocity) },
        }
    }

    fn draws<R: Road>(
        &self,
        pose: &Pose,
        latest: &Snapshot,
        eye: &Eye,
        lens: &Lens,
        site: &Site<R>,
        meshes: &Shapes<Mesh>,
    ) -> Vec<Draw> {
        let mut draws = Vec::new();
        let still = |position: Vec3| Place { position, orientation: IDENTITY, scale: vec3(1.0, 1.0, 1.0) };
        if self.scenery.is_empty() {
            // It goes with the camera. Only the lines and landmarks on it stand still.
            draws.push(clear(meshes.ground, &still(vec3(0.0, 0.0, -eye.position.z))));
        }
        self.car_draws(&mut draws, pose, latest, eye.position, site, meshes);
        self.ghost_draws(&mut draws, eye.position, meshes);
        if self.scenery.is_empty() {
            let ground = Ground { point: vec3(0.0, 0.0, -eye.position.z), normal: math::UP, surface: Plane::FLAT.surface };
            for landmark in &self.landmarks {
                let cone = Place {
                    position: vec3(landmark.x, landmark.y, 0.0) - eye.position,
                    orientation: IDENTITY,
                    scale: vec3(landmark.width, landmark.width, landmark.height),
                };
                draws.push(Draw::new(meshes.cone, place::matrix(&cone), landmark.tint));
                draws.push(shadow(meshes.cone, &cone, &ground, 0.0));
            }
        } else {
            scenery::draws(&mut draws, &self.scenery, eye, lens);
        }
        // Last, since most of it is behind something.
        if let Some(details) = &self.details {
            if !self.scenery.is_empty() {
                let land = still(vec3(0.0, 0.0, self.land_height - eye.position.z));
                draws.push(clear(details.land, &land));
            }
            draws.push(clear(details.sky, &still(math::ZERO)));
        }
        draws
    }

    /// All of a car but its shadows.
    fn ghost_draws(&self, draws: &mut Vec<Draw>, eye: Vec3, meshes: &Shapes<Mesh>) {
        let Some(Ghost { car, solid }) = &self.ghost else { return };
        if !(*solid > 0.0) {
            return;
        }
        let pose = pose_between(car, car, 1.0);
        let tint = [1.0, 1.0, 1.0, clamp(*solid, 0.0, 1.0) as f32];
        let whole = vec3(1.0, 1.0, 1.0);
        let mut add = |mesh: Mesh, position: Vec3, orientation: Quat, scale: Vec3| {
            draws.push(Draw::new(mesh, place::matrix(&Place { position: position - eye, orientation, scale }), tint));
        };
        let body = &pose.body;
        add(meshes.body, body.position, body.orientation, whole);
        let rear = divide_or(self.car.rear.wheel_radius, self.car.front.wheel_radius, 1.0);
        for i in 0..4 {
            let size = if i < 2 { 1.0 } else { rear };
            add(meshes.wheel, pose.wheels[i].position, pose.wheels[i].orientation, vec3(size, 1.0, size));
        }
        let Some(details) = &self.details else { return };
        for wheel in &pose.wheels {
            add(details.caliper, wheel.position, wheel.hub, whole);
        }
        add(details.driver, body.position, body.orientation, whole);
        if car.control.brake > BRAKING {
            add(details.brake_lights, body.position, body.orientation, whole);
        }
    }

    fn car_draws<R: Road>(
        &self,
        draws: &mut Vec<Draw>,
        pose: &Pose,
        latest: &Snapshot,
        eye: Vec3,
        site: &Site<R>,
        meshes: &Shapes<Mesh>,
    ) {
        let pull = if self.scenery.is_empty() { 0.0 } else { SHADOW_PULL };
        let (body_shadow, wheel_shadow) = match &self.details {
            Some(details) => (details.body_shadow, details.wheel_shadow),
            None => (meshes.body, meshes.wheel),
        };
        // The ground where the sun throws the shadow of a point.
        let landing = |point: Vec3| {
            let below = site.ground(point);
            let drop = (point - below.point).dot(below.normal) / SUN.dot(below.normal).max(0.15);
            let mut ground = site.ground(point - SUN * clamp(drop, 0.0, 30.0));
            ground.point = ground.point - eye;
            ground
        };

        let body = Place { position: pose.body.position - eye, orientation: pose.body.orientation, scale: vec3(1.0, 1.0, 1.0) };
        let ground = landing(pose.body.position);
        let place = place::matrix(&body);
        draws.push(Draw::new(meshes.body, place, WHITE));
        draws.push(shadow(body_shadow, &body, &ground, pull));
        // One mesh serves both axles.
        let rear = divide_or(self.car.rear.wheel_radius, self.car.front.wheel_radius, 1.0);
        for i in 0..4 {
            let size = if i < 2 { 1.0 } else { rear };
            let position = pose.wheels[i].position - eye;
            let wheel = Place { position, orientation: pose.wheels[i].orientation, scale: vec3(size, 1.0, size) };
            draws.push(Draw::new(meshes.wheel, place::matrix(&wheel), WHITE));
            let ground = landing(pose.wheels[i].position);
            draws.push(shadow(wheel_shadow, &wheel, &ground, pull));
        }
        let Some(details) = &self.details else { return };

        for wheel in &pose.wheels {
            let hub = Place { position: wheel.position - eye, orientation: wheel.hub, scale: vec3(1.0, 1.0, 1.0) };
            draws.push(Draw::new(details.caliper, place::matrix(&hub), WHITE));
        }
        if self.angle != Angle::Cockpit {
            draws.push(Draw::new(details.driver, place, WHITE));
        }
        let turned = clamp(pose.steer * STEERING_RATIO, -MOST_STEERING, MOST_STEERING);
        let steering_wheel = Place {
            position: body.position + body.orientation.rotate(cabin::wheel_place(&self.car)),
            orientation: body.orientation.times(cabin::wheel_turn(turned)),
            scale: vec3(1.0, 1.0, 1.0),
        };
        draws.push(Draw::new(details.steering_wheel, place::matrix(&steering_wheel), WHITE));
        if latest.control.brake > BRAKING {
            draws.push(Draw::new(details.brake_lights, place, WHITE));
        }
        // It shrinks away as the car leaves the ground or tips over.
        let height = (body.position - ground.point).dot(ground.normal) - self.car.mass_height;
        let upright = body.orientation.rotate(math::UP).dot(ground.normal);
        let size = 1.0 - (clamp(height - 0.08, 0.0, 0.4) + clamp(0.97 - upright, 0.0, 0.4)) / 0.4;
        if size > 0.0 {
            let gloom = Place { scale: vec3(size, size, 1.0), ..body };
            let mut gloom = shadow(details.gloom, &gloom, &ground, pull);
            // Its mesh has the strength for level ground already.
            gloom.tint[3] /= sunlight(math::UP) as f32;
            draws.push(gloom);
        }
    }
}

fn pose_between(previous: &Snapshot, latest: &Snapshot, share: f64) -> Pose {
    let start = if previous.epoch == latest.epoch { previous } else { latest };
    pose::blend_snapshots(start, latest, clamp(share, 0.0, 1.0))
}

/// How much of the light on a surface is the sun's own, which is what a shadow takes.
fn sunlight(normal: Vec3) -> f64 {
    let sun = (1.0 - AMBIENT) * SUN.dot(normal).max(0.0);
    sun / (sun + AMBIENT)
}

fn shadow(mesh: Mesh, place: &Place, ground: &Ground, pull: f64) -> Draw {
    let tint = [1.0, 1.0, 1.0, sunlight(ground.normal) as f32];
    Draw { flags: Draw::SHADOW, ..Draw::new(mesh, place::shadow(place, ground, pull), tint) }
}

/// What has the haze in its own colours.
fn clear(mesh: Mesh, place: &Place) -> Draw {
    Draw { flags: Draw::CLEAR, ..Draw::new(mesh, place::matrix(place), WHITE) }
}
