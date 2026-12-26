//! The world as seen by a camera that follows the car: meshes, transforms and lines, as plain data.
//!
//! There are two worlds. Without scenery, the ground is the plane z = 0 with a grid and cones, as on M1a's flat plane.
//! With scenery, it is what the scenery shows, and the cameras go by a `Road` or by the wheels. Positions
//! are `f64` until they are relative to the camera, so a picture is as steady far from the origin as near it.

mod body;
mod cabin;
mod camera;
mod car;
mod feel;
mod follow;
mod ground;
mod hull;
mod landmarks;
mod light;
mod mesh;
mod mirror;
mod others;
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
use car::{Drawn, Look};
use feel::Feel;
use follow::Follow;
use landmarks::Landmark;
use light::Underside;
use math::{clamp, vec3, Vec3, IDENTITY};
use place::Place;
use pose::Pose;
use others::Standing;
use shadows::Shadows;
use site::{Footing, Site};
pub use car::{generated, lit, split, CarShapes, Part, Places, FRONT, REAR};
pub use others::Other;
use tb_types::{Camera, CarInfo, Draw, LineVertex, Mesh, Mirror, Plane, Road, Segment, Shape, Snapshot};

/// Towards the sun: (-6, 6, 7) / 11, whose length is 1. It stands 40 degrees high in the afternoon, so that slopes and
/// the car's sides differ in brightness.
pub const SUN: Vec3 = Vec3 { x: -0.5454545454545454, y: 0.5454545454545454, z: 0.6363636363636364 };
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// The shapes that the caller has to upload, besides those of the cars and the scenery.
pub fn world() -> World<Shape> {
    World { ground: ground::shape(), cone: landmarks::shape(), sky: sky::sky(), land: sky::land() }
}

/// What a picture shows whatever the car and the track are.
#[derive(Clone, Copy, Debug)]
pub struct World<T> {
    pub ground: T,
    /// A traffic cone that stands on its origin. Its colour is the tint's.
    pub cone: T,
    /// Round the camera.
    pub sky: T,
    /// Around the scenery, up to the horizon.
    pub land: T,
}

