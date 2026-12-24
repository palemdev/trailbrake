//! Whether a model fits the car that the simulation drives, whose file may have been changed since.

use tb_types::{AxleInfo, CarInfo};

use super::{Model, Wheel};

/// In m. `tools/model/convert.py` is stricter, but a driver may tune a car a little and keep its looks.
const SLACK: f64 = 0.020;
/// How far a tyre is pressed in when the car stands, in m, since `CarInfo` doesn't have it. The roadster's are pressed in
/// by 11.5 mm in front and 12.4 mm at the rear.
const PRESSED_IN: f64 = 0.012;

impl Model {
    /// Whether the wheels have the car's places and sizes. The error says for the log which one doesn't.
    pub fn check_fit(&self, car: &CarInfo) -> Result<(), String> {
        check_wheel("front", &self.places.front, &car.front, car.mass_height)?;
        check_wheel("rear", &self.places.rear, &car.rear, car.mass_height)
    }
}

fn check_wheel(end: &str, wheel: &Wheel, axle: &AxleInfo, mass_height: f64) -> Result<(), String> {
    let height = axle.wheel_radius - PRESSED_IN - mass_height;
    let pairs = [
        ("place forward", wheel.centre.x, axle.position),
        ("place to the left", wheel.centre.y, 0.5 * axle.track),
        ("height from the centre of mass", wheel.centre.z, height),
        ("radius", wheel.radius, axle.wheel_radius),
        ("width", wheel.width, axle.wheel_width),
    ];
    for (what, own, wanted) in pairs {
        // This way round, it is also an error if the car's number isn't finite.
        if (own - wanted).abs() <= SLACK {
            continue;
        }
        return Err(format!("the {end} wheel's {what} is {own:.3} m in the model and {wanted:.3} m in the car"));
    }
    Ok(())
}
