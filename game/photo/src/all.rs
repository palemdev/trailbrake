//! What the quality "photo" has that no other has: the light of a photographed sky, and plants made from scans.
//!
//! docs/PHOTO-TRACK.md and docs/PHOTO-TRACKS.md have the plans. The files are in `content/photo`, with a folder for each track, and
//! aren't in the repository: `tools/photo/files` puts them there. Without the sky the game draws with the quality "high" instead,
//! and a track without a folder has only the light and the sky.

mod light;
mod places;
mod plants;
#[cfg(test)]
mod tests;

pub use light::{has_light, light, wear};
pub use places::{Place, places};
pub use plants::{Plant, Plants, read_plants};
