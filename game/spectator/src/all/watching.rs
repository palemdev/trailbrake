//! Watching a race: whose car, from which camera, and the keys and buttons for both.
//!
//! It goes by a `Moment`, so a race on a server is watched like one of the computer's drivers. The picture, its display and
//! the sound then get the car that is watched in place of the session's.

use crate::cameras::Fixed;
use caption::{Choice, GRAPHICS};
use math::{clamp, vec3, Vec3, UP, ZERO};
use moment::{Car, Moment, Watched};
use session::{OtherCar, NOBODY};
use std::f64::consts::PI;
use tb_types::{Event, LapTimes, Snapshot};
use scenery::{post_for, Post};
use view::Shot;

/// Where somebody watches from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Camera {
    /// Beside the track.
    Beside,
    /// Two cars, from behind them, from ahead of them and from beside the track.
    BehindTwo,
    AheadOfTwo,
    BesideTwo,
    Air,
    Fixed,
    /// These four are on the car, by their number in the settings.
    Aboard(usize),
    Free,
}

/// In the order in which one goes through them.
pub const CAMERAS: [Camera; 11] = [
    Camera::Beside,
    Camera::BehindTwo,
    Camera::AheadOfTwo,
    Camera::BesideTwo,
    Camera::Air,
    Camera::Fixed,
    Camera::Aboard(0),
    Camera::Aboard(1),
    Camera::Aboard(2),
    Camera::Aboard(3),
    Camera::Free,
];

impl Camera {
    pub fn name(self) -> &'static str {
        match self {
            Camera::Beside => "beside the track",
            Camera::BehindTwo => "two cars from behind",
            Camera::AheadOfTwo => "two cars from ahead",
            Camera::BesideTwo => "two cars from beside the track",
            Camera::Air => "helicopter",
            Camera::Fixed => "fixed",
            Camera::Aboard(0) => "behind the car",
            Camera::Aboard(1) => "in the cockpit",
            Camera::Aboard(2) => "on the bonnet",
            Camera::Aboard(_) => "from above",
            Camera::Free => "free",
        }
    }

    fn shows_two(self) -> bool {
        matches!(self, Camera::BehindTwo | Camera::AheadOfTwo | Camera::BesideTwo)
    }
}

/// SDL's numbers.
const KEY_A: u32 = 4;
const KEY_B: u32 = 5;
const KEY_D: u32 = 7;
const KEY_E: u32 = 8;
const KEY_F: u32 = 9;
const KEY_G: u32 = 10;
const KEY_H: u32 = 11;
const KEY_I: u32 = 12;
const KEY_N: u32 = 17;
const KEY_O: u32 = 18;
const KEY_Q: u32 = 20;
const KEY_S: u32 = 22;
const KEY_V: u32 = 25;
const KEY_W: u32 = 26;
/// F1 to F8, one for each graphic.
const GRAPHIC_KEYS: std::ops::RangeInclusive<u32> = 58..=65;
/// 1 to 9 and 0.
const DIGITS: std::ops::RangeInclusive<u32> = 30..=39;
const RIGHT_ARROW: u32 = 79;
const LEFT_ARROW: u32 = 80;
const LEFT_SHIFT: u32 = 225;
/// The sticks pressed in, and the D-pad.
const LEFT_STICK: u32 = 7;
const RIGHT_STICK: u32 = 8;
const PAD_UP: u32 = 11;
const PAD_DOWN: u32 = 12;
const PAD_LEFT: u32 = 13;
const PAD_RIGHT: u32 = 14;
/// Those that move the free camera: backwards and forwards, to the right and left, up and down.
const WAYS: [(u32, u32); 3] = [(KEY_W, KEY_S), (KEY_A, KEY_D), (KEY_E, KEY_Q)];

/// The letters of the cameras, in the order in which the player is told of them.
const LETTERS: [(u32, &str); 6] = [
    (KEY_B, "beside"),
    (KEY_V, "two cars"),
    (KEY_H, "helicopter"),
    (KEY_F, "fixed"),
    (KEY_O, "on board"),
    (KEY_N, "free"),
];

/// All that the corner names.
pub const KEYS: [u32; 14] =
    [KEY_B, KEY_V, KEY_H, KEY_F, KEY_O, KEY_N, KEY_G, KEY_I, KEY_W, KEY_A, KEY_S, KEY_D, KEY_Q, KEY_E];

/// What of the display is in the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extent {
    All,
    /// Without what only the one at the keys has to know.
    ForViewers,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Wish {
    /// The next car of the order, or the one before it.
    NextCar { is_ahead: bool },
    Place(usize),
}

/// How fast the helicopter goes round the car, in rad/s.
const TURNING: f64 = 0.05;

