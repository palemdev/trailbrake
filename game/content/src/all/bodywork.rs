//! What a car looks like: its model if there is one that fits it, or else a body made up from what the simulation knows.
//!
//! A model is made for one car's wheels, and a driver may change the car's file at any time. So a car without a model
//! that fits is nothing bad, but the driver has to hear of it after F5. A model that can't be read is always a mistake.

use crate::{complain, files};
use model::{mirrored, Model};
use std::io::ErrorKind;
use std::sync::Arc;
use tb_types::{CarInfo, Shape};
use view::{with_tread, Display, Part, Places, FRONT, REAR};

/// For cars that have none of their own.
const COMMON: &str = "roadster.model";

/// What the picture shows of a car.
pub struct CarShapes {
    pub shapes: view::CarShapes<Shape>,
    pub body: Body,
}

/// Which body it is.
#[derive(Clone)]
pub struct Body {
    /// `None` for one that is made up.
    pub model: Option<Arc<Model>>,
    /// Of the model's file, without its folder.
    name: String,
    /// Why it isn't what one would expect.
    pub problem: Option<Problem>,
}

/// A sentence for the driver.
#[derive(Clone)]
pub struct Problem {
    pub text: String,
    /// The file is damaged, so that the driver has to know at the start too.
    pub is_damaged: bool,
}

/// Where models are.
#[derive(Clone)]
pub struct Models {
    /// Where to look for the common one if there is none beside the car's file.
    folder: String,
    /// That of the session's car, for when its file is damaged later on.
    last: Option<Arc<Model>>,
}

impl Body {
    /// For the log.
    pub fn name(&self) -> &str {
        if self.model.is_some() { &self.name } else { "made up" }
    }

    pub fn shapes(&self, info: &CarInfo) -> view::CarShapes<Shape> {
        match &self.model {
            Some(model) => shapes_of(model, info),
            None => view::generated(info),
        }
    }

    /// The same for another car if it fits that one too, and else one that is made up. It reads no file.
    pub fn on(&self, info: &CarInfo) -> Body {
        match &self.model {
            Some(model) if model.check_fit(info).is_ok() => Body { problem: None, ..self.clone() },
            _ => Body::made_up(),
        }
    }

    /// The one that needs no file.
    pub fn made_up() -> Body {
        Body { model: None, name: String::new(), problem: None }
    }
}

impl Models {
    pub fn new(folder: &str) -> Models {
        Models { folder: String::from(folder), last: None }
    }

    /// The session's car has this body now.
    pub fn remember(&mut self, body: &Body) {
        if let Some(model) = &body.model {
            self.last = Some(model.clone());
        }
    }

    /// Looks for a car's model beside its file. The reason is in the log if there is none, or none that fits.
    pub fn find(&self, car: &str, info: &CarInfo) -> CarShapes {
        let body = self.body(car, info);
        CarShapes { shapes: body.shapes(info), body }
    }

    fn body(&self, car: &str, info: &CarInfo) -> Body {
        let made_up = |text: String, is_damaged: bool| Body {
            problem: Some(Problem { text, is_damaged }),
            ..Body::made_up()
        };
        let Some((path, bytes)) = self.read(car) else {
            complain(&format!("{car} has no model, so its body is made up"));
            return made_up(String::from("It has no model, so its body is made up"), false);
        };
        let (_, name) = files::parts(&path);
        match bytes.and_then(|bytes| model::read_model(&bytes)) {
            Ok(model) => match model.check_fit(info) {
                Ok(()) => Body { model: Some(Arc::new(model)), name: String::from(name), problem: None },
                Err(reason) => {
                    complain(&format!("{path} doesn't fit {car}, whose body is made up: {reason}"));
                    made_up(format!("{name} doesn't fit it, so its body is made up"), false)
                }
            },
            Err(reason) => {
                complain(&format!("{path} can't be used: {reason}"));
                let last = self.last.as_ref().filter(|last| last.check_fit(info).is_ok());
                match last {
                    Some(last) => {
                        let text = format!("{name} is damaged, so the model from before stays");
                        let problem = Some(Problem { text, is_damaged: true });
                        Body { model: Some(last.clone()), name: String::from(name), problem }
                    }
                    None => made_up(format!("{name} is damaged, so the car's body is made up"), true),
                }
            }
        }
    }

    /// The first file that there is, with what is in it.
    fn read(&self, car: &str) -> Option<(String, Result<Vec<u8>, String>)> {
        let own = format!("{}.model", car.strip_suffix(".car").unwrap_or(car));
        let beside = match files::parts(car) {
            (Some(folder), _) => format!("{folder}/{COMMON}"),
            (None, _) => String::from(COMMON),
        };
        for path in [own, beside, format!("{}/{COMMON}", self.folder)] {
            // Something far too large isn't even read, since that takes long and may take all the memory.
            let size = std::fs::metadata(&path).map_or(0, |about| about.len());
            if size > model::MOST_BYTES as u64 {
                let reason = format!("it has {size} bytes, and at most {} are allowed", model::MOST_BYTES);
                return Some((path, Err(reason)));
            }
            match std::fs::read(&path) {
                Ok(bytes) => return Some((path, Ok(bytes))),
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Some((path, Err(format!("{error}")))),
            }
        }
        None
    }
}

/// The model has only left wheels.
fn shapes_of(model: &Model, info: &CarInfo) -> view::CarShapes<Shape> {
    let parts = &model.parts;
    let mut pieces = vec![
        (Part::Body, parts.body.clone()),
        (Part::Cabin, parts.cabin.clone()),
        (Part::Driver, parts.driver.clone()),
        (Part::SteeringWheel, parts.steering_wheel.clone()),
        (Part::Lamps { are_lit: false }, parts.brake_lamps.clone()),
        (Part::Lamps { are_lit: true }, view::lit(&parts.brake_lamps)),
        (Part::Glass, parts.glass.clone()),
    ];
    for (zone, shape) in (0..).zip(&model.paint.zones) {
        pieces.push((Part::Livery(zone), shape.clone()));
    }
    // A driver may wear none.
    if !model.paint.driver.indices.is_empty() {
        pieces.push((Part::DriverLivery, model.paint.driver.clone()));
    }
    for (wheel, axle, of_car) in [(&parts.front, FRONT, &info.front), (&parts.rear, REAR, &info.rear)] {
        // Left and right take turns in the order of the wheels.
        let (left, right) = ([axle[0], false, axle[2], false], [false, axle[1], false, axle[3]]);
        for shape in [with_tread(wheel.tyre.clone(), info, of_car), wheel.rim.clone()] {
            pieces.push((Part::Wheels(right), mirrored(&shape)));
            pieces.push((Part::Wheels(left), shape));
        }
        pieces.push((Part::Calipers(left), wheel.caliper.clone()));
        pieces.push((Part::Calipers(right), mirrored(&wheel.caliper)));
    }
    let display = model.places.display.map(|glass| Display { middle: glass.middle, right: glass.right, up: glass.up, half: glass.half });
    let places = Places {
        eye: model.places.eye,
        bonnet_camera: model.places.bonnet_camera,
        steering_wheel: model.places.steering_wheel,
        steering_axis: model.places.steering_axis,
        rain_light: math::ZERO,
        windscreen: 0.0,
        has_wiper: false,
        display,
    };
    view::CarShapes::new(pieces, places)
}
