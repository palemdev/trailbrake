//! All that turns a reading into a frame, and what the GPU has for it.

use hud::{Force, Hud, Race, RaceView, Style, Table};
use math::{UP, Vec3, ZERO};
use session::{OtherCar, Reading};
use tb_backend::{Backend, Error};
use tb_types::{Aids, CarInfo, Finish, LapTimes, Material, Mesh, Phase, Quad, Shape, Texture};
use track::{post_for, Post, Track};
use view::{Angle, Ghost, Other, Picture, Placed, Viewer, World};

use crate::bodywork::{Body, CarShapes};
use crate::nearby;
use crate::online;

/// In the order of `Setting::Camera`.
const ANGLES: [Angle; 4] = [Angle::Chase, Angle::Cockpit, Angle::Bonnet, Angle::Top];

/// The paint of the other cars, in linear light and by their number. None is close to the player's orange, and there is one
/// for each car of a race, since on a server the player may have any number.
const LIVERIES: [[f32; 3]; 12] = [
    [0.020, 0.090, 0.500],
    [0.600, 0.016, 0.020],
    [0.740, 0.740, 0.720],
    [0.010, 0.170, 0.060],
    [0.780, 0.560, 0.020],
    [0.022, 0.022, 0.026],
    [0.090, 0.420, 0.640],
    [0.200, 0.030, 0.260],
    [0.300, 0.310, 0.330],
    [0.330, 0.560, 0.050],
    [0.620, 0.120, 0.260],
    [0.180, 0.080, 0.030],
];

/// One car's camera, display and meshes.
pub struct Look {
    viewer: Viewer,
    hud: Hud,
    meshes: view::CarShapes<Mesh>,
    pub body: Body,
    /// The camera is beside the track.
    is_beside: bool,
}

pub struct Painter {
    /// Of the session's car.
    own: Look,
    /// Of another drive's car, which a page shows in its place.
    guest: Option<Look>,
    /// Of the opponents, if they don't look like the session's car.
    rivals: Option<Look>,
    letters: Texture,
    world: World<Mesh>,
    /// How many meshes the graphics card has for cars.
    car_meshes: usize,
    /// What the scenery shows, for the camera and the shadows.
    track: Option<Track>,
    scenery: Vec<Placed>,
    outline: Vec<Vec3>,
    /// Cameras beside the track.
    posts: Vec<Post>,
    /// Of every display.
    pub style: Style,
    /// The player wants to see the radar.
    pub has_radar: bool,
    /// The same for the mirror, which is there as long as there are other cars.
    pub has_mirror: bool,
}

/// What one frame shows.
pub struct Painted {
    pub picture: Picture,
    pub quads: Vec<Quad>,
}

impl Painter {
    pub fn new(backend: &mut Backend, car: &CarInfo, shapes: CarShapes) -> Result<Painter, String> {
        let letters = canvas::letters();
        let letters = backend.create_texture(letters.width, letters.height, &letters.rgba).map_err(graphics)?;
        let world = view::world().try_map(|shape| upload(backend, &shape))?;
        let mut car_meshes = 0;
        let CarShapes { shapes, body } = shapes;
        let meshes = upload_car(backend, &mut car_meshes, shapes, None).map_err(graphics)?;
        let own = Look::new(car, meshes, body, letters, &world);
        let mut painter = Painter {
            own,
            guest: None,
            rivals: None,
            letters,
            world,
            car_meshes,
            track: None,
            scenery: Vec::new(),
            outline: Vec::new(),
            posts: Vec::new(),
            style: Style { is_mph: false, has_frame_rate: true, throttle: String::new() },
            has_radar: true,
            has_mirror: true,
        };
        painter.own.set_up(&painter.scenery, &painter.outline);
        Ok(painter)
    }

    /// The texture of `canvas::letters()`.
    pub fn letters(&self) -> Texture {
        self.letters
    }

    /// `None` for the plane.
    pub fn track(&self) -> &Option<Track> {
        &self.track
    }

