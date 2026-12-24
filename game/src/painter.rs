//! All that turns a reading into a frame, and what the GPU has for it.

use hud::{Hud, Race, Style};
use math::Vec3;
use session::Reading;
use tb_backend::{Backend, Error};
use tb_types::{Aids, CarInfo, LapTimes, Mesh, Phase, Quad, Shape, Texture, Vertex};
use track::Track;
use view::{Angle, Details, Ghost, Picture, Placed, Shapes, Viewer};

use crate::files::CarShapes;

/// In the order of the settings.
const ANGLES: [Angle; 4] = [Angle::Chase, Angle::Cockpit, Angle::Bonnet, Angle::Top];

/// One car's camera, display and meshes.
struct Look {
    viewer: Viewer,
    hud: Hud,
    meshes: Shapes<Mesh>,
    details: Details<Mesh>,
}

pub struct Painter {
    /// Of the session's car.
    own: Look,
    /// Of another drive's car, which a page shows in its place.
    guest: Option<Look>,
    letters: Texture,
    /// What the scenery shows, for the camera and the shadows.
    track: Option<Track>,
    scenery: Vec<Placed>,
    outline: Vec<Vec3>,
    /// Of every display.
    pub style: Style,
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
        let own = Look::new(backend, car, shapes, letters)?;
        let style = Style { is_mph: false, has_frame_rate: true, throttle: String::new() };
        let mut painter =
            Painter { own, guest: None, letters, track: None, scenery: Vec::new(), outline: Vec::new(), style };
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
        self.track = Some(track);
        self.scenery = scenery;
        self.outline = outline;
        self.own.set_up(&self.scenery, &self.outline);
    }

    /// The camera stays the same one. The display forgets its notice.
    pub fn change_car(&mut self, backend: &mut Backend, car: &CarInfo, shapes: CarShapes) -> Result<(), String> {
        let mut new = Look::new(backend, car, shapes, self.letters)?;
        new.set_up(&self.scenery, &self.outline);
        new.look_as(&self.own);
        std::mem::replace(&mut self.own, new).destroy(backend)
    }

    /// Shows another drive's car from now on. The session's keeps its place.
    pub fn show_guest(&mut self, backend: &mut Backend, car: &CarInfo, shapes: CarShapes) -> Result<(), String> {
        let mut new = Look::new(backend, car, shapes, self.letters)?;
        new.set_up(&self.scenery, &self.outline);
        new.look_as(self.guest.as_ref().unwrap_or(&self.own));
        match self.guest.replace(new) {
            Some(old) => old.destroy(backend),
            None => Ok(()),
        }
    }

    /// Back to the session's car.
    pub fn dismiss_guest(&mut self, backend: &mut Backend) -> Result<(), String> {
        match self.guest.take() {
            Some(old) => old.destroy(backend),
            None => Ok(()),
        }
    }

    /// The next camera on another drive's car. That on the session's stays.
    pub fn next_angle_on_guest(&mut self) {
        if let Some(guest) = &mut self.guest {
            guest.viewer.next_angle();
        }
    }

    /// The camera on the session's car, by its number in the settings.
    pub fn set_angle(&mut self, number: usize) {
        if let Some(angle) = ANGLES.get(number) {
            self.own.turn_to(*angle);
        }
    }

    /// Where the camera of the session's car was in its last picture.
    pub fn eye(&self) -> Option<Vec3> {
        self.own.viewer.eye()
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
        let picture = match &self.track {
            Some(track) => look.viewer.look_on(track, previous, latest, *share, camera_time, size, &look.meshes),
            None => look.viewer.look(previous, latest, *share, camera_time, size, &look.meshes),
        };
        look.hud.set_laps(seen.laps, Some(seen.reading.details.laps));
        look.hud.set_race(seen.race);
        look.hud.set_aids(seen.aids, latest);
        look.hud.set_automatic(seen.is_automatic);
        look.hud.set_style(&self.style);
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
    pub ghost: Option<Ghost>,
    pub aids: Aids,
    pub is_automatic: bool,
    pub has_display: bool,
}

impl Look {
    fn new(backend: &mut Backend, car: &CarInfo, shapes: CarShapes, letters: Texture) -> Result<Look, String> {
        let (meshes, details) = upload_all(backend, shapes)?;
        Ok(Look { viewer: Viewer::new(car), hud: Hud::new(car, letters), meshes, details })
    }

    /// All that the viewer and the display know apart from the car.
    fn set_up(&mut self, scenery: &[Placed], outline: &[Vec3]) {
        self.viewer.set_scenery(scenery.to_vec());
        self.viewer.set_details(self.details);
        self.hud.set_map(outline.to_vec());
    }

    /// From the same angle.
    fn look_as(&mut self, other: &Look) {
        self.turn_to(other.viewer.angle());
    }

    fn turn_to(&mut self, angle: Angle) {
        for _ in 0..ANGLES.len() {
            if self.viewer.angle() == angle {
                break;
            }
            self.viewer.next_angle();
        }
    }

    fn destroy(self, backend: &mut Backend) -> Result<(), String> {
        let Look { meshes, details, .. } = self;
        for mesh in [meshes.body, meshes.wheel, meshes.ground, meshes.cone] {
            backend.destroy_mesh(mesh).map_err(graphics)?;
        }
        details.try_map(|mesh| backend.destroy_mesh(mesh)).map_err(graphics)?;
        Ok(())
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
    let made = if shape.vertices.is_empty() || shape.indices.is_empty() {
        // The backend refuses a mesh with nothing in it, so this is a triangle without an area.
        let corner = Vertex { position: [0.0; 3], normal: [0.0, 0.0, 1.0], colour: [0.0; 4] };
        backend.create_mesh(&[corner; 3], &[0, 1, 2])
    } else {
        backend.create_mesh(&shape.vertices, &shape.indices)
    };
    made.map_err(graphics)
}

fn upload_all(backend: &mut Backend, shapes: CarShapes) -> Result<(Shapes<Mesh>, Details<Mesh>), String> {
    let CarShapes { least, details } = shapes;
    let meshes = Shapes {
        body: upload(backend, &least.body)?,
        wheel: upload(backend, &least.wheel)?,
        ground: upload(backend, &least.ground)?,
        cone: upload(backend, &least.cone)?,
    };
    Ok((meshes, details.try_map(|shape| upload(backend, &shape))?))
}
