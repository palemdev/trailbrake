//! `--looks`: the car and the track from fixed places. `tools/looks` compares the pictures with earlier ones.
//!
//! The car stands, so a change to the tyres or the engine changes no picture.

use crate::files::{Making, NewCar, NewTrack};
use crate::options::Options;
use crate::painter::{graphics, turn_to};
use crate::picture;
use crate::stage::Stage;
use math::{vec3, Quat, Vec3, LEFT};
use session::OtherCar;
use sim::Observer;
use tb_types::{ControlInput, Graphics, Plane, Quality, Road, Snapshot};
use track::Piece;
use view::{Angle, Ghost, Tripod};

const SIZE: (u32, u32) = (640, 360);
/// How long the car stands before the picture, in ticks, until its springs have settled.
const SETTLING: usize = 400;
/// How solid the ghost is.
const GHOST: f64 = 0.45;

/// One picture.
#[derive(Clone, Copy)]
pub struct View {
    pub name: &'static str,
    /// Where the car is, or `None` for the endless plane.
    pub place: Option<Place>,
    pub camera: Eye,
    steering: f64,
    brake: f64,
    /// How fast the camera thinks that it goes, in m/s, since a fast one sees more.
    speed: f64,
    /// How far a ghost is ahead of the car, and to its left.
    ghost: Option<Place>,
    /// The same for the other cars of a race.
    others: &'static [Place],
    /// Above the ground in m, with the nose up by this angle.
    jump: Option<(f64, f64)>,
    pub has_display: bool,
    /// In place of `Stage::usual`.
    graphics: Option<Graphics>,
    /// The car has the body for when there is no model.
    is_made_up: bool,
}

/// In m along the centreline, and to its left.
#[derive(Clone, Copy)]
pub struct Place {
    pub distance: f64,
    pub offset: f64,
}

#[derive(Clone, Copy)]
pub enum Eye {
    Game(Angle),
    Beside(Tripod),
}

/// What most of the views share.
fn still(name: &'static str) -> View {
    View {
        name,
        place: at(60.0, 0.0),
        camera: Eye::Game(Angle::Chase),
        steering: 0.0,
        brake: 0.0,
        speed: 0.0,
        ghost: None,
        others: &[],
        jump: None,
        has_display: false,
        graphics: None,
        is_made_up: false,
    }
}

const fn ahead(distance: f64, offset: f64) -> Place {
    Place { distance, offset }
}

/// The grid in front of the last car.
const GRID: [Place; 11] = [
    ahead(8.0, 6.0),
    ahead(16.0, 0.0),
    ahead(24.0, 6.0),
    ahead(32.0, 0.0),
    ahead(40.0, 6.0),
    ahead(48.0, 0.0),
    ahead(56.0, 6.0),
    ahead(64.0, 0.0),
    ahead(72.0, 6.0),
    ahead(80.0, 0.0),
    ahead(88.0, 6.0),
];

/// All as close as they can be, which is the most work for the graphics card.
const PACK: [Place; 11] = [
    ahead(0.0, 2.4),
    ahead(0.0, 4.8),
    ahead(-5.0, 0.0),
    ahead(-5.0, 2.4),
    ahead(-5.0, 4.8),
    ahead(-10.0, 0.0),
    ahead(-10.0, 2.4),
    ahead(-10.0, 4.8),
    ahead(-15.0, 0.0),
    ahead(-15.0, 2.4),
    ahead(-15.0, 4.8),
];

fn on(quality: Quality) -> Option<Graphics> {
    Some(Graphics { quality: Some(quality), scale: None })
}

fn at(distance: f64, offset: f64) -> Option<Place> {
    Some(Place { distance, offset })
}

/// From one point to another in the car's axes, whose origin is its centre of mass, 0.47 m above the ground.
fn beside(eye: Vec3, target: Vec3, field: f64) -> Eye {
    Eye::Beside(Tripod { eye, target, field })
}

