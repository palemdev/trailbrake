//! Rectangles, letters and round shapes on the screen, for the display and the menu.
//!
//! Everything here is plain data: a `Canvas` collects the quads of one frame, and nothing here knows a window. The
//! letters are our own typeface, in one image that the caller uploads once.

mod colours;
mod drawing;
mod face;
mod sheet;
#[cfg(test)]
mod tests;
mod text;

pub use colours::*;
pub use drawing::*;
pub use face::Measures;
pub use sheet::*;
pub use text::*;

/// Draws the typeface. It takes some milliseconds, so call it once at the start.
pub fn letters() -> Letters {
    sheet::paint()
}
