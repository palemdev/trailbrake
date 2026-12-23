//! Channels below each other over one axis, which is the distance or the time.

use tb_types::{KMH_PER_M_S, RPM_PER_RAD_S};

use super::canvas::{thinned, tick_text, ticks, Anchor, Canvas, Scale, AXIS, GRID, INK, QUIET_INK, SERIES};
use super::laps::time_difference;
use super::sample::{Channel, Sample};

/// The samples of one lap, with its name.
#[derive(Clone, Copy)]
pub struct Trace<'a> {
    pub name: &'a str,
    pub samples: &'a [Sample],
}

/// One plot of a column of them.
#[derive(Clone, Copy, Debug)]
pub struct Strip<'a> {
    pub title: &'a str,
    pub channel: Channel,
    /// Multiplies the channel, to get to the unit in the title.
    pub scale: f64,
    /// The axis reaches at least from the first to the second.
    pub low: f64,
    pub high: f64,
    /// And never beyond these. A value outside of them runs along the edge.
    pub least: f64,
    pub most: f64,
    /// In pixels.
    pub height: f64,
    /// A value to draw as a dashed line, with its name.
    pub limit: Option<(f64, &'a str)>,
}

/// A place along the lap that gets a number above the plots.
#[derive(Clone, Debug)]
pub struct Corner {
    pub name: String,
    pub distance: f64,
}

const WIDTH: f64 = 1400.0;
const LEFT: f64 = 64.0;
const RIGHT: f64 = 24.0;
/// Above the first strip, and between two of them for a title.
const HEAD: f64 = 92.0;
const GAP: f64 = 30.0;
const FOOT: f64 = 44.0;

pub(super) const DEGREES: f64 = 180.0 / std::f64::consts::PI;

const fn strip(title: &'static str, channel: Channel, scale: f64, range: (f64, f64), height: f64) -> Strip<'static> {
    Strip { title, channel, scale, low: range.0, high: range.1, least: f64::MIN, most: f64::MAX, height, limit: None }
}

/// The usual channels of a lap.
fn usual() -> Vec<Strip<'static>> {
    vec![
        strip("Speed, km/h", Channel::Speed, KMH_PER_M_S, (0.0, 100.0), 190.0),
        strip("Throttle, %", Channel::Throttle, 100.0, (0.0, 100.0), 60.0),
        strip("Brake, %", Channel::Brake, 100.0, (0.0, 100.0), 60.0),
        strip("Steering, % of lock, left is up", Channel::Steering, 100.0, (-20.0, 20.0), 90.0),
        strip("Gear", Channel::Gear, 1.0, (1.0, 6.0), 70.0),
        strip("Engine speed, rpm", Channel::EngineSpeed, RPM_PER_RAD_S, (2000.0, 8000.0), 70.0),
        strip("Acceleration to the left, g", Channel::Left, 1.0, (-1.0, 1.0), 100.0),
        strip("Acceleration forwards, g", Channel::Forward, 1.0, (-1.0, 0.5), 100.0),
        Strip {
            limit: Some((1.0, "peak")),
            most: 2.0,
            ..strip("Grip used, by load", Channel::GripUsed, 1.0, (0.0, 1.2), 90.0)
        },
        Strip {
            least: -10.0,
            most: 10.0,
            ..strip("Understeer, front less rear slip angle in degrees", Channel::Understeer, DEGREES, (-3.0, 3.0), 90.0)
        },
        strip("Offset from the centreline, m, left is up", Channel::Offset, 1.0, (-5.0, 5.0), 80.0),
        strip("Throttle that traction control allows, %", Channel::ThrottleCap, 100.0, (0.0, 100.0), 50.0),
        strip("Brake that ABS allows, least of the wheels, %", Channel::BrakeCap, 100.0, (0.0, 100.0), 50.0),
    ]
}

/// One lap or a few of them in all their usual channels. `axis` is as in `strips`.
pub fn overview(title: &str, traces: &[Trace], axis: Channel, corners: &[Corner]) -> String {
    strips(title, traces, axis, &usual(), corners)
}

/// Any channels. `axis` has to grow along each trace, as `Channel::Distance` and `Channel::LapTime` do, and `corners`
/// only show by the distance. At most four traces have a colour of their own.
pub fn strips(title: &str, traces: &[Trace], axis: Channel, rows: &[Strip], corners: &[Corner]) -> String {
    let mut page = Page::new(title, traces, axis, rows_height(rows), corners);
    for row in rows {
        page.row(row, &lines_of(traces, axis, row));
    }
    page.finish()
}

/// Two laps over each other, with the time that the first one loses to the second.
pub fn comparison(title: &str, lap: Trace, reference: Trace, corners: &[Corner]) -> String {
    let all = usual();
    let rows = [all[0], all[1], all[2], all[3], all[10]];
    let late = time_difference(lap.samples, reference.samples);
    let heading = format!("Time that \u{201c}{}\u{201d} is behind \u{201c}{}\u{201d}, s", lap.name, reference.name);
    let difference = strip("", Channel::LapTime, 1.0, (-0.1, 0.1), 110.0);
    let difference = Strip { title: &heading, ..difference };
    let traces = [lap, reference];
    let mut page =
        Page::new(title, &traces, Channel::Distance, rows_height(&rows) + difference.height + GAP, corners);
    let mut line = Vec::with_capacity(late.len());
    for (sample, late) in lap.samples.iter().zip(&late) {
        line.push((sample.get(Channel::Distance), *late));
    }
    page.row(&rows[0], &lines_of(&traces, Channel::Distance, &rows[0]));
    page.row(&difference, &[line]);
    for row in &rows[1..] {
        page.row(row, &lines_of(&traces, Channel::Distance, row));
    }
    page.finish()
}

