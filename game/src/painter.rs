//! All that turns a reading into a frame, and what the GPU has for it.

use hud::Hud;
use math::{UP, Vec3, ZERO};
use session::Reading;
use tb_backend::{Backend, Error};
use tb_types::{Aids, CarInfo, Finish, Material, Mesh, Phase, Quad, Shape, Texture};
use track::Track;
use view::{Angle, Details, Picture, Placed, Shapes, Viewer};

use crate::files::CarShapes;

/// There are fewer angles than this.
const MOST_ANGLES: usize = 16;

pub struct Painter {
    pub viewer: Viewer,
    pub hud: Hud,
    meshes: Shapes<Mesh>,
    details: Details<Mesh>,
    letters: Texture,
    /// What the scenery shows, for the camera and the shadows.
    track: Option<Track>,
    scenery: Vec<Placed>,
    outline: Vec<Vec3>,
    title: String,
}

/// What one frame shows.
pub struct Painted {
    pub picture: Picture,
    pub quads: Vec<Quad>,
}

impl Painter {
    pub fn new(backend: &mut Backend, car: &CarInfo, shapes: CarShapes, title: String) -> Result<Painter, String> {
        let (meshes, details) = upload_all(backend, shapes)?;
        let letters = hud::letters();
        let texture = backend.create_texture(letters.width, letters.height, &letters.rgba).map_err(graphics)?;
        let mut painter = Painter {
            viewer: Viewer::new(car),
            hud: Hud::new(car, texture),
            meshes,
            details,
            letters: texture,
            track: None,
            scenery: Vec::new(),
            outline: Vec::new(),
            title,
        };
        painter.set_up();
        Ok(painter)
    }

    /// The track's picture, and points of its centreline for the map. Without any, there is a plane and no map.
    pub fn show_track(&mut self, track: Track, scenery: Vec<Placed>, outline: Vec<Vec3>) {
        self.track = Some(track);
        self.scenery = scenery;
        self.outline = outline;
        self.set_up();
    }

    /// It shows from the next `change_car` on.
    pub fn set_title(&mut self, title: String) {
        self.title = title;
    }

    /// All that the viewer and the display know apart from the car.
    fn set_up(&mut self) {
        self.viewer.set_scenery(self.scenery.clone());
        self.viewer.set_details(self.details);
        self.hud.set_map(self.outline.clone());
        self.hud.set_title(self.title.clone());
    }

    /// The camera stays the same one. The display forgets its notice.
    pub fn change_car(&mut self, backend: &mut Backend, car: &CarInfo, shapes: CarShapes) -> Result<(), String> {
        let (meshes, details) = upload_all(backend, shapes)?;
        let old = std::mem::replace(&mut self.meshes, meshes);
        for mesh in [old.body, old.wheel, old.ground, old.cone] {
            backend.destroy_mesh(mesh).map_err(graphics)?;
        }
        let old = std::mem::replace(&mut self.details, details);
        old.try_map(|mesh| backend.destroy_mesh(mesh)).map_err(graphics)?;
        let angle = self.viewer.angle();
        self.viewer = Viewer::new(car);
        self.turn_to(angle);
        self.hud = Hud::new(car, self.letters);
        self.set_up();
        Ok(())
    }

    pub fn turn_to(&mut self, angle: Angle) {
        for _ in 0..MOST_ANGLES {
            if self.viewer.angle() == angle {
                break;
            }
            self.viewer.next_angle();
        }
    }

    /// A camera that hasn't seen anything yet.
    pub fn renew_viewer(&mut self, car: &CarInfo) {
        self.viewer = Viewer::new(car);
        self.set_up();
    }

    /// `aids` are those that are on now, which the reading doesn't know in a pause.
    pub fn paint(
        &mut self,
        reading: &Reading,
        aids: Aids,
        frame_time: f64,
        frames_per_second: f64,
        size: (u32, u32),
    ) -> Painted {
        let Reading { previous, latest, share, phase, .. } = reading;
        // The camera's springs stop with the car. They would swing on in the still picture, and lag after the pause.
        let camera_time = if *phase == Phase::Running { frame_time } else { 0.0 };
        let picture = match &self.track {
            Some(track) => self.viewer.look_on(track, previous, latest, *share, camera_time, size, &self.meshes),
            None => self.viewer.look(previous, latest, *share, camera_time, size, &self.meshes),
        };
        self.hud.set_laps(reading.laps);
        self.hud.set_aids(aids, latest);
        Painted { picture, quads: self.hud.quads(latest, *phase, frames_per_second, size) }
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
        let corner = Finish::new(Material::Plain, [0.0; 3]).vertex(ZERO, UP);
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