pub struct Watching {
    watched: Watched,
    camera: Camera,
    extent: Extent,
    /// Those that viewers see.
    pub graphics: Choice,
    wishes: Vec<Wish>,
    free: Free,
    /// Of the helicopter, in rad.
    bearing: f64,
    /// Whose car the last picture had, in which of its epochs, and the epoch for whoever looks at it: another car is
    /// another epoch too, so that no camera swings over from one to the other.
    seen: Option<(usize, u64)>,
    epoch: u64,
}

/// What there is to show.
pub struct Sight {
    /// `NOBODY` while no car is there.
    pub number: usize,
    pub previous: Snapshot,
    pub latest: Snapshot,
    pub laps: Option<LapTimes>,
    /// Without it, the camera is on the car, at `angle`.
    pub shot: Option<Shot>,
    pub angle: usize,
    /// The number of the car that this one fights with.
    pub rival: Option<usize>,
    /// The car isn't on the road, and the picture shows where it was.
    pub is_missing: bool,
    /// All cars but this one.
    pub others: Vec<OtherCar>,
}

/// Where cameras stand.
#[derive(Clone, Copy)]
pub struct Places<'a> {
    pub posts: &'a [Post],
    pub fixed: &'a [Fixed],
    /// Of the last picture.
    pub eye: Option<Vec3>,
}

impl Watching {
    pub fn new() -> Watching {
        Watching {
            watched: Watched::new(),
            camera: Camera::Beside,
            extent: Extent::All,
            graphics: Choice::ALL,
            wishes: Vec::new(),
            free: Free::new(),
            bearing: 0.0,
            seen: None,
            epoch: 0,
        }
    }

    /// Another race begins, or the player's own car is back. The camera stays.
    pub fn forget_cars(&mut self) {
        self.watched = Watched::new();
        self.wishes.clear();
        self.seen = None;
        self.free.let_go();
    }

    pub fn extent(&self) -> Extent {
        self.extent
    }

    pub fn is_free(&self) -> bool {
        self.camera == Camera::Free
    }

    pub fn turn_to(&mut self, camera: Camera) {
        if camera == Camera::Free && !self.is_free() {
            self.free.is_new = true;
        }
        self.camera = camera;
    }

    pub fn next_camera(&mut self) {
        self.go_through(&CAMERAS, 1);
    }

    pub fn next_car(&mut self) {
        self.wishes.push(Wish::NextCar { is_ahead: false });
    }

    /// `by` places on from the present one of these cameras, or to the first one.
    fn go_through(&mut self, cameras: &[Camera], by: usize) {
        let now = cameras.iter().position(|camera| *camera == self.camera);
        self.turn_to(cameras[now.map_or(0, |now| (now + by) % cameras.len())]);
    }

    /// True if the event has done its work. `is_open` if a page is: then nothing begins here, and what is held only ends.
    pub fn handle(&mut self, event: &Event, is_open: bool) -> bool {
        self.free.watch(event, is_open);
        if is_open {
            return false;
        }
        match *event {
            Event::Key { scancode, down: true } => self.press_key(scancode),
            Event::PadButton { button, down: true, .. } => self.press_button(button),
            Event::MouseMove { .. } | Event::MouseWheel { .. } => self.is_free(),
            _ => false,
        }
    }

    fn press_key(&mut self, scancode: u32) -> bool {
        match scancode {
            KEY_B => self.turn_to(Camera::Beside),
            KEY_V => self.go_through(&CAMERAS[1..4], 1),
            KEY_H => self.turn_to(Camera::Air),
            KEY_F => self.turn_to(Camera::Fixed),
            KEY_O => self.go_through(&CAMERAS[6..10], 1),
            KEY_N => self.turn_to(Camera::Free),
            KEY_I => self.next_extent(),
            KEY_G => self.graphics.switch_gaps(),
            LEFT_ARROW => self.wishes.push(Wish::NextCar { is_ahead: true }),
            RIGHT_ARROW => self.next_car(),
            _ if GRAPHIC_KEYS.contains(&scancode) => self.graphics.switch(GRAPHICS[(scancode - GRAPHIC_KEYS.start()) as usize]),
            _ if DIGITS.contains(&scancode) => self.wishes.push(Wish::Place((scancode - DIGITS.start()) as usize)),
            _ => return self.is_free() && WAYS.iter().any(|(one, other)| [*one, *other].contains(&scancode)),
        }
        true
    }

    fn press_button(&mut self, button: u32) -> bool {
        match button {
            PAD_LEFT => self.wishes.push(Wish::NextCar { is_ahead: true }),
            PAD_RIGHT => self.next_car(),
            PAD_UP => self.go_through(&CAMERAS, CAMERAS.len() - 1),
            PAD_DOWN => self.next_camera(),
            LEFT_STICK => self.turn_to(Camera::Free),
            RIGHT_STICK => self.next_extent(),
            _ => return false,
        }
        true
    }