    /// The track's picture, and points of its centreline for the map. Without any, there is a plane and no map.
    pub fn show_track(&mut self, track: Track, scenery: Vec<Placed>, outline: Vec<Vec3>) {
        self.posts = track.posts();
        self.track = Some(track);
        self.scenery = scenery;
        self.outline = outline;
        self.own.set_up(&self.scenery, &self.outline);
    }

    /// Gives another car's meshes to the graphics card. If that fails, it has none of them, and the picture stays as it
    /// is. `failing` is `--fail-upload`.
    pub fn prepare(
        &mut self,
        backend: &mut Backend,
        car: &CarInfo,
        shapes: CarShapes,
        failing: Option<u64>,
    ) -> Result<Look, Error> {
        let CarShapes { shapes, body } = shapes;
        let meshes = upload_car(backend, &mut self.car_meshes, shapes, failing)?;
        Ok(Look::new(car, meshes, body, self.letters, &self.world))
    }

    /// Of a car that isn't to be shown after all.
    pub fn discard(&mut self, backend: &mut Backend, look: Look) -> Result<(), String> {
        destroy(backend, &mut self.car_meshes, &look.meshes).map_err(graphics)
    }

    /// The camera stays the same one. The display forgets its notice.
    pub fn change_car(&mut self, backend: &mut Backend, mut new: Look) -> Result<(), String> {
        new.set_up(&self.scenery, &self.outline);
        new.look_as(&self.own);
        let old = std::mem::replace(&mut self.own, new);
        self.discard(backend, old)
    }

    /// What the other cars look like from now on: like this, which stays for all later races, or like the session's car.
    pub fn show_rivals(&mut self, look: Option<Look>) {
        if look.is_some() {
            self.rivals = look;
        }
        let shapes = self.rivals.as_ref().unwrap_or(&self.own).meshes.clone();
        self.own.viewer.set_other_shapes(shapes);
    }

    pub fn has_rivals(&self) -> bool {
        self.rivals.is_some()
    }

    /// Shows another drive's car from now on. The session's keeps its place.
    pub fn show_guest(&mut self, backend: &mut Backend, mut new: Look) -> Result<(), String> {
        new.set_up(&self.scenery, &self.outline);
        new.look_as(self.guest.as_ref().unwrap_or(&self.own));
        match self.guest.replace(new) {
            Some(old) => self.discard(backend, old),
            None => Ok(()),
        }
    }

    /// Back to the session's car.
    pub fn dismiss_guest(&mut self, backend: &mut Backend) -> Result<(), String> {
        match self.guest.take() {
            Some(old) => self.discard(backend, old),
            None => Ok(()),
        }
    }

    /// Of the session's car.
    pub fn body(&self) -> &Body {
        &self.own.body
    }

    pub fn car_meshes(&self) -> usize {
        self.car_meshes
    }

    /// The next camera on another drive's car, of which the last one is beside the track. That on the session's stays.
    pub fn next_angle_on_guest(&mut self) {
        if let Some(guest) = &mut self.guest {
            if guest.viewer.angle() == ANGLES[ANGLES.len() - 1] && !guest.is_beside && !self.posts.is_empty() {
                guest.is_beside = true;
            } else {
                guest.is_beside = false;
                guest.viewer.next_angle();
            }
        }
    }

    /// The camera on the session's car, by its number in the settings.
    pub fn set_angle(&mut self, number: usize) {
        if let Some(angle) = ANGLES.get(number) {
            turn_to(&mut self.own.viewer, *angle);
        }
    }

    /// Where the camera of the session's car was in its last picture.
    pub fn eye(&self) -> Option<Vec3> {
        self.own.viewer.eye()
    }

    /// The camera of the session's car, as if it hadn't seen anything yet.
    pub fn renew_viewer(&mut self, car: &CarInfo) -> &mut Viewer {
        self.own.viewer = Viewer::new(car, self.own.meshes.clone(), self.world);
        self.own.set_up(&self.scenery, &self.outline);
        &mut self.own.viewer
    }

    /// The camera of the session's car.
    pub fn viewer(&mut self) -> &mut Viewer {
        &mut self.own.viewer
    }

    /// The display that has the notices, whoever's car is in the picture.
    pub fn hud(&mut self) -> &mut Hud {
        &mut self.own.hud
    }

