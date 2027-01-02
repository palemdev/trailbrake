//! The world as seen by a camera that follows the car: meshes, transforms and lines, as plain data.
//!
//! There are two worlds. Without scenery, the ground is the plane z = 0 with a grid and cones, as on M1a's flat plane.
//! With scenery, it is what the scenery shows, and the cameras go by a `Road` or by the wheels. Positions
//! are `f64` until they are relative to the camera, so a picture is as steady far from the origin as near it.

mod air;
mod body;
mod cabin;
mod camera;
mod car;
mod coupe;
mod dash;
mod dashes;
mod feel;
mod follow;
mod ground;
mod headset;
mod hull;
mod landmarks;
mod light;
mod mesh;
mod mirror;
mod others;
mod place;
mod pose;
mod rain;
mod scenery;
mod screens;
mod shadows;
mod shot;
mod site;
mod sky;
#[cfg(test)]
mod tests;
mod traces;
mod tread;
mod water;
mod wheel;
mod woods;

pub use air::{tow, Air};
use car::{Drawn, Look};
use feel::Feel;
use follow::Follow;
use headset::{Calm, Eyes};
use day::Day;
pub use day::AFTERNOON;
use landmarks::Landmark;
use light::Underside;
use math::{clamp, vec3, Vec3, FORWARD, IDENTITY};
use place::Place;
use pose::Pose;
use others::Standing;
use shadows::Shadows;
use screens::{Views, NOWHERE};
use site::{Footing, Site};
pub use car::{generated, lit, plain, usual, CarShapes, Livery, Part, Places, FRONT, REAR, ZONES};
pub use dash::{Display, Sign};
pub use dashes::Dash;
pub use light::Pools;
pub use camera::Seat;
pub use headset::{screen_of, Fit, Head, Sway, PANE};
pub use others::Other;
pub use tread::with_tread;
pub use water::{water_under, Puddle};
pub use screens::{Middle, Monitors};
pub use shot::{in_window, Shot};
pub use woods::{Groves, Kind, Tree, Woods, DISTANCES, LAWN};
use tb_types::{Camera, CarInfo, Draw, Headset, Light, LineVertex, Mesh, Mirror, Plane, Quality, Road, Segment, Shape, Side, Snapshot, Weather, DT};

/// Around a big screen.
const DARK: [f32; 4] = [0.004, 0.005, 0.007, 1.0];
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// The shapes that the caller has to upload, besides those of the cars and the scenery.
pub fn world() -> World<Shape> {
    World { ground: ground::shape(), cone: landmarks::shape(), sky: sky::sky(), land: sky::land(), puff: traces::puff(), mark: traces::mark(), rain: rain::shape(), dash: dashes::shape() }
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
    /// A piece of smoke, and one of a mark on the road.
    pub puff: T,
    pub mark: T,
    /// Drops that fall round the camera.
    pub rain: T,
    /// Of the racing line, whose colour is the tint's.
    pub dash: T,
}