    fn next_extent(&mut self) {
        self.extent = match self.extent {
            Extent::All => Extent::ForViewers,
            Extent::ForViewers => Extent::Nothing,
            Extent::Nothing => Extent::All,
        };
    }

    /// Once a frame. `seconds` have passed for the cars since the last one. `None` before there is any car.
    pub fn look(&mut self, moment: &Moment, places: &Places, seconds: f64) -> Option<Sight> {
        self.watched.look(moment, self.camera.shows_two(), seconds);
        for wish in std::mem::take(&mut self.wishes) {
            match wish {
                Wish::NextCar { is_ahead } => self.watched.choose_next(moment, is_ahead),
                Wish::Place(place) => self.watched.choose_place(moment, place),
            };
        }
        self.bearing = (self.bearing + TURNING * seconds) % (2.0 * PI);
        let car = *self.watched.car()?;
        self.see(car.number, &car.latest);
        let others: Vec<OtherCar> = moment.cars.iter().filter(|other| other.number != car.number).map(other_car).collect();
        // It doesn't drive from where it was to where it was put.
        let from = if car.previous.epoch == car.latest.epoch { car.previous } else { car.latest };
        let rival = self.watched.rival().and_then(|rival| others.iter().position(|other| other.number == rival));
        Some(Sight {
            number: car.number,
            shot: self.shot(&car, moment.share, rival, places, seconds),
            angle: if let Camera::Aboard(angle) = self.camera { angle } else { 0 },
            previous: Snapshot { epoch: self.epoch, ..from },
            latest: Snapshot { epoch: self.epoch, ..car.latest },
            laps: car.laps,
            rival: self.watched.rival(),
            is_missing: self.watched.is_missing(),
            others,
        })
    }

    fn see(&mut self, number: usize, latest: &Snapshot) {
        if self.seen != Some((number, latest.epoch)) {
            self.seen = Some((number, latest.epoch));
            self.epoch += 1;
        }
    }

    /// While nobody is on the road: the place where `standing` stands, which itself isn't in the picture.
    pub fn wait(&mut self, standing: &Snapshot, places: &Places, seconds: f64) -> Sight {
        self.see(NOBODY, standing);
        self.wishes.clear();
        self.bearing = (self.bearing + TURNING * seconds) % (2.0 * PI);
        let standing = Snapshot { epoch: self.epoch, ..*standing };
        let car = Car { number: NOBODY, previous: standing, latest: standing, solid: 0.0, laps: None };
        Sight {
            number: NOBODY,
            previous: standing,
            latest: standing,
            laps: None,
            shot: self.shot(&car, 1.0, None, places, seconds),
            angle: if let Camera::Aboard(angle) = self.camera { angle } else { 0 },
            rival: None,
            is_missing: true,
            others: Vec::new(),
        }
    }

    fn shot(&mut self, car: &Car, share: f64, rival: Option<usize>, places: &Places, seconds: f64) -> Option<Shot> {
        // A lap's last tick is already at the beginning of the next one.
        let distance = car.previous.place.or(car.latest.place).map(|place| place.distance);
        let post = distance.and_then(|distance| post_for(places.posts, distance));
        let beside = |other: Option<usize>| match post {
            Some(post) => Shot::Beside { eye: post.eye, other },
            // Without a track there is nothing beside it.
            None => Shot::Air { bearing: self.bearing, other },
        };
        match (self.camera, rival) {
            (Camera::Aboard(_), _) => None,
            (Camera::BehindTwo, Some(other)) => Some(Shot::Fight { other, is_ahead: false }),
            (Camera::AheadOfTwo, Some(other)) => Some(Shot::Fight { other, is_ahead: true }),
            (Camera::BesideTwo, other) => Some(beside(other)),
            (Camera::Air, _) => Some(Shot::Air { bearing: self.bearing, other: None }),
            (Camera::Fixed, _) => {
                let fixed = distance.and_then(|distance| places.fixed.iter().find(|fixed| fixed.is_for(distance)));
                Some(fixed.map_or(beside(None), Fixed::shot))
            }
            (Camera::Free, _) => Some(self.free.shot(car.place(share), places.eye, seconds)),
            // Whoever is alone has no fight.
            (Camera::Beside | Camera::BehindTwo | Camera::AheadOfTwo, _) => Some(beside(None)),
        }
    }