    /// The car's picture, and its display unless a page hides it. `aids` are those that are on now, which the reading
    /// doesn't know in a pause.
    pub fn paint(&mut self, seen: &Seen, frame_time: f64, frames_per_second: f64, size: (u32, u32)) -> Painted {
        let Reading { previous, latest, share, phase, .. } = seen.reading;
        // The camera's springs stop with the car. They would swing on in the still picture, and lag after the pause.
        let camera_time = if *phase == Phase::Running { frame_time } else { 0.0 };
        let look = self.guest.as_mut().unwrap_or(&mut self.own);
        look.viewer.set_ghost(seen.ghost.clone());
        let other = |car: &OtherCar| Other {
            previous: car.previous,
            latest: car.latest,
            solid: car.solid,
            livery: livery(car.number),
        };
        look.viewer.set_others(seen.others.iter().map(other));
        look.viewer.set_rim(seen.rim);
        look.viewer.set_livery(seen.livery);
        // A lap's last tick is already at the beginning of the next one.
        let post = previous.place.filter(|_| look.is_beside).and_then(|place| post_for(&self.posts, place.distance));
        look.viewer.set_post(post.map(|post| post.eye));
        look.hud.set_laps(seen.laps, Some(seen.reading.details.laps));
        look.hud.set_race(seen.race);
        look.hud.set_race_view(seen.race_view.clone());
        look.hud.set_radar(if self.has_radar { Some(nearby::radar(latest, seen.others)) } else { None });
        look.hud.set_aids(seen.aids, latest);
        look.hud.set_automatic(seen.is_automatic);
        look.hud.set_force(seen.force);
        look.hud.set_style(&self.style);
        look.hud.set_table(seen.table.clone());
        let is_there = seen.has_display && look.viewer.is_on_car() && self.track.is_some() && !seen.others.is_empty();
        let has_mirror = self.has_mirror && is_there;
        look.hud.set_mirror(has_mirror);
        look.viewer.set_mirror(look.hud.mirror(size));
        let picture = match &self.track {
            Some(track) => look.viewer.look_on(track, previous, latest, *share, camera_time, size),
            None => look.viewer.look(previous, latest, *share, camera_time, size),
        };
        let eye = look.viewer.eye().unwrap_or(ZERO);
        look.hud.set_tags(online::tags(seen.names, seen.others, *share, &picture.camera, eye, size));
        let quads = if seen.has_display { look.hud.quads(latest, *phase, frames_per_second, size) } else { Vec::new() };
        Painted { picture, quads }
    }
}

/// What to paint.
pub struct Seen<'a> {
    pub reading: &'a Reading,
    /// In place of the reading's, whose best lap is only that of the present drive.
    pub laps: Option<LapTimes>,
    pub race: Race,
    /// The race against others, which the display then shows in place of the laps.
    pub race_view: Option<RaceView>,
    pub ghost: Option<Ghost>,
    /// From the same ticks as the reading.
    pub others: &'a [OtherCar],
    /// Of the other cars, by their numbers. Only these have one above them.
    pub names: &'a [(usize, String)],
    /// Who is on the server.
    pub table: Option<Table>,
    pub aids: Aids,
    pub is_automatic: bool,
    /// Of the driver's steering wheel: its force, and its angle in rad. `None` if they drive with something else.
    pub force: Option<Force>,
    pub rim: Option<f64>,
    /// The paint of the car itself, if it is somebody else's.
    pub livery: Option<[f32; 3]>,
    pub has_display: bool,
}

impl Look {
    fn new(car: &CarInfo, meshes: view::CarShapes<Mesh>, body: Body, letters: Texture, world: &World<Mesh>) -> Look {
        Look { viewer: Viewer::new(car, meshes.clone(), *world), hud: Hud::new(car, letters), meshes, body, is_beside: false }
    }

    /// All that the viewer and the display know apart from the car.
    fn set_up(&mut self, scenery: &[Placed], outline: &[Vec3]) {
        self.viewer.set_scenery(scenery.to_vec());
        self.hud.set_map(outline.to_vec());
    }

