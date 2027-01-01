//! Small pictures that stand before a word.

use super::drawing::{area, Canvas, Colour};
use math::clamp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// The sun is high.
    Day,
    /// It is near the horizon, in the morning or in the evening.
    Low,
    Night,
    Person,
}

impl Icon {
    /// In the order of `Sheet::icons`.
    pub(super) const ALL: [Icon; 4] = [Icon::Day, Icon::Low, Icon::Night, Icon::Person];

    /// For a time of day on our tracks, in minutes from midnight.
    pub fn of_minute(minute: u16) -> Icon {
        match minute / 60 {
            9..=16 => Icon::Day,
            6..=8 | 17..=20 => Icon::Low,
            _ => Icon::Night,
        }
    }
}

/// Of the sun, as shares of the picture's side: its radius, and where its rays begin and end.
const SUN: f64 = 0.21;
const RAYS: (f64, f64) = (0.32, 0.44);
/// Half of the thickness of a ray and of the horizon.
const HALF: f64 = 0.04;
/// Where the sun's middle is when it is low, and the horizon below it.
const LOW: f64 = 0.64;
const HORIZON: f64 = 0.76;

/// How much of a pixel is covered whose middle is at `x` and `y`, where the picture is `side` pixels wide and high.
pub(super) fn share(icon: Icon, side: f64, x: f64, y: f64) -> f64 {
    let (x, y) = (x / side, y / side);
    // `depth` is how far inside of an edge it is.
    let within = |depth: f64| clamp(depth * side + 0.5, 0.0, 1.0);
    let disc = |across: f64, down: f64, radius: f64| radius - length(x - across, y - down);
    match icon {
        Icon::Day => within(disc(0.5, 0.5, SUN)).max(within(rays(x - 0.5, y - 0.5))),
        Icon::Low => {
            let sun = within(disc(0.5, LOW, SUN)).max(within(rays(x - 0.5, y - LOW)));
            let line = HALF - length((x - 0.5).abs().max(0.42) - 0.42, y - HORIZON);
            (sun * within(LOW + HALF - y)).max(within(line))
        }
        Icon::Night => within(disc(0.46, 0.53, 0.38).min(-disc(0.63, 0.38, 0.32))),
        Icon::Person => within(disc(0.5, 0.28, 0.19)).max(within(disc(0.5, 0.9, 0.36).min(0.9 - y))),
    }
}

/// How far inside of one of eight rays it is, from the sun's middle.
fn rays(x: f64, y: f64) -> f64 {
    let (x, y) = (x.abs(), y.abs());
    let (along, across) = (x.max(y), x.min(y));
    let root = std::f64::consts::FRAC_1_SQRT_2;
    let slanted = (root * (x + y), root * (along - across));
    let ray = |(along, across): (f64, f64)| HALF - length(along - clamp(along, RAYS.0, RAYS.1), across);
    ray((along, across)).max(ray(slanted))
}

fn length(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

impl Canvas<'_> {
    /// With its middle there, `side` pixels wide and high.
    pub fn icon(&mut self, icon: Icon, x: f64, y: f64, side: f64, colour: Colour) {
        let mut found = None;
        for icons in &self.sheet.icons {
            if found.is_none() || icons.side as f64 + 0.5 >= side {
                found = Some(icons);
            }
        }
        let place = Icon::ALL.iter().position(|one| *one == icon).unwrap_or(0);
        let Some(icons) = found else { return };
        let cell = icons.cells[place];
        // One of about this size stays as it is, and so sharp.
        let drawn = if (side - icons.side as f64).abs() < 1.0 { icons.side as f64 } else { side };
        self.picture(area((x - 0.5 * drawn).round(), (y - 0.5 * drawn).round(), drawn, drawn), cell, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_icon_is_there_and_has_room_around_it() {
        for icon in Icon::ALL {
            let all: f64 = (0..24 * 24).map(|i| share(icon, 24.0, (i % 24) as f64 + 0.5, (i / 24) as f64 + 0.5)).sum();
            assert!(all > 80.0 && all < 300.0, "{icon:?} {all}");
            for i in 0..24 {
                let edge = i as f64 + 0.5;
                for (x, y) in [(edge, 0.5), (edge, 23.5), (0.5, edge), (23.5, edge)] {
                    assert!(share(icon, 24.0, x, y) < 0.75, "{icon:?} {x} {y}");
                }
            }
        }
    }

    #[test]
    fn the_sky_goes_by_the_hour() {
        let all = [(0, Icon::Night), (420, Icon::Low), (900, Icon::Day), (1110, Icon::Low), (1380, Icon::Night), (u16::MAX, Icon::Night)];
        assert!(all.iter().all(|(minute, icon)| Icon::of_minute(*minute) == *icon));
    }
}
