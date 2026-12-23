//! The world as seen by a camera that follows the car: meshes, transforms and lines, as plain data.
//!
//! There are two worlds. Without scenery, the ground is the plane z = 0 with a grid and cones, as on M1a's flat plane.
//! With scenery, it is what the scenery shows, and the cameras go by a `Road` or by the wheels. Positions
//! are `f64` until they are relative to the camera, so a picture is as steady far from the origin as near it.

mod body;
mod cabin;
mod camera;
mod feel;
mod follow;
mod ground;
mod hull;
mod landmarks;
mod light;
mod mesh;
mod place;
mod pose;
mod scenery;
mod shadows;
mod site;
mod sky;
#[cfg(test)]
mod tests;
mod wheel;

use camera::{Eye, Lens};
use feel::Feel;
use follow::Follow;
use landmarks::Landmark;
use light::Underside;
use math::{clamp, divide_or, vec3, Vec3, IDENTITY};
use place::Place;
use pose::Pose;
use shadows::Shadows;
use site::{Footing, Site};
use tb_types::{Camera, CarInfo, Draw, LineVertex, Mesh, Plane, Road, Segment, Shape, Snapshot};

/// Towards the sun: (-6, 6, 7) / 11, whose length is 1. It stands 40 degrees high in the afternoon, so that slopes and
/// the car's sides differ in brightness.
pub const SUN: Vec3 = Vec3 { x: -0.5454545454545454, y: 0.5454545454545454, z: 0.6363636363636364 };
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// How far the steering wheel turns for each radian of the front wheels, and at most in rad.
const STEERING_RATIO: f64 = 12.0;
const MOST_STEERING: f64 = 7.0;
/// Below this, a foot only rests on the pedal.
const BRAKING: f64 = 0.02;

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
        glass: body::windscreen(car),
    }
}

/// What a picture has beyond the least.
#[derive(Clone, Copy, Debug)]
pub struct Details<T> {
    /// Round the camera.
    pub sky: T,
    /// Around the scenery, up to the horizon.
    pub land: T,
    /// The rest is part of the car.
    pub driver: T,
    pub steering_wheel: T,
    pub brake_lights: T,
    pub caliper: T,
    /// See-through.
    pub glass: T,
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
            glass: change(self.glass)?,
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

/// A camera at a fixed place beside the car, for pictures of it.
#[derive(Clone, Copy, Debug)]
pub struct Tripod {
    /// In m along the car's axes, from the body's centre of mass. It is kept above the ground.
    pub eye: Vec3,
    /// What is in the middle of the picture. It can't be straight above or below the eye.
    pub target: Vec3,
    /// The angle from the picture's bottom to its top in degrees, between 0 and 180.
    pub field: f64,
}

/// Another car that one sees through, in the same shapes as the player's. It has no glass and throws no shadow.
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
    /// Whether it throws a shadow. The ground needn't, as long as no slope is steeper than the sun's rays.
    pub casts: bool,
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
    tripod: Option<Tripod>,
    car: CarInfo,
    landmarks: Vec<Landmark>,
    details: Option<Details<Mesh>>,
    scenery: Vec<Placed>,
    /// Of the land around the scenery.
    land_height: f64,
    has_motion: bool,
    ghost: Option<Ghost>,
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
            tripod: None,
            car: car.clone(),
            landmarks: landmarks::all(),
            details: None,
            scenery: Vec::new(),
            land_height: 0.0,
            has_motion: true,
            ghost: None,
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

    /// The meshes of `details`. Without them there is no sky and no glass, no driver, no steering wheel and no brake light.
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

    pub fn next_angle(&mut self) {
        self.angle = match self.angle {
            Angle::Chase => Angle::Cockpit,
            Angle::Cockpit => Angle::Bonnet,
            Angle::Bonnet => Angle::Top,
            Angle::Top => Angle::Chase,
        };
    }

    /// The picture is taken from there until this is called with `None`. What of the car shows is up to the angle.
    pub fn set_tripod(&mut self, tripod: Option<Tripod>) {
        self.tripod = tripod;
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
    /// walls. Without scenery, the road doesn't count.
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

        let eye = match (&self.tripod, self.angle) {
            (Some(tripod), _) => camera::standing(tripod, &pose.body, &site),
            (None, Angle::Chase) => camera::chase(&pose.body, &follow, &feel, &site),
            (None, Angle::Cockpit) => camera::onboard(&self.car, &pose.body, &feel, &site, false),
            (None, Angle::Bonnet) => camera::onboard(&self.car, &pose.body, &feel, &site, true),
            (None, Angle::Top) => camera::top(&pose.body, &follow, &site),
        };
        let lens = camera::lens(eye.field, size);
        let has_scenery = !self.scenery.is_empty();
        let shadows = Shadows::new(vec3(pose.body.position.x, pose.body.position.y, below.point.z), &eye);
        let (middle, half) = body::underside_of(&self.car);
        let orientation = pose.body.orientation;
        let middle = pose.body.position - eye.position + orientation.rotate(middle);
        let light = light::light(eye.position, &shadows, &Underside { middle, orientation, half });
        Picture {
            camera: camera::camera(&eye, &lens, light),
            draws: self.draws(pose, latest, &eye, &lens, &shadows, meshes),
            lines: if has_scenery { Vec::new() } else { ground::grid(&eye, lens.pixels, pose.body.velocity) },
        }
    }

