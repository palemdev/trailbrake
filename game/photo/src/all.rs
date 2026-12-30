//! What the quality "photo" has that no other has: the light of a photographed sky, and plants made from scans.
//!
//! Only the Falkenbruchring has the plants so far. docs/PHOTO-TRACK.md has the plan. The files are in `content/photo`, which isn't
//! in the repository: `tools/photo/files` puts them there. Without them the game draws with the quality "high" instead.

mod light;
mod places;
mod plants;
#[cfg(test)]
mod tests;

pub use light::{has_light, light};
pub use places::{Place, places};
pub use plants::{Plant, Plants, read_plants};
