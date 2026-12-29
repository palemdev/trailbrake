//! What the quality "photo" has that no other has: the light of a photographed sky, and plants made from scans.
//!
//! It is a sample so far: only the first two corners of the Falkenbruchring have it. docs/PHOTO-TRACK.md has the plan. Its files
//! are in `content/photo`, which isn't in the repository, and without them this quality shows the world as the others do.

mod light;
mod places;
mod plants;
#[cfg(test)]
mod tests;

pub use light::{has_light, light};
pub use places::{Place, places};
pub use plants::{Plant, Plants, read_plants};