pub fn views() -> Vec<View> {
    vec![
        // The only one without the track, so it comes before the track is loaded.
        View { place: None, ..still("plane") },
        View { speed: 20.0, has_display: true, ..still("start") },
        // The same on the other levels, at a scale of 70% on the low one.
        View { speed: 20.0, has_display: true, graphics: on(Quality::Low), ..still("low") },
        View { speed: 20.0, has_display: true, graphics: on(Quality::High), ..still("high") },
        // The car from five sides. The sun comes from behind on its left there.
        View { camera: beside(vec3(4.2, 2.6, 0.8), vec3(0.2, 0.0, 0.05), 40.0), ..still("front") },
        View { camera: beside(vec3(0.1, 5.4, 0.5), vec3(0.1, 0.0, 0.05), 40.0), ..still("side") },
        View {
            camera: beside(vec3(-3.9, 2.2, 1.1), vec3(-0.3, 0.0, 0.05), 40.0),
            brake: 1.0,
            ..still("back")
        },
        View { camera: beside(vec3(-1.2, 3.0, 4.1), vec3(0.1, 0.0, -0.05), 40.0), ..still("above") },
        View {
            camera: beside(vec3(3.6, -2.4, 0.2), vec3(0.3, 0.0, 0.0), 40.0),
            steering: 0.7,
            ..still("shade")
        },
        View {
            camera: beside(vec3(4.2, 2.6, 0.8), vec3(0.2, 0.0, 0.05), 40.0),
            brake: 1.0,
            is_made_up: true,
            ..still("made_up")
        },
        // Past the hoops and the windscreen into the sky.
        View { camera: beside(vec3(-3.0, -1.6, -0.1), vec3(0.0, 0.0, 0.75), 45.0), ..still("sky") },
        View { camera: Eye::Game(Angle::Cockpit), steering: 0.4, has_display: true, ..still("cockpit") },
        View { place: at(2620.0, 0.0), camera: Eye::Game(Angle::Bonnet), speed: 40.0, ..still("bonnet") },
        View { place: at(2130.0, 0.0), camera: Eye::Game(Angle::Top), speed: 20.0, ..still("top") },
        View { place: at(3470.0, 2.0), speed: 45.0, ..still("stands") },
        View { place: at(1200.0, -2.0), speed: 55.0, ..still("forest") },
        View { place: at(330.0, 0.0), speed: 30.0, steering: -0.2, ..still("corner") },
        // One with ribs, with the right wheels on it.
        View {
            place: at(870.0, -7.3),
            camera: beside(vec3(-3.0, -2.6, 0.7), vec3(0.2, -0.3, -0.2), 45.0),
            ..still("kerb")
        },
        // One ahead, and one between the camera and the car's windscreen.
        View { place: at(1230.0, 0.0), ghost: at(9.0, 1.5), speed: 30.0, ..still("ghost") },
        View {
            camera: beside(vec3(4.2, 2.6, 0.8), vec3(0.2, 0.0, 0.05), 40.0),
            ghost: at(0.6, 1.9),
            ..still("ghost_near")
        },
        View { place: at(700.0, 0.0), jump: Some((0.9, 0.1)), speed: 40.0, ..still("jump") },
        View {
            place: at(4100.0, 0.0),
            camera: beside(vec3(-9.0, 4.0, 14.0), vec3(30.0, 0.0, 0.0), 60.0),
            ..still("far")
        },
        View { place: at(60.0, -3.0), others: &GRID, ..still("grid") },
        View {
            place: at(140.0, -2.4),
            camera: beside(vec3(6.5, 3.4, 1.6), vec3(-1.0, 2.0, -0.1), 55.0),
            others: &PACK,
            ..still("pack")
        },
        // Seven behind in the mirror, and the two beside on the radar.
        View {
            place: at(140.0, -2.4),
            camera: Eye::Game(Angle::Cockpit),
            speed: 20.0,
            others: &PACK,
            has_display: true,
            ..still("mirror")
        },
    ]
}