impl<T> World<T> {
    /// Uploads each of them, for example. It stops at the first error.
    pub fn try_map<U, E>(self, mut change: impl FnMut(T) -> Result<U, E>) -> Result<World<U>, E> {
        Ok(World {
            ground: change(self.ground)?,
            cone: change(self.cone)?,
            sky: change(self.sky)?,
            land: change(self.land)?,
            puff: change(self.puff)?,
            mark: change(self.mark)?,
            rain: change(self.rain)?,
            dash: change(self.dash)?,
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

/// Half of how far around a swaying tripod goes, in rad, and how long it takes there and back, in s.
const SWAY: f64 = 0.06;
const SWAY_TIME: f64 = 50.0;

impl Tripod {
    /// After so many seconds of a slow move around what it looks at, and back again. It begins and turns gently.
    pub fn swayed(self, seconds: f64) -> Tripod {
        // It comes from one end, so that it stands still at first.
        let angle = SWAY * (1.0 - (2.0 * std::f64::consts::PI * seconds / SWAY_TIME).cos());
        let (sin, cos) = (angle.sin(), angle.cos());
        let (x, y) = (self.eye.x - self.target.x, self.eye.y - self.target.y);
        let eye = Vec3 { x: self.target.x + x * cos - y * sin, y: self.target.y + x * sin + y * cos, ..self.eye };
        Tripod { eye, ..self }
    }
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
    /// The cosine of the angle of its steepest triangle: 1 if all of it is level.
    pub level: f64,
    /// Whether it throws a shadow at any hour. The ground needn't: it does so only while the sun
    /// is lower than its slopes.
    pub casts: bool,
    /// `Draw::LEAVES` if it needs a sheet, `Draw::GLASS` if one sees through it, or 0.
    pub flags: u32,
    pub when: When,
}

/// While which scenery something is there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When {
    Always,
    /// Only while all of the track's own is.
    Old,
    /// Only while `Woods::has_kits`.
    New,
    /// The same, and only while lamps shine.
    Dark,
}

/// What one frame shows apart from the HUD.
pub struct Picture {
    pub camera: Camera,
    pub draws: Vec<Draw>,
    pub lines: Vec<LineVertex>,
    pub mirror: Mirror,
    /// What the mirror shows, relative to its own camera.
    pub mirror_draws: Vec<Draw>,
    /// What the left and the right monitor show, if there are three, and else none.
    pub sides: Vec<Side>,
    pub side_draws: Vec<Draw>,
    /// `Headset::NONE` unless `Viewer::set_head` says that there is one.
    pub headset: Headset,
}

/// The camera, which swings after the car.
pub struct Viewer {
    angle: Angle,
    tripod: Option<Tripod>,
    shot: Option<Shot>,
    /// The car itself isn't in the picture.
    is_absent: bool,
    rim: Option<f64>,
    livery: Livery,
    /// On the display in the car, and the size of the glass that they are made for, in mm.
    signs: Vec<Sign>,
    glass: [f64; 2],
    car: CarInfo,
    shapes: CarShapes<Mesh>,
    world: World<Mesh>,
    landmarks: Vec<Landmark>,
    scenery: Vec<Placed>,
    woods: Woods,
    /// Its `trees`.
    grown: Vec<woods::Grown>,
    quality: Quality,
    /// Of the land around the scenery.
    land_height: f64,
    /// Whether the scenery shows the land up to the horizon, so that `World::land` stays away.
    has_horizon: bool,
    has_motion: bool,
    ghost: Option<Ghost>,
    dashes: Vec<Dash>,
    air: Air,
    /// Of the others, if it isn't the player's.
    other_car: Option<CarInfo>,
    others: Vec<Other>,
    /// What driving has left behind.
    puffs: Vec<effects::Seen>,
    marks: Vec<effects::Mark>,
    /// Of all others.
    other_shapes: CarShapes<Mesh>,
    mirror: Option<[u32; 4]>,
    monitors: Option<Monitors>,
    head: Option<Head>,
    /// Where the camera was in the last picture.
    eye: Option<Vec3>,
    /// These are `None` until the first call of `look`.
    follow: Option<Follow>,
    feel: Option<Feel>,
    calm: Option<Calm>,
    fit: Fit,
    seat: Seat,
    footing: Option<Footing>,
    /// The epoch that it is of, and where the car was on the road.
    near: Option<(u64, Segment)>,
    day: Day,
    weather: Weather,
    /// Of the picture, in s of the simulation.
    time: f64,
    puddles: Vec<Puddle>,
    pools: Option<Pools>,
}

impl Viewer {
    pub fn new(car: &CarInfo, shapes: CarShapes<Mesh>, world: World<Mesh>) -> Viewer {
        Viewer {
            angle: Angle::Chase,
            tripod: None,
            shot: None,
            is_absent: false,
            rim: None,
            livery: usual(),
            signs: Vec::new(),
            glass: [1.0; 2],
            car: car.clone(),
            other_shapes: shapes.clone(),
            shapes,
            world,
            landmarks: landmarks::all(),
            scenery: Vec::new(),
            woods: Woods::default(),
            grown: Vec::new(),
            quality: Quality::Medium,
            land_height: 0.0,
            has_horizon: false,
            has_motion: true,
            ghost: None,
            dashes: Vec::new(),
            air: Air::default(),
            other_car: None,
            others: Vec::new(),
            puffs: Vec::new(),
            marks: Vec::new(),
            mirror: None,
            monitors: None,
            head: None,
            eye: None,
            follow: None,
            feel: None,
            calm: None,
            fit: Fit::STANDARD,
            seat: Seat::STANDARD,
            footing: None,
            near: None,
            day: day::at(day::AFTERNOON, Weather::Dry),
            weather: Weather::Dry,
            time: 0.0,
            puddles: Vec::new(),
            pools: None,
        }
    }

    /// What to show in place of the endless plane with its cones. Without any, it shows that plane.
    pub fn set_scenery(&mut self, scenery: Vec<Placed>) {
        self.land_height = scenery::land_height(&scenery);
        self.has_horizon = scenery::has_horizon(&scenery);
        self.scenery = scenery;
    }

    /// The trees of the scenery.
    pub fn set_woods(&mut self, woods: Woods) {
        self.grown = woods.trees.iter().map(|tree| woods::Grown::of(&woods.kinds, tree)).collect();
        self.woods = woods;
    }

    /// The time of day from now on, from 0 to 24, and the weather. It is a dry afternoon at first.
    pub fn set_sky(&mut self, hour: f64, weather: Weather) {
        self.day = day::at(hour, weather);
        self.weather = weather;
    }

    /// The water that stands on the scenery's road in this weather, from now on. There is none at first.
    pub fn set_puddles(&mut self, puddles: Vec<Puddle>) {
        self.puddles = puddles;
    }

    /// Of the lamps beside the track, whose image the caller gives to the graphics card. There are none at first.
    pub fn set_pools(&mut self, pools: Option<Pools>) {
        self.pools = pools;
    }

    /// Whether the cars' tail lamps are on.
    fn has_tail_lamps(&self) -> bool {
        self.day.shine > 0.5
    }

    /// How finely trees and the shadows of other cars are drawn, from now on. It is `Medium` at first.
    pub fn set_quality(&mut self, quality: Quality) {
        self.quality = quality;
    }

    /// Whether the driver's head gives way to the acceleration, and kerbs shake the chase camera. They do at first.
    pub fn set_motion(&mut self, has_motion: bool) {
        self.has_motion = has_motion;
    }

    /// The ghost is there until this is called again.
    pub fn set_ghost(&mut self, ghost: Option<Ghost>) {
        self.ghost = ghost;
    }

    /// What the picture shows of the air, until this is called again. No mirror shows it.
    pub fn set_air(&mut self, air: Air) {
        self.air = air;
    }

    /// The racing line on the road, from the furthest dash to the nearest, until this is called again. No mirror shows it.
    pub fn set_dashes(&mut self, dashes: Vec<Dash>) {
        self.dashes = dashes;
    }

    /// What the others look like, from now on. At first they look like the player's car.
    pub fn set_other_shapes(&mut self, shapes: CarShapes<Mesh>) {
        self.other_shapes = shapes;
    }

    /// Which car the others are, from now on. At first it is the player's.
    pub fn set_other_car(&mut self, car: CarInfo) {
        self.other_car = Some(car);
    }

    /// Those that are there until this is called again, in any order.
    pub fn set_others(&mut self, others: impl IntoIterator<Item = Other>) {
        self.others.clear();
        self.others.extend(others);
    }

    /// Smoke, dust and marks on the road, until this is called again.
    pub fn set_effects(&mut self, effects: &effects::Effects) {
        self.puffs.clear();
        self.puffs.extend(effects.puffs());
        self.marks.clear();
        self.marks.extend_from_slice(effects.marks());
    }

    /// From now on the pictures have a left and a right side for monitors beside the middle one. The size that `look` gets is
    /// the middle one's. From the cockpit and the bonnet they show what one would see through the monitors if they were windows.
    /// Each other camera keeps its angle in the middle, and the sides go on from there.
    pub fn set_monitors(&mut self, monitors: Option<Monitors>) {
        self.monitors = monitors;
    }

    /// Whoever wears a headset, from now on. The size that `look` gets has to be `PANE` then, and there are no sides. From the
    /// cockpit and the bonnet the world is around them, and any other camera is on a big screen.
    pub fn set_head(&mut self, head: Option<Head>) {
        self.head = head;
    }

    /// The seat and the pane of whoever wears a headset, from now on.
    pub fn set_fit(&mut self, fit: Fit) {
        self.fit = fit;
    }

    /// Where whoever looks at a monitor sits in the cockpit, from now on. A headset goes by its `Fit`.
    pub fn set_seat(&mut self, seat: Seat) {
        self.seat = seat;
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

    /// A camera that isn't fixed to the car, in place of the usual one. The pictures are taken by it until this is called
    /// again.
    pub fn set_shot(&mut self, shot: Option<Shot>) {
        self.shot = shot;
    }

    /// Whether the car itself is off the road, so that the camera looks at where it was.
    pub fn set_absent(&mut self, is_absent: bool) {
        self.is_absent = is_absent;
    }

    /// How far the driver's own steering wheel is turned, in rad and positive to the left, for the one in the car. `None`
    /// goes by the front wheels.
    pub fn set_rim(&mut self, rim: Option<f64>) {
        self.rim = rim.filter(|rim| rim.is_finite());
    }

    pub fn car(&self) -> &CarInfo {
        &self.car
    }

    /// Of the car itself, and of its ghost.
    pub fn set_livery(&mut self, livery: Livery) {
        self.livery = livery;
    }

    /// Whether the display in the car shines, which it does for the driver's eyes if the car has one. It goes by the camera
    /// that is set now.
    pub fn has_display(&self) -> bool {
        self.shot.is_none() && self.angle == Angle::Cockpit && !self.is_absent && self.shapes.places.display.is_some()
    }

    /// What the display in the car shows until this is called again, for a glass of this width and height in mm. On another
    /// one it is as large as fits. Without `has_display`, none are drawn.
    pub fn set_dash(&mut self, signs: Vec<Sign>, glass: [f64; 2]) {
        (self.signs, self.glass) = (signs, glass);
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
        let before = if previous.epoch == latest.epoch { previous.tick.min(latest.tick) } else { latest.tick };
        self.time = (latest.tick as f64 - (latest.tick - before) as f64 * (1.0 - clamp(share, 0.0, 1.0))) * DT;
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

        let shot = self.shot.as_ref().filter(|_| self.tripod.is_none());
        let other = shot.and_then(|shot| shot.other()).and_then(|index| self.others.get(index));
        let other = other.map(|other| pose_between(&other.previous, &other.latest, share).body.position);
        let worn = self.head.filter(|_| self.is_real());
        self.calm = worn.map(|_| {
            let places = &self.shapes.places;
            let seat = places.eye + vec3(self.fit.forward, 0.0, self.fit.up);
            let place = if self.angle == Angle::Bonnet { places.bonnet_camera } else { seat };
            // Without one before, the seat is where the car has it.
            let before = if self.fit.sway == Sway::Car { &None } else { &self.calm };
            headset::advance(before, latest.epoch, place, &pose.body, seconds)
        });
        let eyes = match (worn, &self.calm) {
            (Some(head), Some(calm)) => {
                let (place, turn) = calm.seat(&pose.body);
                let turn = if self.fit.sway == Sway::Level { headset::levelled(turn) } else { turn };
                Some(Eyes::new(&head, (place, turn)))
            }
            _ => None,
        };
        let eye = match (&self.tripod, shot, self.angle) {
            _ if let Some(eyes) = &eyes => eyes.middle,
            (Some(tripod), _, _) => camera::standing(tripod, &pose.body, &site),
            (None, Some(shot), _) => shot::eye(shot, &pose.body, other, &follow, &site),
            (None, None, Angle::Chase) => camera::chase(&pose.body, &follow, &feel, &site),
            (None, None, Angle::Cockpit) => camera::cockpit(&self.shapes.places, &pose.body, &feel, &site, &self.seat),
            (None, None, Angle::Bonnet) => camera::bonnet(&self.shapes.places, &pose.body, &site),
            (None, None, Angle::Top) => camera::top(&pose.body, &follow, &site),
        };
        self.eye = Some(eye.position);
        let has_scenery = !self.scenery.is_empty();
        // The finest shadows reach both cars of a fight, if they are close enough.
        let middle = other.map(|other| (pose.body.position + other) * 0.5);
        let middle = middle.filter(|middle| (*middle - pose.body.position).length() < Shadows::BOTH);
        let around = middle.unwrap_or(pose.body.position);
        let foot = vec3(around.x, around.y, below.point.z);
        let cabin = self.is_inside().then_some((&pose.body, self.shapes.places.eye));
        let is_far = shot.is_some_and(|shot| shot.is_far(&eye, pose.body.position));
        let mirror = self.mirror.filter(|_| has_scenery);
        // A head turns too fast for the shadow maps to go with it.
        let ahead = eyes.map_or(eye.forward, |_| pose.body.orientation.rotate(FORWARD));
        let mut shadows = Shadows::new(&self.day, foot, eye.position, ahead, is_far, mirror.is_some() || eyes.is_some(), cabin);
        let views = match &self.monitors {
            _ if let Some(eyes) = &eyes => Views::worn(eyes),
            Some(monitors) if self.head.is_none() => Views::three(eye, monitors, self.is_real(), size),
            _ if self.tripod.is_none() && shot.is_none() && self.angle == Angle::Cockpit => Views::one(eye, camera::cockpit_lens(eye.field, size)),
            _ => Views::one(eye, camera::lens(eye.field, size)),
        };
        shadows.look(views.onlookers());
        if let Some(place) = mirror {
            shadows.look([(camera::backward(&self.shapes.places, &pose.body, &site), camera::mirror_lens((place[2], place[3])), 0.0)]);
        }
        let (middle, half) = body::underside_of(&self.car);
        let (orientation, underside) = (pose.body.orientation, middle);
        let middle = pose.body.position - eye.position + orientation.rotate(middle);
        let others = others::standing(&self.others, share, &views, Some(&shadows), self.day.lamps > 0.0);
        let own = Underside { middle, orientation, half, strength: self.strength(), lamps: self.strength() };
        let undersides = others::undersides(own, &self.car, &others, self.quality, eye.position);
        let light = light::light(&self.day, &self.puddles, self.pools.as_ref(), eye.position, &shadows, &undersides, self.is_inside());
        let rain = if self.is_raining() { rain::on_glass(&self.shapes.places, underside, pose.body.velocity, self.time) } else { [-rain::clock(self.time), 0.0, 0.0, 0.0] };
        let light = Light { rain, ..light };
        let (mirror, mirror_draws) = match mirror {
            Some(place) => mirror::reflection(self, place, &pose.body, share, &site, &shadows),
            None => (Mirror::NONE, Vec::new()),
        };
        let bodies: Vec<_> = self.others.iter().filter(|other| other.solid >= 1.0).map(|other| pose_between(&other.previous, &other.latest, share).body).collect();
        let cars = air::Cars { own: &self.car, other: self.other_car.as_ref().unwrap_or(&self.car) };
        let dark = air::darkness(&self.day);
        let stripes = air::stripes(self.world.dash, &self.air, cars, &bodies, &eye, dark, road);
        let air_lines = air::lines(&self.air, cars, &bodies, &eye, views.lens.pixels, latest.tick as f64 * DT, dark, road);
        let mut draws = self.draws(pose, latest, &others, &views, &shadows, stripes);
        let (sides, side_draws) = views.shared_out(&mut draws);
        let pixels = views.lens.pixels;
        let camera = camera::camera(&eye, &views.lens, light);
        let is_on_screen = self.head.is_some() && eyes.is_none();
        Picture {
            camera: Camera { clear_colour: if is_on_screen { DARK } else { camera.clear_colour }, ..camera },
            draws,
            lines: if has_scenery { air_lines } else { ground::grid(&eye, pixels, views.are_several(), pose.body.velocity) },
            mirror,
            mirror_draws,
            sides,
            side_draws,
            headset: match (&eyes, &self.head) {
                (Some(eyes), _) => eyes.headset(&self.fit),
                (None, Some(_)) => screen_of(PANE),
                (None, None) => Headset::NONE,
            },
        }
    }

    /// Whether the camera goes with the car and looks ahead, so that a mirror tells something new.
    pub fn is_on_car(&self) -> bool {
        self.tripod.is_none() && self.shot.is_none() && self.angle != Angle::Top
    }

    fn is_raining(&self) -> bool {
        self.weather == Weather::Rain && !self.scenery.is_empty()
    }

    /// Of the dark place below the car itself.
    fn strength(&self) -> f64 {
        if self.is_absent { 0.0 } else { 1.0 }
    }

    /// Whether one looks through the driver's eyes.
    fn is_inside(&self) -> bool {
        self.tripod.is_none() && self.shot.is_none() && self.angle == Angle::Cockpit
    }

    /// Whether the measures of the monitors count, since one sees what somebody in the car would.
    fn is_real(&self) -> bool {
        self.tripod.is_none() && self.shot.is_none() && matches!(self.angle, Angle::Cockpit | Angle::Bonnet)
    }

    /// With the marks of `views`.
    fn draws(
        &self,
        pose: &Pose,
        latest: &Snapshot,
        others: &[Standing],
        views: &Views,
        shadows: &Shadows,
        stripes: Vec<Draw>,
    ) -> Vec<Draw> {
        let eye = &views.eye;
        let mut draws = Vec::new();
        if self.scenery.is_empty() {
            // It goes with the camera. Only the lines and landmarks on it stand still.
            draws.push(Draw::new(self.world.ground, place::matrix(&still(vec3(0.0, 0.0, -eye.position.z))), WHITE));
        }
        // From their own eyes, only the driver's shadow shows.
        let flags = shadows.of_player();
        let driver = if self.is_inside() { flags | NOWHERE } else { flags };
        let look = Look { flags, small: flags, driver, tint: WHITE, livery: self.livery, is_far: false, rim: self.rim, has_tail_lamps: self.has_tail_lamps() };
        if !self.is_absent {
            car::draws(&mut draws, &self.shapes, &[Drawn { pose, latest, look }], eye.position);
        }
        if let (true, Some(display)) = (self.has_display(), &self.shapes.places.display) {
            dash::draws(&mut draws, display, &self.signs, self.glass, pose, eye.position);
        }
        others::draws(&mut draws, &self.other_shapes, others, self.quality, self.has_tail_lamps(), eye.position);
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
            self.scenery_draws(&mut draws, views, Some(shadows));
        }
        // Before the line, whose dashes would hide them even where they have almost faded.
        traces::marks(&mut draws, &self.marks, self.world.mark, views);
        // The backend draws ghosts in a row as one, of which only the nearest shows. With the sky between them, one sees the
        // line through a ghost car.
        dashes::draws(&mut draws, self.world.dash, &self.dashes, eye.position);
        draws.extend(stripes);
        self.far_draws(&mut draws, eye.position);
        self.see_through_draws(&mut draws, pose, others, views);
        draws
    }

    /// The scenery with its trees, in the order in which each part hides much of the next.
    fn scenery_draws(&self, draws: &mut Vec<Draw>, views: &Views, shadows: Option<&Shadows>) {
        let mut shown = scenery::shown(&self.scenery, [self.quality == Quality::Photo && self.woods.has_kits, self.day.shine > 0.0], self.quality, views, shadows);
        draws.append(&mut shown.upright);
        woods::draws(draws, &self.woods, &self.grown, self.quality, views, shadows);
        draws.append(&mut shown.ground);
        draws.append(&mut shown.see_through);
    }

    /// The land and the sky. They come last of what is solid, since most of them is behind something.
    fn far_draws(&self, draws: &mut Vec<Draw>, eye: Vec3) {
        if !self.scenery.is_empty() && !self.has_horizon {
            let land = still(vec3(0.0, 0.0, self.land_height - eye.z));
            draws.push(Draw::new(self.world.land, place::matrix(&land), WHITE));
        }
        draws.push(Draw::new(self.world.sky, place::matrix(&still(math::ZERO)), WHITE));
    }

    /// The ghost, the windscreens and whoever one sees through. The nearer one has to come last.
    fn see_through_draws(&self, draws: &mut Vec<Draw>, pose: &Pose, others: &[Standing], views: &Views) {
        let eye = views.eye.position;
        let mut puffs = traces::puffs(&self.puffs, self.world.puff, views);
        if self.weather.is_wet() {
            let own = (!self.is_absent).then(|| rain::lamp(self.world.puff, &pose.body, self.shapes.places.rain_light, 0, eye));
            puffs.extend(own.flatten());
            others::rain_lamps(&mut puffs, self.world.puff, self.other_shapes.places.rain_light, others, eye);
            puffs.sort_by(|a, b| b.0.total_cmp(&a.0));
        }
        // The ghost and the car's own glass, each with its distance.
        let mut pieces = Vec::with_capacity(2);
        if let Some(Ghost { car, solid }) = &self.ghost {
            if *solid > 0.0 {
                let place = pose_between(car, car, 1.0);
                let tint = [1.0, 1.0, 1.0, clamp(*solid, 0.0, 1.0) as f32];
                let look = Look { flags: Draw::GHOST, small: Draw::GHOST, driver: Draw::GHOST, tint, livery: self.livery, is_far: false, rim: None, has_tail_lamps: self.has_tail_lamps() };
                let mut ghost = Vec::new();
                car::draws(&mut ghost, &self.shapes, &[Drawn { pose: &place, latest: car, look }], eye);
                pieces.push(((place.body.position - eye).length(), ghost, false));
            }
        }
        let mut glass = Vec::new();
        if !self.is_absent {
            car::glass(&mut glass, &self.shapes, pose, 0, eye);
        }
        pieces.push(((pose.body.position - eye).length(), glass, true));
        pieces.sort_by(|(a, ..), (b, ..)| b.total_cmp(a));
        // The others go from the furthest to the nearest, too.
        let mut rest = others;
        for (distance, mut piece, is_own) in pieces {
            let count = rest.iter().position(|other| other.distance < distance).unwrap_or(rest.len());
            others::see_through_draws(draws, &self.other_shapes, &rest[..count], self.has_tail_lamps(), eye, &mut puffs);
            traces::beyond(&mut puffs, distance, draws);
            if is_own && self.is_raining() {
                let stands = self.tripod.is_none() && matches!(self.shot, Some(Shot::Still { .. } | Shot::Beside { .. }));
                let velocity = if stands { math::ZERO } else { pose.body.velocity };
                // It falls outside of the car's own windows.
                rain::draws(draws, self.world.rain, &views.lens, velocity, self.time);
            }
            draws.append(&mut piece);
            rest = &rest[count..];
        }
        others::see_through_draws(draws, &self.other_shapes, rest, self.has_tail_lamps(), eye, &mut puffs);
        traces::beyond(&mut puffs, 0.0, draws);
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
