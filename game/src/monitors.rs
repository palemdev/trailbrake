//! Three monitors beside each other: how the player's measures come to the camera.

use crate::options::Options;
use settings::{Setting, Values};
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
