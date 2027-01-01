//! Rectangles, letters and round shapes on the screen, for the display and the menu.
//!
//! Everything here is plain data: a `Canvas` collects the quads of one frame, and nothing here knows a window. The
//! letters are our own typeface, in one image that the caller uploads once. `shapes` has them as flat things, too.

mod colours;
mod drawing;
mod face;
mod flat;
mod icon;
mod map;
mod number;
mod path;
mod sheet;
mod sign;
#[cfg(test)]
mod tests;
mod text;

pub use colours::*;
pub use drawing::*;
pub use face::Measures;
pub use flat::{shape_of, shapes, Widths, BAR, DISC};
pub use icon::Icon;
pub use map::{Dash, Map, MAP_SIZE};
pub use number::*;
pub use sheet::*;
pub use text::*;

/// Draws the typeface. It takes some milliseconds, so call it once at the start.
pub fn letters() -> Letters {
    sheet::paint()
}