    /// What only the one at the keys has to know: whose car it is, from where, and how to change that. `letter` is what the
    /// keyboard calls a key.
    pub fn corner(&self, name: &str, is_pad: bool, letter: impl Fn(u32) -> String) -> Vec<String> {
        if self.extent != Extent::All {
            return Vec::new();
        }
        let alone = if self.camera.shows_two() && self.watched.rival().is_none() { ", but nobody is near" } else { "" };
        let mut lines = vec![format!("{name}: {}{alone}", self.camera.name())];
        if is_pad {
            lines.push(String::from("D-pad: car and camera. Left stick pressed: free camera. Right stick pressed: display. Graphics: in the pause"));
        } else {
            let cameras: Vec<String> = LETTERS.iter().map(|(key, what)| format!("{} {what}", letter(*key))).collect();
            let (gaps, extent) = (letter(KEY_G), letter(KEY_I));
            lines.push(format!("Arrows or 1 to 0: car. {}. F1 to F8 graphics, {gaps} gaps, {extent} display", cameras.join(", ")));
        }
        if self.is_free() {
            lines.push(if is_pad {
                String::from("Sticks and triggers: fly. Left shoulder: faster")
            } else {
                let keys = [KEY_W, KEY_A, KEY_S, KEY_D, KEY_Q, KEY_E].map(&letter).join(", ");
                format!("{keys} and the mouse: fly. Shift: faster. Mouse wheel: zoom")
            });
        }
        lines
    }
}

fn other_car(car: &Car) -> OtherCar {
    let Car { number, previous, latest, solid, laps } = *car;
    OtherCar { number, previous, latest, solid, laps, details: None }
}

/// The free camera's speed in m/s, and that with Shift.
const SPEED: f64 = 14.0;
const FAST: f64 = 60.0;
/// How soon it is as fast as it is to be, in 1/s.
const RATE: f64 = 5.0;
/// Of the look: by a pixel of the mouse in rad, and by a stick in rad/s.
const PIXEL: f64 = 0.0018;
const STICK: f64 = 1.6;
/// What a stick does without anybody touching it.
const DEAD: f64 = 0.12;
/// It never looks straight up or down, which is this many rad.
const STEEPEST: f64 = 1.45;
/// Its field in degrees, and what one step of the mouse wheel changes of it.
const FIELDS: (f64, f64) = (8.0, 80.0);
const FIELD: f64 = 55.0;
const ZOOM: f64 = 1.12;
/// It stays this near to the world's origin in m, in each direction.
const FURTHEST: f64 = 10_000.0;
/// SDL's number of the left shoulder.
const LEFT_SHOULDER: u32 = 9;

/// A camera that somebody flies.
struct Free {
    /// It begins where the last picture was taken.
    is_new: bool,
    position: Vec3,
    velocity: Vec3,
    /// To the left from the world's x, and up, in rad, and how fast they change with the sticks.
    yaw: f64,
    pitch: f64,
    turning: [f64; 2],
    field: f64,
    /// Since the last picture, in pixels.
    mouse: [f64; 2],
    held: Vec<u32>,
    is_fast: bool,
    /// Of the last gamepad that moved, by SDL's numbers.
    axes: [f64; 6],
}

impl Free {
    fn new() -> Free {
        Free {
            is_new: true,
            position: ZERO,
            velocity: ZERO,
            yaw: 0.0,
            pitch: 0.0,
            turning: [0.0; 2],
            field: FIELD,
            mouse: [0.0; 2],
            held: Vec::new(),
            is_fast: false,
            axes: [0.0; 6],
        }
    }

    fn let_go(&mut self) {
        self.held.clear();
        self.is_fast = false;
        self.axes = [0.0; 6];
        self.mouse = [0.0; 2];
    }

    /// What is held, also while another camera has the picture.
    fn watch(&mut self, event: &Event, is_open: bool) {
        match *event {
            Event::Key { scancode, down: false } => self.held.retain(|key| *key != scancode),
            Event::Focus(false) | Event::PadRemoved(_) => self.let_go(),
            Event::PadButton { button: LEFT_SHOULDER, down, .. } => self.is_fast = down && !is_open,
            _ if is_open => self.let_go(),
            Event::Key { scancode, down: true } if !self.held.contains(&scancode) => self.held.push(scancode),
            Event::MouseMove { x, y, .. } => {
                self.mouse[0] += x as f64;
                self.mouse[1] += y as f64;
            }
            Event::MouseWheel { y, .. } => {
                self.field = clamp(self.field * ZOOM.powf(-clamp(y as f64, -10.0, 10.0)), FIELDS.0, FIELDS.1);
            }
            Event::PadAxis { axis, value, .. } => {
                if let Some(place) = self.axes.get_mut(axis as usize) {
                    let value = value as f64;
                    *place = if value.abs() > DEAD { (value - DEAD.copysign(value)) / (1.0 - DEAD) } else { 0.0 };
                }
            }
            _ => {}
        }
    }

