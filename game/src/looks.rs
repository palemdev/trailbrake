//! `--looks`: the car and the track from fixed places. `tools/looks` compares the pictures with earlier ones.
//!
//! `sights` has the places. The car stands, so a change to the tyres or the engine changes no picture.

use crate::cars::COMMON;
use crate::files::{stem, Built, Making, NewCar};
use crate::monitors::measured;
use crate::options::Options;
use crate::painter::{graphics, turn_to, Painter};
use crate::stage::{Set, Stage};
use content::guide::{dashes_of, line_of_car, Amount, Line};
use hud::{Race, Rival};
use math::{vec3, Quat, Vec3, LEFT};
use session::OtherCar;
use settings::Values;
use sights::{pictures_of, Eye, Place, Show, View};
use sim::Observer;
use tb_backend::Backend;
use scenery::post_for;
use tb_types::{ControlInput, Lap, LapTime, LapTimes, Plane, Road, Snapshot, TrackPoint};
use track::Track;
use view::{Angle, Dash, Ghost, Shot, Tripod};

const SIZE: (u32, u32) = (640, 360);
/// Of the picture for three monitors.
const WIDE: (u32, u32) = (960, 180);
/// How long the car stands before the picture, in ticks, until its springs have settled.
const SETTLING: usize = 400;
/// How solid the ghost is.
const GHOST: f64 = 0.45;
/// For the display in the car, with many different digits.
const TIMES: LapTimes = LapTimes {
    lap: Lap::Timed { ticks: 83_456, sector: 1, is_valid: true },
    last: Some(LapTime { ticks: 107_098, is_valid: true }),
    best: Some(107_098),
};

/// The name of the options' track, by which `sights` knows it.
pub fn track_of(options: &Options) -> String {
    options.track.as_ref().map_or(String::new(), |path| String::from(stem(path)))
}

pub fn draw_all(
    options: &Options,
    car: NewCar,
    track: Option<Making<Built>>,
    folder: &str,
) -> Result<String, String> {
    let size = options.size.unwrap_or(SIZE);
    let mut stage = Stage::open(options, car, track, size)?;
    // Else nobody would notice that the pictures show another car.
    if stage.set.body.model.is_none() {
        return Err(String::from("the car has no model that can be shown"));
    }
    let mut has_track = false;
    let mut line = None;
    let garage = &options.garage;
    let stem = garage.stem(options.first_car(&Values::standard()));
    let (views, prefix) = pictures_of(&track_of(options), stem, garage.stem(COMMON));
    for view in &views {
        if view.place.is_some() && !has_track {
            stage.show_track()?;
            has_track = true;
        }
        let latest = set_up(&mut stage.set, &mut stage.backend, &mut stage.painter, view)?;
        stage.set.dashes = dashes_in(view, &mut line, options, &stage.set.track);
        stage.painter.hour = options.hour.unwrap_or(view.hour);
        stage.painter.weather = if options.has_weather { options.weather } else { view.weather };
        stage.set.resize(if view.has_three_monitors { WIDE } else { size });
        let is_close = matches!(view.camera, Eye::Display);
        stage.set.race = if is_close { Race { rival: Some(Rival::Best), gap: Some(-345.0), sector: None } } else { Race::NONE };
        stage.draw(&latest, is_close.then_some(TIMES), view.has_display, 0.0)?;
        content::pictures::write(&format!("{folder}/{prefix}{}.ppm", view.name), stage.set.size.0, stage.set.size.1, &stage.set.rgba)?;
    }
    let errors = stage.close()?;
    Ok(format!("{} pictures in {folder}\nvalidation errors: {errors}", views.len()))
}

/// The racing line in this view. `line` is read for the first one that has it.
pub fn dashes_in(view: &View, line: &mut Option<Line>, options: &Options, track: &Track) -> Vec<Dash> {
    let (true, Some(place), Some(path)) = (view.has_line, view.place, &options.track) else { return Vec::new() };
    if line.is_none() {
        *line = line_of_car(options.garage.path(options.first_car(&Values::standard())), path, track.clone());
    }
    let Some(line) = line else { return Vec::new() };
    dashes_of(line, line.pace_for(Some(0.0)), (place.distance, view.speed), Amount::Whole)
}