    /// From the same angle.
    fn look_as(&mut self, other: &Look) {
        turn_to(&mut self.viewer, other.viewer.angle());
        self.is_beside = other.is_beside;
    }
}

/// Of the opponent with this number, which keeps it for the race.
pub fn livery(number: usize) -> [f32; 3] {
    LIVERIES[number % LIVERIES.len()]
}

pub fn turn_to(viewer: &mut Viewer, angle: Angle) {
    for _ in 0..ANGLES.len() {
        if viewer.angle() == angle {
            break;
        }
        viewer.next_angle();
    }
}

pub fn graphics(error: Error) -> String {
    match error {
        Error::DeviceLost => String::from("the graphics card stopped responding"),
        Error::Limit => String::from("the picture is too large for the backend"),
        _ => format!("the backend failed: {error:?}"),
    }
}

pub fn upload(backend: &mut Backend, shape: &Shape) -> Result<Mesh, String> {
    create(backend, shape).map_err(graphics)
}

fn create(backend: &mut Backend, shape: &Shape) -> Result<Mesh, Error> {
    if shape.vertices.is_empty() || shape.indices.is_empty() {
        // The backend refuses a mesh with nothing in it, so this is a triangle without an area.
        let corner = Finish::new(Material::Plain, [0.0; 3]).vertex(ZERO, UP);
        backend.create_mesh(&[corner; 3], &[0, 1, 2])
    } else {
        backend.create_mesh(&shape.vertices, &shape.indices)
    }
}

/// All of them or none. `count` is of the meshes that the graphics card has for cars.
fn upload_car(
    backend: &mut Backend,
    count: &mut usize,
    shapes: view::CarShapes<Shape>,
    failing: Option<u64>,
) -> Result<view::CarShapes<Mesh>, Error> {
    let mut meshes = view::CarShapes { pieces: Vec::new(), places: shapes.places, livery: shapes.livery };
    for (part, shape) in &shapes.pieces {
        let made = if failing == Some(meshes.pieces.len() as u64) { Err(Error::Limit) } else { create(backend, shape) };
        match made {
            Ok(mesh) => {
                meshes.pieces.push((*part, mesh));
                *count += 1;
            }
            Err(error) => {
                destroy(backend, count, &meshes)?;
                return Err(error);
            }
        }
    }
    Ok(meshes)
}

fn destroy(backend: &mut Backend, count: &mut usize, meshes: &view::CarShapes<Mesh>) -> Result<(), Error> {
    for (_, mesh) in &meshes.pieces {
        backend.destroy_mesh(*mesh)?;
        *count -= 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use menu::{Answer, Kind};
    use settings::{Names, Settings, Sheet, Values};
    use tb_types::PadKind;

    /// The settings know the cameras by their number.
    #[test]
    fn the_cameras_are_in_the_order_of_the_settings() {
        let mut settings = Settings::new(Values::standard());
        let names = Names::of(settings.present().controls(), PadKind::Xbox, |_| None);
        let mut sheet = Sheet::new();
        let mut labels = Vec::new();
        for tab in 0..sheet.page(&settings, &names).tabs.len() {
            sheet.answer(&Answer::Tab(tab), &mut settings, false);
            for item in sheet.page(&settings, &names).items {
                if let (Kind::Choice { options, .. }, "Camera") = (item.kind, item.label.as_str()) {
                    labels = options;
                }
            }
        }
        let expected = ANGLES.map(|angle| match angle {
            Angle::Chase => "Behind the car",
            Angle::Cockpit => "In the cockpit",
            Angle::Bonnet => "On the bonnet",
            Angle::Top => "From above",
            _ => "Another",
        });
        assert!(labels == expected);
    }

    /// On a server the player may have any number, so each car of a full race has a paint of its own.
    #[test]
    fn no_two_cars_have_the_same_paint() {
        for one in 0..LIVERIES.len() {
            for two in 0..one {
                let apart: f32 = (0..3).map(|i| (livery(one)[i] - livery(two)[i]).abs()).sum();
                assert!(apart > 0.1, "{one} and {two}");
            }
        }
    }
}
