//! The accelerations against each other, which show how much of the tyres' grip a driver uses.

use super::canvas::{tick_text, ticks, Anchor, Canvas, Scale, AXIS, GRID, INK, QUIET_INK, SERIES};
use super::sample::{Channel, Sample};
use super::strips::Trace;

const SIZE: f64 = 760.0;
const EDGE: f64 = 70.0;
/// In g.
const REACH: f64 = 1.4;
/// More dots than this can't be told apart.
const MOST_DOTS: usize = 3000;

/// One dot for each moment, at evenly spread moments. Braking is below and a left turn is on the left, as the driver
/// feels it from above. Up to three traces.
pub fn acceleration_diagram(title: &str, traces: &[Trace]) -> String {
    let mut canvas = Canvas::new(SIZE, SIZE + 40.0);
    canvas.bold((EDGE, 30.0), 18.0, title);
    if traces.len() > 1 {
        let mut names = Vec::new();
        for trace in traces {
            names.push(trace.name);
        }
        canvas.legend(EDGE, 48.0, &names);
    }
    let across = Scale { low: -REACH, high: REACH, from: EDGE, to: SIZE - 20.0 };
    let size = across.to - across.from;
    let up = Scale { low: -REACH, high: REACH, from: 70.0 + size, to: 70.0 };
    let middle = (across.at(0.0), up.at(0.0));
    for mark in ticks(-REACH, REACH, 6.0) {
        let colour = if mark == 0.0 { AXIS } else { GRID };
        canvas.line((across.from, up.at(mark)), (across.to, up.at(mark)), colour, 1.0);
        canvas.line((across.at(mark), up.from), (across.at(mark), up.to), colour, 1.0);
        canvas.words((across.from - 8.0, up.at(mark) + 4.0), 11.0, QUIET_INK, Anchor::End, &tick_text(mark, 0.5));
        canvas.words((across.at(mark), up.from + 17.0), 11.0, QUIET_INK, Anchor::Middle, &tick_text(0.0 - mark, 0.5));
    }
    canvas.ring(middle, across.at(1.0) - middle.0, AXIS);
    canvas.words((middle.0 + 5.0, up.at(1.0) - 5.0), 11.0, QUIET_INK, Anchor::Start, "1 g");
    canvas.words((across.to, up.from + 34.0), 11.0, QUIET_INK, Anchor::End, "Acceleration to the left, g");
    canvas.words((across.from, 64.0), 12.0, INK, Anchor::Start, "Acceleration forwards, g");
    for (i, trace) in traces.iter().enumerate() {
        let every = trace.samples.len() / MOST_DOTS + 1;
        for (k, sample) in trace.samples.iter().enumerate() {
            let at = (across.held(-smooth(trace.samples, k, Channel::Left)), up.held(smooth(trace.samples, k, Channel::Forward)));
            if k % every == 0 && sample.get(Channel::Left).is_finite() {
                canvas.dot(at, 2.0, SERIES[i % 3], 0.35);
            }
        }
    }
    canvas.finish()
}

/// The mean of a few neighbours, since a wheel that hops shakes the body.
fn smooth(samples: &[Sample], at: usize, channel: Channel) -> f64 {
    let (from, to) = (at.max(2) - 2, (at + 3).min(samples.len()));
    let mut sum = 0.0;
    for sample in &samples[from..to] {
        sum += sample.get(channel);
    }
    sum / (to - from) as f64
}