pub fn draw_all(
    options: &Options,
    car: NewCar,
    track: Option<Making<(NewTrack, Vec<Piece>)>>,
    folder: &str,
) -> Result<String, String> {
    let mut stage = Stage::open(options, car, track, options.size.unwrap_or(SIZE))?;
    // Else nobody would notice that the pictures show another car.
    if stage.body.model.is_none() {
        return Err(String::from("the car has no model that can be shown"));
    }
    let mut has_track = false;
    let views = views();
    for view in &views {
        if view.place.is_some() && !has_track {
            stage.show_track()?;
            has_track = true;
        }
        let latest = set_up(&mut stage, view)?;
        stage.draw(&latest, None, view.has_display, 0.0)?;
        picture::write(&format!("{folder}/{}.ppm", view.name), stage.size.0, stage.size.1, &stage.rgba)?;
    }
    let errors = stage.close()?;
    Ok(format!("{} pictures in {folder}\nvalidation errors: {errors}", views.len()))
}

/// Turns the camera to the view, and gives the car for it.
pub fn set_up(stage: &mut Stage, view: &View) -> Result<Snapshot, String> {
    let settings = view.graphics.unwrap_or(stage.usual);
    stage.backend.set_graphics(settings).map_err(graphics)?;
    stage.dress(view.is_made_up)?;
    // A camera of its own, whose springs know of no view before.
    let viewer = stage.painter.renew_viewer(&stage.info);
    match view.camera {
        Eye::Beside(tripod) => viewer.set_tripod(Some(tripod)),
        Eye::Game(angle) => turn_to(viewer, angle),
    }
    let (point, facing, left) = match view.place {
        Some(Place { distance, offset }) => {
            let centre = stage.track.centre(distance);
            (centre.position + centre.left * offset, centre.forward, centre.left)
        }
        None => (math::ZERO, math::FORWARD, LEFT),
    };
    let stand = |stage: &Stage, point: Vec3| match view.place {
        Some(_) => standing(stage, &stage.track, point, facing, view),
        None => standing(stage, &Plane::FLAT, point, facing, view),
    };
    stage.ghost = match view.ghost {
        Some(Place { distance, offset }) => {
            Some(Ghost { car: stand(stage, point + facing * distance + left * offset)?, solid: GHOST })
        }
        None => None,
    };
    let mut others = Vec::with_capacity(view.others.len());
    for (number, by) in view.others.iter().enumerate() {
        let latest = stand(stage, point + facing * by.distance + left * by.offset)?;
        others.push(OtherCar { number, previous: latest, latest, solid: 1.0 });
    }
    stage.others = others;
    stand(stage, point)
}

fn standing<R: Road>(stage: &Stage, road: &R, point: Vec3, facing: Vec3, view: &View) -> Result<Snapshot, String> {
    let car = &stage.car;
    let mut state = sim::standing(car, road, point, facing);
    let mut observer = Observer::new(car);
    let mut latest = observer.begin(car, road, &state);
    let input = ControlInput { steering: view.steering, brake: view.brake, ..ControlInput::NONE };
    for _ in 0..SETTLING {
        match sim::step(car, road, &mut state, &input) {
            Ok(feedback) => latest = observer.after(car, road, &state, &input, &feedback),
            Err(fault) => return Err(format!("the view {} has a fault: {fault:?}", view.name)),
        }
    }
    let body = &mut latest.body;
    body.velocity = body.orientation.rotate(vec3(view.speed, 0.0, 0.0));
    if let Some((height, nose_up)) = view.jump {
        body.position.z += height;
        body.orientation = body.orientation.times(Quat::about(LEFT, -nose_up));
        for wheel in &mut latest.wheels {
            wheel.load = 0.0;
            wheel.centre.z -= 0.06;
        }
    }
    Ok(latest)
}