/// Turns the camera to the view, and gives the car for it.
pub fn set_up(set: &mut Set, backend: &mut Backend, painter: &mut Painter, view: &View) -> Result<Snapshot, String> {
    aim(set, backend, painter, view)?;
    place_cars(set, view)
}

/// Turns the camera to the view, without the cars.
pub fn aim(set: &mut Set, backend: &mut Backend, painter: &mut Painter, view: &View) -> Result<(), String> {
    let settings = view.graphics.unwrap_or(set.usual);
    backend.set_graphics(settings).map_err(graphics)?;
    set.dress(backend, painter, view.is_made_up)?;
    // A camera of its own, whose springs know of no view before.
    let display = set.body.model.as_ref().and_then(|model| model.places.display);
    painter.monitors = view.has_three_monitors.then(|| measured(&Values::standard()));
    painter.brake(view.has_smoke);
    painter.air = view::Air { has_lines: view.has_air, has_stripes: view.has_air };
    let viewer = painter.renew_viewer(&set.info);
    match view.camera {
        Eye::Beside(tripod) => viewer.set_tripod(Some(tripod)),
        Eye::Game(angle) => turn_to(viewer, angle),
        Eye::Display => {
            let Some(display) = display else { return Err(String::from("the car has no display")) };
            let eye = display.middle + display.right.cross(display.up) * 0.22;
            turn_to(viewer, Angle::Cockpit);
            viewer.set_tripod(Some(Tripod { eye, target: display.middle, field: 27.0 }));
        }
        Eye::Show(_) => {}
    }
    set.shot = match (view.camera, view.place) {
        (Eye::Show(show), Some(place)) => Some(shot(set, painter, show, place)),
        _ => None,
    };
    Ok(())
}

/// Puts the ghost and the other cars into the set, and gives the car. That takes a while, since their springs settle.
pub fn place_cars(set: &mut Set, view: &View) -> Result<Snapshot, String> {
    let (point, facing, left) = match view.place {
        Some(Place { distance, offset }) => {
            let centre = set.track.centre(distance);
            (centre.position + centre.left * offset, centre.forward, centre.left)
        }
        None => (math::ZERO, math::FORWARD, LEFT),
    };
    let stand = |set: &Set, point: Vec3| match view.place {
        Some(_) => standing(set, &set.track, point, facing, view),
        None => standing(set, &Plane::FLAT, point, facing, view),
    };
    set.ghost = match view.ghost {
        Some(Place { distance, offset }) => {
            Some(Ghost { car: stand(set, point + facing * distance + left * offset)?, solid: GHOST })
        }
        None => None,
    };
    let mut others = Vec::with_capacity(view.others.len());
    for (number, by) in view.others.iter().enumerate() {
        let latest = stand(set, point + facing * by.distance + left * by.offset)?;
        others.push(OtherCar { number, previous: latest, latest, solid: 1.0, laps: None, details: None });
    }
    set.others = others;
    stand(set, point)
}

fn shot(set: &Set, painter: &Painter, show: Show, place: Place) -> Shot {
    let above = |distance: f64, offset: f64, height: f64| {
        set.track.ground_at(TrackPoint { distance, offset }).point + vec3(0.0, 0.0, height)
    };
    match show {
        Show::Fight { other, is_ahead } => Shot::Fight { other, is_ahead },
        Show::Beside { other } => {
            let post = post_for(painter.posts(), place.distance);
            Shot::Beside { eye: post.map_or(above(place.distance, 20.0, 4.0), |post| post.eye), other }
        }
        Show::Air => Shot::Air { bearing: 0.0, other: None },
        Show::Fixed { behind } => Shot::Still {
            eye: above(place.distance - behind, 9.0, 4.0),
            target: above(place.distance - 5.0, 0.0, 0.5),
            field: 30.0,
        },
    }
}

fn standing<R: Road>(set: &Set, road: &R, point: Vec3, facing: Vec3, view: &View) -> Result<Snapshot, String> {
    let car = &set.car;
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
