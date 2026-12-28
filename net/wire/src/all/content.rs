//! What game and server have to have in common.

use fields::Checksum;

/// Of the physics, the state's fields, and the text of the car's and the track's file. Two programs for which it differs
/// would never agree on where a car is. Races are in the dry, so what only the wet notices is left out, and those from
/// before there was any still go together.
pub fn content_of(car: &str, track: &str) -> u64 {
    let mut sum = Checksum::new();
    sum.add(&sim::PHYSICS.to_le_bytes());
    sum.add(&fields::description().to_le_bytes());
    sum.add_name(&tb_text::without_section(car, "rain_tyre"));
    sum.add_name(&tb_text::without_section(track, "water"));
    sum.value()
}