    fn direction(&self) -> Vec3 {
        let level = self.pitch.cos();
        vec3(level * self.yaw.cos(), level * self.yaw.sin(), self.pitch.sin())
    }

    /// `eye` is where the last picture was taken.
    fn shot(&mut self, car: Vec3, eye: Option<Vec3>, seconds: f64) -> Shot {
        let mouse = std::mem::take(&mut self.mouse);
        if std::mem::take(&mut self.is_new) {
            // From on board, it steps back from the car.
            let from = eye.unwrap_or(car + UP * 3.0);
            self.position = if (from - car).length() < 3.0 { car + vec3(-7.0, 0.0, 3.0) } else { from };
            let way = (car - self.position).normalized_or(vec3(1.0, 0.0, 0.0));
            (self.yaw, self.pitch) = (way.y.atan2(way.x), clamp(way.z.asin(), -STEEPEST, STEEPEST));
            (self.velocity, self.turning, self.field) = (ZERO, [0.0; 2], FIELD);
        } else if let Some(eye) = eye {
            // The ground has stopped it.
            self.position.z = self.position.z.max(eye.z);
        }
        let seconds = clamp(seconds, 0.0, 0.1);
        let soon = 1.0 - (-RATE * seconds).exp();
        let by_keys = |(one, other): (u32, u32)| {
            (self.held.contains(&one) as i32 - self.held.contains(&other) as i32) as f64
        };
        let [ahead, left, up] = WAYS.map(by_keys);
        let [stick_x, stick_y, look_x, look_y, sinking, rising] = self.axes;

        for (turning, wanted) in self.turning.iter_mut().zip([-look_x, -look_y]) {
            *turning += (wanted * STICK * self.field / FIELD - *turning) * soon;
        }
        // A long lens turns more slowly.
        let pixel = PIXEL * self.field / FIELD;
        self.yaw = math::wrap_half(self.yaw - mouse[0] * pixel + self.turning[0] * seconds);
        self.pitch = clamp(self.pitch - mouse[1] * pixel + self.turning[1] * seconds, -STEEPEST, STEEPEST);

        let forward = self.direction();
        let side = vec3(-self.yaw.sin(), self.yaw.cos(), 0.0);
        let is_fast = self.is_fast || self.held.contains(&LEFT_SHIFT);
        let way = forward * (ahead - stick_y) + side * (left - stick_x) + UP * (up + rising - sinking);
        let way = if way.length() > 1.0 { way.normalized_or(ZERO) } else { way };
        self.velocity += (way * if is_fast { FAST } else { SPEED } - self.velocity) * soon;
        let place = self.position + self.velocity * seconds;
        let near = |x: f64| clamp(x, -FURTHEST, FURTHEST);
        self.position = vec3(near(place.x), near(place.y), near(place.z));
        Shot::Still { eye: self.position, target: self.position + forward * 10.0, field: self.field }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use view::in_window;
    use math::{Quat};
    use tb_types::{AidsReport, Body, CarInfo, ControlInput, Mesh, PadId, Ribs, Road, Segment, SurfaceKind, Wheel};
    use track::Track;
    use view::{CarShapes, Viewer, World};

    const FRAME: f64 = 1.0 / 60.0;
    const SIZE: (u32, u32) = (1920, 1080);

    fn at(position: Vec3, heading: f64) -> Snapshot {
        let orientation = Quat::about(UP, heading);
        let wheel = |x: f64, y: f64| Wheel {
            centre: vec3(x, y, -0.2),
            steer: 0.0,
            lean: 0.0,
            spin: 0.0,
            angle: 0.0,
            load: 2500.0,
            slip_ratio: 0.0,
            slip_tangent: 0.0,
            grip_used: 0.0,
            tread_temperature: 50.0,
            wear: 0.0,
            condition: 1.0,
            surface: SurfaceKind::Asphalt,
            ribs: Ribs::NONE,
            bumps: 0.0,
        };
        Snapshot {
            tick: 0,
            epoch: 1,
            fault: None,
            body: Body { position, velocity: orientation.rotate(vec3(40.0, 0.0, 0.0)), orientation, angular_velocity: ZERO },
            acceleration: ZERO,
            wheels: [wheel(1.2, 0.75), wheel(1.2, -0.75), wheel(-1.2, 0.75), wheel(-1.2, -0.75)],
            engine_speed: 100.0,
            engine_torque: 0.0,
            is_stalled: false,
            gear: 1,
            next_gear: 1,
            control: ControlInput::NONE,
            aids: AidsReport::NONE,
            rack_force: 0.0,
            place: None,
            last_blow: None,
            wall_speed: 0.0,
        }
    }

    fn car(number: usize, snapshot: Snapshot) -> Car {
        Car { number, previous: snapshot, latest: snapshot, solid: 1.0, laps: None }
    }

    /// Three cars, 10 m from one to the next, with the last number in front.
    fn three() -> Moment {
        let cars = (0..3).map(|number| car(number, at(vec3(10.0 * number as f64, 0.0, 0.5), 0.0))).collect();
        Moment { cars, order: vec![2, 1, 0], share: 1.0 }
    }

    const NOWHERE: Places<'static> = Places { posts: &[], fixed: &[], eye: None };

    fn press(watching: &mut Watching, scancode: u32) -> bool {
        let is_taken = watching.handle(&Event::Key { scancode, down: true }, false);
        watching.handle(&Event::Key { scancode, down: false }, false);
        is_taken
    }

    fn number(watching: &mut Watching, moment: &Moment) -> usize {
        watching.look(moment, &NOWHERE, FRAME).unwrap().number
    }

    #[test]
    fn every_camera_has_a_key_and_a_place_in_the_row() {
        let mut watching = Watching::new();
        let mut seen = vec![watching.camera];
        for (key, times) in [(KEY_B, 1), (KEY_V, 3), (KEY_H, 1), (KEY_F, 1), (KEY_O, 4), (KEY_N, 1)] {
            for _ in 0..times {
                assert!(press(&mut watching, key));
                seen.push(watching.camera);
            }
        }
        assert!(seen[1..] == CAMERAS, "{seen:?}");
        // After the last one, the row begins again.
        for camera in CAMERAS {
            watching.next_camera();
            assert!(watching.camera == camera);
        }
        watching.turn_to(Camera::Beside);
        let pad = |button| Event::PadButton { pad: PadId(1), button, down: true };
        assert!(watching.handle(&pad(PAD_UP), false) && watching.camera == Camera::Free);
        assert!(watching.handle(&pad(PAD_DOWN), false) && watching.camera == Camera::Beside);
        assert!(!press(&mut watching, KEY_W) && !press(&mut watching, 41), "they belong to others");
    }

    #[test]
    fn keys_choose_the_car() {
        let (mut watching, moment) = (Watching::new(), three());
        assert!(number(&mut watching, &moment) == 2, "at first the leader");
        for (key, expected) in [
            (RIGHT_ARROW, 1), (RIGHT_ARROW, 0), (RIGHT_ARROW, 2), (LEFT_ARROW, 0), (31, 1), (32, 0), (30, 2),
            // There is no ninth car.
            (38, 2),
        ] {
            assert!(press(&mut watching, key));
            assert!(number(&mut watching, &moment) == expected, "{key}");
        }
        // Behind a page, nothing happens.
        watching.handle(&Event::Key { scancode: RIGHT_ARROW, down: true }, true);
        assert!(number(&mut watching, &moment) == 2);
    }

    /// Whoever looks at the picture's car takes another epoch for another car, and springs to it.
    #[test]
    fn another_car_is_another_epoch_and_isnt_among_the_others() {
        let (mut watching, moment) = (Watching::new(), three());
        let first = watching.look(&moment, &NOWHERE, FRAME).unwrap();
        let again = watching.look(&moment, &NOWHERE, FRAME).unwrap();
        assert!(first.latest.epoch == again.latest.epoch);
        watching.next_car();
        let second = watching.look(&moment, &NOWHERE, FRAME).unwrap();
        assert!(second.latest.epoch != first.latest.epoch && second.previous.epoch == second.latest.epoch);
        for sight in [first, second] {
            assert!(sight.others.len() == 2 && sight.others.iter().all(|other| other.number != sight.number));
        }
    }

    /// Nobody is on a server but who broadcasts.
    #[test]
    fn without_a_car_the_picture_waits_and_every_camera_works() {
        let empty = Moment { cars: Vec::new(), order: Vec::new(), share: 1.0 };
        let standing = three().cars[0].latest;
        for camera in CAMERAS {
            let mut watching = Watching::new();
            watching.turn_to(camera);
            watching.next_car();
            assert!(watching.look(&empty, &NOWHERE, FRAME).is_none());
            let first = watching.wait(&standing, &NOWHERE, FRAME);
            let again = watching.wait(&standing, &NOWHERE, FRAME);
            assert!(again.number == NOBODY && again.is_missing && again.others.is_empty());
            assert!(first.latest.epoch == again.latest.epoch && again.latest.body.position == standing.body.position);
            assert!(again.shot.is_none() == matches!(camera, Camera::Aboard(_)));
            // Somebody comes, and goes again. No camera swings over.
            let there = watching.look(&three(), &NOWHERE, FRAME).unwrap();
            watching.forget_cars();
            let after = watching.wait(&standing, &NOWHERE, FRAME);
            assert!(there.number == 2 && there.latest.epoch != again.latest.epoch && after.latest.epoch != there.latest.epoch);
        }
    }

    #[test]
    fn the_display_has_three_extents() {
        let mut watching = Watching::new();
        let moment = three();
        watching.look(&moment, &NOWHERE, FRAME);
        let corner = |watching: &Watching| watching.corner("Ada", false, |key| format!("<{key}>"));
        let lines = corner(&watching);
        assert!(lines.len() == 2 && lines[0] == "Ada: beside the track" && lines[1].contains("<11> helicopter"), "{lines:?}");
        press(&mut watching, KEY_N);
        assert!(corner(&watching).len() == 3);
        for expected in [Extent::ForViewers, Extent::Nothing, Extent::All] {
            press(&mut watching, KEY_I);
            assert!(watching.extent() == expected && corner(&watching).is_empty() == (expected != Extent::All));
        }
    }

    #[test]
    fn each_graphic_has_a_key() {
        let mut watching = Watching::new();
        for (graphic, key) in GRAPHICS.into_iter().zip(58..) {
            assert!(press(&mut watching, key) && !watching.graphics.has(graphic));
            assert!(press(&mut watching, key) && watching.graphics == Choice::ALL);
        }
        assert!(press(&mut watching, KEY_G) && watching.graphics.gap_to == caption::GapTo::Ahead);
        assert!(GRAPHIC_KEYS.count() == GRAPHICS.len() && !press(&mut watching, 66));
    }

    #[test]
    fn two_cars_need_a_second_one() {
        let mut watching = Watching::new();
        let mut moment = three();
        press(&mut watching, KEY_V);
        let shot = watching.look(&moment, &NOWHERE, FRAME).unwrap();
        assert!(matches!(shot.shot, Some(Shot::Fight { other, is_ahead: false }) if shot.others[other].number == 1));
        moment.cars.retain(|car| car.number == 2);
        let alone = watching.look(&moment, &NOWHERE, FRAME).unwrap();
        assert!(matches!(alone.shot, Some(Shot::Air { other: None, .. })), "there is no track");
        assert!(watching.corner("Ada", false, |_| String::new())[0].ends_with("nobody is near"));
    }

    fn still(shot: Option<Shot>) -> (Vec3, Vec3, f64) {
        match shot {
            Some(Shot::Still { eye, target, field }) => (eye, target - eye, field),
            _ => panic!("{shot:?}"),
        }
    }

    #[test]
    fn the_free_camera_begins_where_the_last_picture_was_and_flies() {
        let moment = three();
        let eye = vec3(20.0, -30.0, 10.0);
        let places = Places { eye: Some(eye), ..NOWHERE };
        let mut watching = Watching::new();
        press(&mut watching, KEY_N);
        let (start, way, _) = still(watching.look(&moment, &places, FRAME).unwrap().shot);
        let car = moment.car(2).unwrap().place(1.0);
        assert!(start == eye && way.normalized_or(ZERO).dot((car - eye).normalized_or(ZERO)) > 0.9999, "it looks at the car");

        // A second forwards is most of 14 m, and with Shift much more.
        let mut fly = |keys: &[u32]| {
            let places = |eye: Vec3| Places { eye: Some(eye), ..NOWHERE };
            for scancode in keys {
                assert!(watching.handle(&Event::Key { scancode: *scancode, down: true }, false) || *scancode == LEFT_SHIFT);
            }
            let from = still(watching.look(&moment, &places(vec3(0.0, 0.0, -1e3)), 0.0).unwrap().shot).0;
            let mut to = from;
            for _ in 0..60 {
                to = still(watching.look(&moment, &places(vec3(0.0, 0.0, -1e3)), FRAME).unwrap().shot).0;
            }
            for scancode in keys {
                watching.handle(&Event::Key { scancode: *scancode, down: false }, false);
            }
            for _ in 0..200 {
                watching.look(&moment, &places(vec3(0.0, 0.0, -1e3)), FRAME);
            }
            to - from
        };
        let ahead = fly(&[KEY_W]);
        assert!(ahead.length() > 9.0 && ahead.length() < 14.0 && ahead.dot(way) > 0.0, "{ahead:?}");
        assert!(fly(&[KEY_S]).dot(way) < 0.0 && fly(&[KEY_E]).z > 5.0 && fly(&[KEY_Q]).z < -5.0);
        assert!(fly(&[KEY_A]).cross(way).z < 0.0 && fly(&[KEY_D]).cross(way).z > 0.0, "to the left and to the right");
        assert!(fly(&[KEY_W, LEFT_SHIFT]).length() > 35.0);
        assert!(fly(&[]).length() < 0.01, "it comes to rest");

        // The wheel zooms, the mouse turns, and nothing makes it look over its back or anything but numbers.
        assert!(watching.handle(&Event::MouseWheel { x: 0.0, y: 3.0 }, false));
        assert!(still(watching.look(&moment, &places, FRAME).unwrap().shot).2 < FIELD);
        assert!(watching.handle(&Event::MouseMove { x: 200.0, y: -1e6, at: [0, 0] }, false));
        let (_, up, _) = still(watching.look(&moment, &places, FRAME).unwrap().shot);
        assert!(up.is_finite() && up.z < 9.99 && up.z > 9.0);
    }

    #[test]
    fn a_page_or_a_lost_window_lets_go_of_the_keys() {
        for (event, is_open) in [(Event::Focus(false), false), (Event::Key { scancode: 41, down: true }, true)] {
            let mut free = Free::new();
            free.watch(&Event::Key { scancode: KEY_W, down: true }, false);
            assert!(free.held == [KEY_W]);
            free.watch(&event, is_open);
            assert!(free.held.is_empty());
        }
    }

    fn info() -> CarInfo {
        let text = include_str!("shipped/roadster.car");
        sim::info(&car_file::parse_car(text).unwrap())
    }

    fn viewer() -> Viewer {
        let info = info();
        let CarShapes { pieces, places } = view::generated(&info);
        let meshes = CarShapes { pieces: pieces.iter().map(|(part, _)| (*part, Mesh(1))).collect(), places };
        let world = World { ground: Mesh(1), cone: Mesh(2), sky: Mesh(3), land: Mesh(4), puff: Mesh(5), mark: Mesh(6), dash: Mesh(7), rain: Mesh(8) };
        Viewer::new(&info, meshes, world)
    }

    /// In the middle of the road, or beside that.
    fn driving(track: &Track, distance: f64, offset: f64) -> Snapshot {
        let length = track.info().length;
        let centre = track.centre(distance % length);
        let ahead = track.centre((distance + 1.0) % length).position - centre.position;
        let heading = ahead.y.atan2(ahead.x);
        let side = vec3(-heading.sin(), heading.cos(), 0.0);
        let mut snapshot = at(centre.position + side * offset + UP * 0.47, heading);
        snapshot.place = track.place(snapshot.body.position, &mut Segment::UNKNOWN.clone());
        snapshot
    }

    /// The camera sees the whole car, all round the Falkenbruchring, and both in a fight.
    #[test]
    fn every_camera_shows_its_car_all_round_the_track() {
        let text = include_str!("shipped/falkenbruch.track");
        let track = track::parse_track(text).unwrap();
        let (fixed, problems) = crate::cameras::parse(&track, include_str!("shipped/falkenbruch.cameras"));
        assert!(problems.is_empty());
        let posts = scenery::posts(&track);
        for camera in CAMERAS {
            // From on board and flying by hand, it needn't be there.
            if matches!(camera, Camera::Aboard(1 | 2) | Camera::Free) {
                continue;
            }
            let mut viewer = viewer();
            let mut watching = Watching::new();
            watching.turn_to(camera);
            let mut distance = 0.0;
            while distance < track.info().length {
                let cars = vec![car(0, driving(&track, distance, 1.5)), car(1, driving(&track, distance + 15.0, -1.5))];
                let moment = Moment { cars, order: vec![0, 1], share: 1.0 };
                let places = Places { posts: &posts, fixed: &fixed, eye: viewer.eye() };
                // The camera's springs come to rest.
                let mut shown = Vec::new();
                for _ in 0..30 {
                    let sight = watching.look(&moment, &places, FRAME).unwrap();
                    assert!(sight.number == 0);
                    viewer.set_others(sight.others.iter().map(|car| view::Other {
                        previous: car.previous,
                        latest: car.latest,
                        solid: 1.0,
                        livery: view::usual(),
                    }));
                    viewer.set_shot(sight.shot);
                    let picture = viewer.look_on(&track, &sight.previous, &sight.latest, 1.0, FRAME, SIZE);
                    let eye = viewer.eye().unwrap();
                    shown = moment.cars.iter().map(|car| {
                        let middle = car.place(1.0);
                        let ends = [2.0, -2.0].map(|x| middle + car.latest.body.orientation.rotate(vec3(x, 0.0, 0.0)));
                        ends.iter().all(|end| {
                            in_window(&picture.camera, *end - eye).is_some_and(|(x, y)| x.abs() < 1.0 && y.abs() < 1.0)
                        })
                    }).collect();
                    let ground = track.ground(eye, &mut Segment::UNKNOWN.clone()).point.z;
                    assert!(eye.z > ground + 0.3, "{camera:?} at {distance}");
                }
                assert!(shown[0], "{camera:?} at {distance}");
                assert!(shown[1] || !camera.shows_two(), "{camera:?} at {distance}, the other");
                distance += 40.0;
            }
        }
    }
}
