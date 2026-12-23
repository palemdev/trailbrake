//! The outside of the body, as the few points that can touch a wall or the ground.

use math::{is_within, vec3, Vec3};

/// Lengths in m. Those along the car are from the body's centre of mass, positive forward, and heights are above the
/// ground when the car stands on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyParams {
    pub nose: f64,
    pub tail: f64,
    pub width: f64,
    pub floor: f64,
    /// Height of the bonnet and the boot.
    pub deck: f64,
    /// The highest part, which a car that lies upside down rests on: a roof or a hoop.
    pub roof: f64,
    pub roof_position: f64,
    pub roof_width: f64,
}

/// An upright line on the outside of the body, in the body's axes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Post {
    pub(super) low: Vec3,
    pub(super) high: Vec3,
    /// A corner of the roof above it.
    pub(super) roof: Option<Vec3>,
    /// The wheel that is nearest to it.
    pub(super) wheel: usize,
}

pub(super) const POSTS: usize = 6;
/// The ends of the posts and the corners of the roof.
pub(super) const POINTS: usize = 2 * POSTS + 2;

impl BodyParams {
    pub fn is_valid(&self) -> bool {
        is_within(self.nose, 0.1, 10.0)
            && is_within(self.tail, -10.0, -0.1)
            && is_within(self.width, 0.2, 5.0)
            && is_within(self.floor, 0.01, 2.0)
            && is_within(self.deck, self.floor, 4.0)
            && is_within(self.roof, self.deck, 5.0)
            && is_within(self.roof_position, self.tail, self.nose)
            && is_within(self.roof_width, 0.0, self.width)
    }

    /// The four corners, and the middle of each side where the roof is. `mass_height` is the body's.
    pub(super) fn posts(&self, mass_height: f64) -> [Post; POSTS] {
        let half = 0.5 * self.width;
        let (low, high) = (self.floor - mass_height, self.deck - mass_height);
        let corner = |x: f64, y: f64, wheel: usize| Post { low: vec3(x, y, low), high: vec3(x, y, high), roof: None, wheel };
        let middle = |side: f64, wheel: usize| Post {
            roof: Some(vec3(self.roof_position, side * 0.5 * self.roof_width, self.roof - mass_height)),
            ..corner(self.roof_position, side * half, wheel)
        };
        [
            corner(self.nose, half, 0),
            corner(self.nose, -half, 1),
            corner(self.tail, half, 2),
            corner(self.tail, -half, 3),
            middle(1.0, 2),
            middle(-1.0, 3),
        ]
    }

    /// No part of the body is further from its centre of mass.
    pub(super) fn reach(&self, mass_height: f64) -> f64 {
        let high = (self.roof - mass_height).abs().max((self.floor - mass_height).abs());
        vec3(self.nose.max(-self.tail), 0.5 * self.width, high).length()
    }

    /// How far a box round the body goes from its centre of mass along `direction`, which is in the body's axes.
    pub(super) fn extent(&self, mass_height: f64, direction: Vec3) -> f64 {
        let along = if direction.x > 0.0 { self.nose } else { self.tail };
        let up = if direction.z > 0.0 { self.roof } else { self.floor } - mass_height;
        direction.x * along + direction.y.abs() * 0.5 * self.width + direction.z * up
    }
}