impl<T> World<T> {
    /// Uploads each of them, for example. It stops at the first error.
    pub fn try_map<U, E>(self, mut change: impl FnMut(T) -> Result<U, E>) -> Result<World<U>, E> {
        Ok(World {
            ground: change(self.ground)?,
            cone: change(self.cone)?,
            sky: change(self.sky)?,
            land: change(self.land)?,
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
    pub mirror: Mirror,
    /// What the mirror shows, relative to its own camera.
    pub mirror_draws: Vec<Draw>,
}

/// The camera, which swings after the car.
pub struct Viewer {
    angle: Angle,
    tripod: Option<Tripod>,
    post: Option<Vec3>,
    rim: Option<f64>,
    livery: Option<[f32; 3]>,
    car: CarInfo,
    shapes: CarShapes<Mesh>,
    world: World<Mesh>,
    landmarks: Vec<Landmark>,
    scenery: Vec<Placed>,
    /// Of the land around the scenery.
    land_height: f64,
    has_motion: bool,
    ghost: Option<Ghost>,
    others: Vec<Other>,
    /// Of all others.
    other_shapes: CarShapes<Mesh>,
    mirror: Option<[u32; 4]>,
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
    pub fn new(car: &CarInfo, shapes: CarShapes<Mesh>, world: World<Mesh>) -> Viewer {
        Viewer {
            angle: Angle::Chase,
            tripod: None,
            post: None,
            rim: None,
            livery: None,
            car: car.clone(),
            other_shapes: shapes.clone(),
            shapes,
            world,
            landmarks: landmarks::all(),
            scenery: Vec::new(),
            land_height: 0.0,
            has_motion: true,
            ghost: None,
            others: Vec::new(),
            mirror: None,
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

    /// Whether the driver's head gives way to the acceleration, and kerbs shake the chase camera. They do at first.
    pub fn set_motion(&mut self, has_motion: bool) {
        self.has_motion = has_motion;
    }

    /// The ghost is there until this is called again.
    pub fn set_ghost(&mut self, ghost: Option<Ghost>) {
        self.ghost = ghost;
    }

    /// What the others look like, from now on. At first they look like the player's car.
    pub fn set_other_shapes(&mut self, shapes: CarShapes<Mesh>) {
        self.other_shapes = shapes;
    }

    /// Those that are there until this is called again, in any order.
    pub fn set_others(&mut self, others: impl IntoIterator<Item = Other>) {
        self.others.clear();
        self.others.extend(others);
    }

    /// Where in the picture the rear-view mirror is from now on: x, y, width and height, in pixels from the top left. It
    /// shows the others and the scenery behind the car, and there is none without scenery.
    pub fn set_mirror(&mut self, place: Option<[u32; 4]>) {
        self.mirror = place;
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

    /// The picture is taken from there until this is called with `None`. What of the car shows is up to the angle.
    pub fn set_tripod(&mut self, tripod: Option<Tripod>) {
        self.tripod = tripod;
    }

    /// A camera beside the track in place of the usual one, at this place of the world. It looks after the car.
    pub fn set_post(&mut self, post: Option<Vec3>) {
        self.post = post;
    }

    /// How far the driver's own steering wheel is turned, in rad and positive to the left, for the one in the car. `None`
    /// goes by the front wheels.
    pub fn set_rim(&mut self, rim: Option<f64>) {
        self.rim = rim.filter(|rim| rim.is_finite());
    }

    /// The paint of the car itself, in linear light. `None` is its own.
    pub fn set_livery(&mut self, livery: Option<[f32; 3]>) {
        self.livery = livery;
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
    ) -> Picture {
        let pose = pose_between(previous, latest, share);
        let footing = site::footing(&self.footing, latest.epoch, &self.car, &pose);
        self.footing = Some(footing);
        self.look_on(&footing, previous, latest, share, frame_time, size)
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
    ) -> Picture {
        let pose = pose_between(previous, latest, share);
        if self.scenery.is_empty() {
            self.paint(&Plane::FLAT, &pose, latest, share, frame_time, size)
        } else {
            self.paint(road, &pose, latest, share, frame_time, size)
        }
    }

    fn paint<R: Road>(
        &mut self,
        road: &R,
        pose: &Pose,
        latest: &Snapshot,
        share: f64,
        frame_time: f64,
        size: (u32, u32),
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

        let eye = match (&self.tripod, &self.post, self.angle) {
            (Some(tripod), _, _) => camera::standing(tripod, &pose.body, &site),
            (None, Some(post), _) => camera::beside(*post, &pose.body, &site),
            (None, None, Angle::Chase) => camera::chase(&pose.body, &follow, &feel, &site),
            (None, None, Angle::Cockpit) => camera::onboard(&self.shapes.places, &pose.body, &feel, &site, false),
            (None, None, Angle::Bonnet) => camera::onboard(&self.shapes.places, &pose.body, &feel, &site, true),
            (None, None, Angle::Top) => camera::top(&pose.body, &follow, &site),
        };
        self.eye = Some(eye.position);
        let lens = camera::lens(eye.field, size);
        let has_scenery = !self.scenery.is_empty();
        let foot = vec3(pose.body.position.x, pose.body.position.y, below.point.z);
        let cabin = self.is_inside().then_some((&pose.body, self.shapes.places.eye));
        let mirror = self.mirror.filter(|_| has_scenery);
        let shadows = Shadows::new(foot, &eye, self.tripod.is_none() && self.post.is_some(), mirror.is_some(), cabin);
        let (middle, half) = body::underside_of(&self.car);
        let orientation = pose.body.orientation;
        let middle = pose.body.position - eye.position + orientation.rotate(middle);
        let others = others::standing(&self.others, share, &eye, &lens, Some(&shadows));
        let own = Underside { middle, orientation, half, strength: 1.0 };
        let light = light::light(eye.position, &shadows, &others::undersides(own, &self.car, &others, eye.position));
        let (mirror, mirror_draws) = match mirror {
            Some(place) => mirror::reflection(self, place, &pose.body, share, &site, &shadows),
            None => (Mirror::NONE, Vec::new()),
        };
        Picture {
            camera: camera::camera(&eye, &lens, light),
            draws: self.draws(pose, latest, &others, &eye, &lens, &shadows),
            lines: if has_scenery { Vec::new() } else { ground::grid(&eye, lens.pixels, pose.body.velocity) },
            mirror,
            mirror_draws,
        }
    }

    /// Whether the camera goes with the car and looks ahead, so that a mirror tells something new.
    pub fn is_on_car(&self) -> bool {
        self.tripod.is_none() && self.post.is_none() && self.angle != Angle::Top
    }

    /// Whether one looks through the driver's eyes.
    fn is_inside(&self) -> bool {
        self.tripod.is_none() && self.post.is_none() && self.angle == Angle::Cockpit
    }

    fn draws(
        &self,
        pose: &Pose,
        latest: &Snapshot,
        others: &[Standing],
        eye: &Eye,
        lens: &Lens,
        shadows: &Shadows,
    ) -> Vec<Draw> {
        let mut draws = Vec::new();
        if self.scenery.is_empty() {
            // It goes with the camera. Only the lines and landmarks on it stand still.
            draws.push(Draw::new(self.world.ground, place::matrix(&still(vec3(0.0, 0.0, -eye.position.z))), WHITE));
        }
        // From their own eyes, only the driver's shadow shows.
        let flags = shadows.of_player();
        let driver = if self.is_inside() { flags | Draw::UNSEEN } else { flags };
        let livery = self.livery.unwrap_or(self.shapes.livery);
        let look = Look { flags, driver, tint: WHITE, livery, is_far: false, rim: self.rim };
        car::draws(&mut draws, &self.shapes, &[Drawn { pose, latest, look }], eye.position);
        others::draws(&mut draws, &self.other_shapes, others, eye.position);
        if self.scenery.is_empty() {
            for landmark in &self.landmarks {
                let foot = vec3(landmark.x, landmark.y, 0.0);
                let cone = Place {
                    position: foot - eye.position,
                    orientation: IDENTITY,
                    scale: vec3(landmark.width, landmark.width, landmark.height),
                };
                let flags = shadows.flags(foot, landmark.width.max(landmark.height) * 1.5);
                draws.push(Draw { flags, ..Draw::new(self.world.cone, place::matrix(&cone), landmark.tint) });
            }
        } else {
            scenery::draws(&mut draws, &self.scenery, eye, lens, Some(shadows));
        }
        self.far_draws(&mut draws, eye.position);
        self.see_through_draws(&mut draws, pose, others, eye.position);
        draws
    }

    /// The land and the sky. They come last of what is solid, since most of them is behind something.
    fn far_draws(&self, draws: &mut Vec<Draw>, eye: Vec3) {
        if !self.scenery.is_empty() {
            let land = still(vec3(0.0, 0.0, self.land_height - eye.z));
            draws.push(Draw::new(self.world.land, place::matrix(&land), WHITE));
        }
        draws.push(Draw::new(self.world.sky, place::matrix(&still(math::ZERO)), WHITE));
    }

    /// The ghost, the windscreens and whoever one sees through. The nearer one has to come last.
    fn see_through_draws(&self, draws: &mut Vec<Draw>, pose: &Pose, others: &[Standing], eye: Vec3) {
        let own = (pose.body.position - eye).length();
        // They go from the furthest to the nearest.
        let nearer = others.iter().position(|other| other.distance < own).unwrap_or(others.len());
        others::see_through_draws(draws, &self.other_shapes, &others[..nearer], eye);
        let mut ghost = Vec::new();
        let mut is_nearer = false;
        if let Some(Ghost { car, solid }) = &self.ghost {
            if *solid > 0.0 {
                let place = pose_between(car, car, 1.0);
                let tint = [1.0, 1.0, 1.0, clamp(*solid, 0.0, 1.0) as f32];
                let livery = self.shapes.livery;
                let look = Look { flags: Draw::GHOST, driver: Draw::GHOST, tint, livery, is_far: false, rim: None };
                car::draws(&mut ghost, &self.shapes, &[Drawn { pose: &place, latest: car, look }], eye);
                is_nearer = (place.body.position - eye).length() < own;
            }
        }
        if !is_nearer {
            draws.append(&mut ghost);
        }
        car::glass(draws, &self.shapes, pose, eye);
        draws.append(&mut ghost);
        others::see_through_draws(draws, &self.other_shapes, &others[nearer..], eye);
    }
}

/// At `position` from the camera, neither turned nor scaled.
fn still(position: Vec3) -> Place {
    Place { position, orientation: IDENTITY, scale: vec3(1.0, 1.0, 1.0) }
}

fn pose_between(previous: &Snapshot, latest: &Snapshot, share: f64) -> Pose {
    let start = if previous.epoch == latest.epoch { previous } else { latest };
    pose::blend_snapshots(start, latest, clamp(share, 0.0, 1.0))
}
