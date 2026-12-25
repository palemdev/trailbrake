//! What game and server have to have in common.

use fields::Checksum;

/// Of the physics, the state's fields, and the text of the car's and the track's file. Two programs for which it differs
/// would never agree on where a car is.
pub fn content_of(car: &str, track: &str) -> u64 {
    let mut sum = Checksum::new();
    sum.add(&sim::PHYSICS.to_le_bytes());
    sum.add(&fields::description().to_le_bytes());
    sum.add_name(car);
    sum.add_name(track);
    sum.value()
}
