//! What water on the road leaves of a tyre's grip.
//!
//! A thin film already takes some of it, at any speed. What lies deeper has to get out from under the tread in time, so
//! the faster the car goes, the more of the tyre floats. There is nothing but `+`, `*`, `/` here, since those round alike
//! on every system.

use math::is_within;

/// How a tyre copes with water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    /// On a dry road, by what the car's dry tyres have there. It is 1 for those.
    pub grip: f64,
    /// The share of its grip that a film of water costs a tyre that doesn't float.
    pub film: f64,
    /// The speed in m/s at which half of the tyre floats on 1 mm of water. Twice the depth needs half the speed.
    pub float_speed: f64,
    /// The share of its grip that is left however fast and deep it is, so that no car flies off a straight. Real tyres have
    /// next to nothing left on deep water.
    pub least: f64,
}

/// The depth in mm at which a film has half of its effect.
const FILM: f64 = 0.02;

impl Water {
    /// Tyres that weren't made for it, such as slicks. A file with rain tyres never lets a car go out on them. Between a
    /// worn and a new road tyre in the tables of Bosch (Automotive Handbook, friction on wet roads).
    pub const DRY_TYRE: Water = Water { grip: 1.0, film: 0.35, float_speed: 6.0, least: 0.15 };

    pub fn is_valid(&self) -> bool {
        is_within(self.grip, 0.3, 1.2)
            && is_within(self.film, 0.0, 0.8)
            && is_within(self.float_speed, 1.0, 200.0)
            && is_within(self.least, 0.05, 1.0 - self.film)
    }

    /// The share of the grip of the car's dry tyres on a dry road that is left on `depth` mm of water at a speed in m/s.
    /// Without water it is just `grip`.
    pub fn share(&self, depth: f64, speed: f64) -> f64 {
        if depth == 0.0 {
            return self.grip;
        }
        let film = self.film * depth / (depth + FILM);
        let floats = depth * speed / self.float_speed;
        self.grip * (self.least + (1.0 - film - self.least) / (1.0 + floats * floats))
    }
}
