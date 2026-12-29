//! The look that the display and the menu share.

use super::drawing::Colour;

/// Linear colours. White carries the values, and only what needs attention has a colour: amber, then red.
pub const INK: Colour = [0.88, 0.90, 0.92, 1.0];
pub const QUIET: Colour = [0.40, 0.45, 0.50, 1.0];
pub const PANEL: Colour = [0.006, 0.008, 0.011, 0.93];
pub const DARK: Colour = [0.006, 0.008, 0.011, 1.0];
pub const AMBER: Colour = [1.0, 0.42, 0.02, 1.0];
/// The brand's own, #ff8a1a, for the menu. The display keeps its amber.
pub const ORANGE: Colour = [1.0, 0.254, 0.010, 1.0];
/// The other part of the game's sign, #fff6e3.
pub const CREAM: Colour = [1.0, 0.923, 0.768, 1.0];
/// A lap that beat the best one.
pub const GREEN: Colour = [0.10, 0.62, 0.22, 1.0];
/// Behind a bar, where it isn't filled.
pub const TRACK: Colour = [1.0, 1.0, 1.0, 0.09];
/// Of a panel, in units of the design.
pub const CORNER: f64 = 10.0;