    fn draws(
        &self,
        pose: &Pose,
        latest: &Snapshot,
        eye: &Eye,
        lens: &Lens,
        shadows: &Shadows,
        meshes: &Shapes<Mesh>,
    ) -> Vec<Draw> {
        let mut draws = Vec::new();
        let still = |position: Vec3| Place { position, orientation: IDENTITY, scale: vec3(1.0, 1.0, 1.0) };
        if self.scenery.is_empty() {
            // It goes with the camera. Only the lines and landmarks on it stand still.
            draws.push(Draw::new(meshes.ground, place::matrix(&still(vec3(0.0, 0.0, -eye.position.z))), WHITE));
        }
        // From their own eyes, only the driver's shadow shows.
        let is_inside = self.tripod.is_none() && self.angle == Angle::Cockpit;
        let driver = if is_inside { CASTS | Draw::UNSEEN } else { CASTS };
        self.car_draws(&mut draws, pose, latest, eye.position, meshes, &Look { flags: CASTS, driver, tint: WHITE });
        if self.scenery.is_empty() {
            for landmark in &self.landmarks {
                let foot = vec3(landmark.x, landmark.y, 0.0);
                let cone = Place {
                    position: foot - eye.position,
                    orientation: IDENTITY,
                    scale: vec3(landmark.width, landmark.width, landmark.height),
                };
                let flags = shadows.flags(foot, landmark.width.max(landmark.height) * 1.5);
                draws.push(Draw { flags, ..Draw::new(meshes.cone, place::matrix(&cone), landmark.tint) });
            }
        } else {
            scenery::draws(&mut draws, &self.scenery, eye, lens, shadows);
        }
        // Last, since most of it is behind something.
        if let Some(details) = &self.details {
            if !self.scenery.is_empty() {
                let land = still(vec3(0.0, 0.0, self.land_height - eye.position.z));
                draws.push(Draw::new(details.land, place::matrix(&land), WHITE));
            }
            draws.push(Draw::new(details.sky, place::matrix(&still(math::ZERO)), WHITE));
        }
        self.see_through_draws(&mut draws, pose, eye.position, meshes);
        draws
    }

    /// The ghost and the windscreen. The nearer one has to come last.
    fn see_through_draws(&self, draws: &mut Vec<Draw>, pose: &Pose, eye: Vec3, meshes: &Shapes<Mesh>) {
        let mut ghost = Vec::new();
        let mut is_nearer = false;
        if let Some(Ghost { car, solid }) = &self.ghost {
            if *solid > 0.0 {
                let place = pose_between(car, car, 1.0);
                let tint = [1.0, 1.0, 1.0, clamp(*solid, 0.0, 1.0) as f32];
                self.car_draws(&mut ghost, &place, car, eye, meshes, &Look { flags: Draw::GHOST, driver: Draw::GHOST, tint });
                is_nearer = (place.body.position - eye).length() < (pose.body.position - eye).length();
            }
        }
        if !is_nearer {
            draws.append(&mut ghost);
        }
        if let Some(details) = &self.details {
            let body = Place { position: pose.body.position - eye, orientation: pose.body.orientation, scale: vec3(1.0, 1.0, 1.0) };
            draws.push(Draw { flags: Draw::GLASS, ..Draw::new(details.glass, place::matrix(&body), WHITE) });
        }
        draws.append(&mut ghost);
    }

    /// All but the glass.
    fn car_draws(&self, draws: &mut Vec<Draw>, pose: &Pose, latest: &Snapshot, eye: Vec3, meshes: &Shapes<Mesh>, look: &Look) {
        let mut add = |mesh: Mesh, place: &Place, flags: u32| {
            draws.push(Draw { flags, ..Draw::new(mesh, place::matrix(place), look.tint) });
        };
        let whole = vec3(1.0, 1.0, 1.0);
        let body = Place { position: pose.body.position - eye, orientation: pose.body.orientation, scale: whole };
        add(meshes.body, &body, look.flags);
        // One mesh serves both axles.
        let rear = divide_or(self.car.rear.wheel_radius, self.car.front.wheel_radius, 1.0);
        for i in 0..4 {
            let size = if i < 2 { 1.0 } else { rear };
            let position = pose.wheels[i].position - eye;
            add(meshes.wheel, &Place { position, orientation: pose.wheels[i].orientation, scale: vec3(size, 1.0, size) }, look.flags);
        }
        let Some(details) = &self.details else { return };

        for wheel in &pose.wheels {
            add(details.caliper, &Place { position: wheel.position - eye, orientation: wheel.hub, scale: whole }, look.flags);
        }
        add(details.driver, &body, look.driver);
        let turned = clamp(pose.steer * STEERING_RATIO, -MOST_STEERING, MOST_STEERING);
        let steering_wheel = Place {
            position: body.position + body.orientation.rotate(cabin::wheel_place(&self.car)),
            orientation: body.orientation.times(cabin::wheel_turn(turned)),
            scale: whole,
        };
        add(details.steering_wheel, &steering_wheel, look.flags);
        if latest.control.brake > BRAKING {
            add(details.brake_lights, &body, look.flags & Draw::GHOST);
        }
    }
}

/// The player's car is in the smallest shadow map, which goes with it.
const CASTS: u32 = Draw::MAPS[0];

/// How the parts of a car are drawn: with these flags, and others for the driver.
struct Look {
    flags: u32,
    driver: u32,
    tint: [f32; 4],
}

fn pose_between(previous: &Snapshot, latest: &Snapshot, share: f64) -> Pose {
    let start = if previous.epoch == latest.epoch { previous } else { latest };
    pose::blend_snapshots(start, latest, clamp(share, 0.0, 1.0))
}
