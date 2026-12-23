//! How a car shares out the load that a bend moves.

use math::divide_or;
use tb_types::GRAVITY;

use super::geometry::{sprung_load, static_squash};
use super::{AxleParams, ChassisParams};

/// The front axle's share of the load that a steady bend moves from the inner to the outer wheels, from 0 to 1.
///
/// The more of it, the sooner the front slides, and the less, the sooner the rear. It is for small angles and without
/// the air. Parameters that aren't valid may give any number that isn't NaN.
pub fn front_transfer_share(params: &ChassisParams) -> f64 {
    let (front, rear) = (Side::of(params, &params.front, 0), Side::of(params, &params.rear, 2));
    let sprung = params.sprung_mass;
    // All for 1 m/s^2 of turning. The body leans about the wheels' centres, and its weight then pulls it on.
    let centre = divide_or(front.sprung * front.hub + rear.sprung * rear.hub, sprung, 0.0);
    let moment = sprung * params.mass_height + front.unsprung * front.hub + rear.unsprung * rear.hub;
    let holding = front.stiffness + rear.stiffness - sprung * GRAVITY * (params.mass_height - centre);
    let roll = divide_or(moment - front.links - rear.links, holding, 0.0);
    let (at_front, at_rear) = (front.transfer(roll), rear.transfer(roll));
    divide_or(at_front, at_front + at_rear, 0.5)
}

/// What an axle does against roll.
struct Side {
    track: f64,
    /// The masses that it carries and that belong to it, in kg.
    sprung: f64,
    unsprung: f64,
    /// Of the wheels' centres above the ground.
    hub: f64,
    /// Moments: through the links for 1 m/s^2, and through springs and bars for 1 rad of roll. Both are less by what
    /// the tyres give.
    links: f64,
    stiffness: f64,
}

impl Side {
    fn of(params: &ChassisParams, axle: &AxleParams, wheel: usize) -> Side {
        let rate = axle.spring + 2.0 * axle.anti_roll;
        let give = 1.0 + divide_or(rate, axle.tyre_stiffness, 0.0);
        let sprung = 2.0 * sprung_load(params, wheel) / GRAVITY;
        let unsprung = 2.0 * axle.unsprung_mass;
        Side {
            track: axle.track,
            sprung,
            unsprung,
            hub: axle.tyre_radius - static_squash(params, wheel),
            links: divide_or((sprung + unsprung) * axle.roll_centre, give, 0.0),
            stiffness: divide_or(0.5 * rate * axle.track * axle.track, give, 0.0),
        }
    }

    fn transfer(&self, roll: f64) -> f64 {
        divide_or(self.links + self.stiffness * roll, self.track, 0.0)
    }
}
