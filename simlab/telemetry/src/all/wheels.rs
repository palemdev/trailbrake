//! What each wheel does, at its own corner of the picture.

use super::canvas::{thinned, tick_text, ticks, Anchor, Canvas, Scale, AXIS, GRID, INK, QUIET_INK, SERIES};
use super::sample::{of_wheel, Channel, Sample};
use super::strips::{Corner, DEGREES};

const WIDTH: f64 = 1600.0;
const HEAD: f64 = 60.0;
const COLUMN: f64 = 0.5 * WIDTH;
const LEFT: f64 = 60.0;
const RIGHT: f64 = 16.0;
const ROW: f64 = 88.0;
const GAP: f64 = 28.0;
const BLOCK: f64 = 34.0 + 4.0 * (ROW + GAP) + 30.0;

/// What a wheel's block shows: a title, the first wheel's channel, its factor, the range, and a limit.
const ROWS: [(&str, Channel, f64, f64, f64, Option<f64>); 4] = [
    ("Load, kN", Channel::Load0, 0.001, 0.0, 6.0, None),
    ("Slip angle, degrees, positive in a left turn", Channel::SlipAngle0, DEGREES, -12.0, 12.0, None),
    ("Slip ratio, %, negative on the brakes", Channel::SlipRatio0, 100.0, -20.0, 20.0, None),
    ("Grip used, 1 is the tyre's peak", Channel::Grip0, 1.0, 0.0, 1.6, Some(1.0)),
];

/// Load, slip and grip of the four wheels by the distance. The ranges are fixed, so that plots compare, and what is
/// beyond them runs along the edge.
pub fn wheel_plot(title: &str, samples: &[Sample], corners: &[Corner]) -> String {
    let mut canvas = Canvas::new(WIDTH, HEAD + 2.0 * BLOCK);
    canvas.bold((LEFT, 30.0), 18.0, title);
    let (mut low, mut high) = (f64::MAX, f64::MIN);
    for sample in samples {
        let x = sample.get(Channel::Distance);
        if x.is_finite() {
            (low, high) = (low.min(x), high.max(x));
        }
    }
    if !(high > low) {
        (low, high) = (0.0, 1.0);
    }
    for (wheel, name) in ["Front left", "Front right", "Rear left", "Rear right"].iter().enumerate() {
        let from = COLUMN * (wheel % 2) as f64;
        let x = Scale { low, high, from: from + LEFT, to: from + COLUMN - RIGHT };
        let mut top = HEAD + BLOCK * (wheel / 2) as f64;
        canvas.bold((x.from, top + 4.0), 14.0, name);
        for corner in corners {
            if corner.distance >= low && corner.distance <= high {
                let at = x.at(corner.distance);
                canvas.line((at, top + 34.0), (at, top + 34.0 + 4.0 * (ROW + GAP) - GAP), GRID, 1.0);
                // Not over the wheel's name.
                if at > x.from + 90.0 {
                    canvas.words((at, top + 4.0), 11.0, QUIET_INK, Anchor::Middle, &corner.name);
                }
            }
        }
        top += 34.0;
        for (title, channel, scale, low, high, limit) in ROWS {
            let y = Scale { low, high, from: top + ROW, to: top };
            let marks = ticks(low, high, 4.0);
            let step = if marks.len() > 1 { marks[1] - marks[0] } else { 1.0 };
            for mark in marks {
                let colour = if mark == 0.0 { AXIS } else { GRID };
                canvas.line((x.from, y.at(mark)), (x.to, y.at(mark)), colour, 1.0);
                canvas.words((x.from - 7.0, y.at(mark) + 4.0), 10.5, QUIET_INK, Anchor::End, &tick_text(mark, step));
            }
            if let Some(limit) = limit {
                canvas.dashed((x.from, y.at(limit)), (x.to, y.at(limit)));
            }
            let mut points = Vec::with_capacity(samples.len());
            for sample in samples {
                let value = sample.get(of_wheel(channel, wheel)) * scale;
                points.push((x.held(sample.get(Channel::Distance)), y.held(value)));
            }
            canvas.path(&thinned(&points, 1.0), SERIES[0], 1.5);
            canvas.words((x.from, top - 7.0), 12.0, INK, Anchor::Start, title);
            top += ROW + GAP;
        }
        for mark in ticks(low, high, 8.0) {
            let at = x.at(mark);
            canvas.words((at, top - GAP + 15.0), 10.5, QUIET_INK, Anchor::Middle, &tick_text(mark, 100.0));
        }
        if wheel >= 2 {
            canvas.words((x.to, top - GAP + 31.0), 10.5, QUIET_INK, Anchor::End, "Distance along the centreline, m");
        }
    }
    canvas.finish()
}