fn lines_of(traces: &[Trace], axis: Channel, row: &Strip) -> Vec<Vec<(f64, f64)>> {
    let mut lines = Vec::with_capacity(traces.len());
    for trace in traces {
        let mut line = Vec::with_capacity(trace.samples.len());
        for sample in trace.samples {
            line.push((sample.get(axis), sample.get(row.channel) * row.scale));
        }
        lines.push(line);
    }
    lines
}

fn rows_height(rows: &[Strip]) -> f64 {
    let mut height = 0.0;
    for row in rows {
        height += row.height + GAP;
    }
    height
}

struct Page {
    canvas: Canvas,
    x: Scale,
    grid: Vec<f64>,
    /// Pixels of the corners' lines.
    corners: Vec<f64>,
    /// Where the next strip begins.
    y: f64,
    axis: Channel,
}

impl Page {
    fn new(title: &str, traces: &[Trace], axis: Channel, height: f64, corners: &[Corner]) -> Page {
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        for trace in traces {
            for sample in trace.samples {
                let x = sample.get(axis);
                if x.is_finite() {
                    (low, high) = (low.min(x), high.max(x));
                }
            }
        }
        if !(high > low) {
            (low, high) = (0.0, 1.0);
        }
        let x = Scale { low, high, from: LEFT, to: WIDTH - RIGHT };
        let mut canvas = Canvas::new(WIDTH, HEAD + height + FOOT - GAP);
        canvas.bold((LEFT, 30.0), 18.0, title);
        if traces.len() > 1 {
            let mut names = Vec::new();
            for trace in traces {
                names.push(trace.name);
            }
            canvas.legend(LEFT, 52.0, &names);
        }
        let mut places = Vec::new();
        if axis == Channel::Distance {
            let mut last = f64::MIN;
            for corner in corners {
                let at = x.at(corner.distance);
                if corner.distance >= low && corner.distance <= high {
                    places.push(at);
                    // Numbers of corners that are close together would lie on each other.
                    let at = at.max(last + 15.0);
                    canvas.words((at, HEAD - 22.0), 12.0, INK, Anchor::Middle, &corner.name);
                    last = at;
                }
            }
        }
        Page { canvas, x, grid: ticks(low, high, 12.0), corners: places, y: HEAD, axis }
    }

    fn row(&mut self, strip: &Strip, lines: &[Vec<(f64, f64)>]) {
        let (top, bottom) = (self.y, self.y + strip.height);
        let (mut low, mut high) = (strip.low, strip.high);
        for line in lines {
            for (_, value) in line {
                if value.is_finite() {
                    (low, high) = (low.min(*value), high.max(*value));
                }
            }
        }
        let (low, high) = (low.max(strip.least), high.min(strip.most));
        let y = Scale { low, high, from: bottom, to: top };
        let marks = ticks(low, high, (strip.height / 22.0).max(3.0));
        let step = if marks.len() > 1 { marks[1] - marks[0] } else { 1.0 };
        for corner in &self.corners {
            self.canvas.line((*corner, top), (*corner, bottom), GRID, 1.0);
        }
        for mark in &marks {
            let colour = if *mark == 0.0 { AXIS } else { GRID };
            self.canvas.line((LEFT, y.at(*mark)), (WIDTH - RIGHT, y.at(*mark)), colour, 1.0);
            let text = tick_text(*mark, step);
            self.canvas.words((LEFT - 8.0, y.at(*mark) + 4.0), 11.0, QUIET_INK, Anchor::End, &text);
        }
        if let Some((limit, name)) = strip.limit {
            self.canvas.dashed((LEFT, y.at(limit)), (WIDTH - RIGHT, y.at(limit)));
            self.canvas.words((WIDTH - RIGHT, y.at(limit) - 5.0), 11.0, QUIET_INK, Anchor::End, name);
        }
        for i in 0..lines.len() {
            // The first line is the one that counts, so it lies on top.
            let own = lines.len() - 1 - i;
            let mut points = Vec::with_capacity(lines[own].len());
            let mut before = f64::MIN;
            for (at, value) in &lines[own] {
                // A jump back begins another round.
                if *at < before - 0.5 * (self.x.high - self.x.low) {
                    points.push((f64::NAN, f64::NAN));
                }
                before = *at;
                points.push((self.x.held(*at), y.held(*value)));
            }
            let width = if lines.len() > 1 { 1.5 } else { 1.8 };
            self.canvas.path(&thinned(&points, 1.0), SERIES[own % SERIES.len()], width);
        }
        self.canvas.words((LEFT, top - 8.0), 12.0, INK, Anchor::Start, strip.title);
        self.y = bottom + GAP;
    }

    fn finish(mut self) -> String {
        let bottom = self.y - GAP;
        let step = if self.grid.len() > 1 { self.grid[1] - self.grid[0] } else { 1.0 };
        for mark in &self.grid {
            let at = self.x.at(*mark);
            self.canvas.line((at, bottom), (at, bottom + 5.0), AXIS, 1.0);
            self.canvas.words((at, bottom + 19.0), 11.0, QUIET_INK, Anchor::Middle, &tick_text(*mark, step));
        }
        let name = match self.axis {
            Channel::Distance => "Distance along the centreline, m",
            Channel::LapTime => "Time in the lap, s",
            _ => "Time, s",
        };
        self.canvas.words((WIDTH - RIGHT, bottom + 36.0), 11.0, QUIET_INK, Anchor::End, name);
        self.canvas.finish()
    }
}
