//! Three monitors beside each other, over which one window lies: how the player's measures come to the camera, and which part
//! of the window the display and the pages have.

use crate::options::Options;
use settings::{Setting, Values};
use tb_types::Side;
use view::Monitors;

/// `None` if the player has one monitor. A picture or a film for others is always as on one.
pub fn of(values: &Values, options: &Options) -> Option<Monitors> {
    let is_for_others = options.film || options.picture.is_some();
    (values.has_three_monitors() && !is_for_others).then(|| measured(values))
}

/// As the settings have the measures, however many monitors there are.
pub fn measured(values: &Values) -> Monitors {
    Monitors {
        width: 0.01 * values.number(Setting::MonitorWidth),
        frame: 0.001 * values.number(Setting::MonitorFrame),
        distance: 0.01 * values.number(Setting::MonitorDistance),
        angle: values.number(Setting::MonitorAngle).to_radians(),
        view: values.share(Setting::MonitorView),
    }
}

/// The part of the window for all that isn't the world.
#[derive(Clone, Copy)]
pub struct Middle {
    /// In pixels.
    pub size: (u32, u32),
    /// How much of the window is on its left and on its right.
    pub beside: (u32, u32),
}

impl Middle {
    pub fn of(window: (u32, u32), has_three: bool) -> Middle {
        let (width, height) = window;
        if !has_three {
            return Middle { size: window, beside: (0, 0) };
        }
        let (from, to) = Side::edges(width);
        Middle { size: (to.saturating_sub(from).max(1), height), beside: (from, width.saturating_sub(to)) }
    }
}
