//! An SVG picture as text, and the axes of a plot.

use math::{clamp, divide_or};

pub(super) const INK: &str = "#191919";
pub(super) const QUIET_INK: &str = "#666666";
pub(super) const SURFACE: &str = "#ffffff";
pub(super) const GRID: &str = "#e7e7e7";
pub(super) const AXIS: &str = "#c2c2c2";
/// The first four series, in an order that also those who confuse colours can tell apart.
pub(super) const SERIES: [&str; 4] = ["#257de0", "#f47230", "#00b894", "#f2a600"];

/// Where a text ends or begins.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Anchor {
    Start,
    Middle,
    End,
}

pub(super) struct Canvas {
    text: String,
}

/// So that a number that isn't finite can't spoil the picture.
fn n(x: f64) -> String {
    format!("{:.1}", math::clamp_finite(x, -1e5, 1e5))
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

impl Canvas {
    pub(super) fn new(width: f64, height: f64) -> Canvas {
        let (w, h) = (n(width), n(height));
        Canvas {
            text: format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" \
                 font-family=\"system-ui, -apple-system, 'Segoe UI', sans-serif\">\n\
                 <rect width=\"{w}\" height=\"{h}\" fill=\"{SURFACE}\"/>\n"
            ),
        }
    }

    pub(super) fn finish(mut self) -> String {
        self.text.push_str("</svg>\n");
        self.text
    }

    pub(super) fn line(&mut self, from: (f64, f64), to: (f64, f64), colour: &str, width: f64) {
        self.text.push_str(&format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{colour}\" stroke-width=\"{}\"/>\n",
            n(from.0), n(from.1), n(to.0), n(to.1), n(width)
        ));
    }

    pub(super) fn dashed(&mut self, from: (f64, f64), to: (f64, f64)) {
        self.text.push_str(&format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{QUIET_INK}\" stroke-width=\"1.5\" \
             stroke-dasharray=\"6 4\"/>\n",
            n(from.0), n(from.1), n(to.0), n(to.1)
        ));
    }

    pub(super) fn rect(&mut self, x: f64, y: f64, width: f64, height: f64, colour: &str) {
        self.text.push_str(&format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{colour}\"/>\n",
            n(x), n(y), n(width.max(0.0)), n(height.max(0.0))
        ));
    }

    pub(super) fn dot(&mut self, at: (f64, f64), radius: f64, colour: &str, opacity: f64) {
        self.text.push_str(&format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{colour}\" fill-opacity=\"{opacity:.2}\"/>\n",
            n(at.0), n(at.1), n(radius)
        ));
    }

    pub(super) fn ring(&mut self, at: (f64, f64), radius: f64, colour: &str) {
        self.text.push_str(&format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"1\"/>\n",
            n(at.0), n(at.1), n(radius)
        ));
    }

    /// A line through points, which breaks where one isn't finite.
    pub(super) fn path(&mut self, points: &[(f64, f64)], colour: &str, width: f64) {
        self.shape(points, false, &format!("fill=\"none\" stroke=\"{colour}\" stroke-width=\"{}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"", n(width)));
    }

    /// A closed area.
    pub(super) fn area(&mut self, points: &[(f64, f64)], colour: &str) {
        self.shape(points, true, &format!("fill=\"{colour}\" fill-rule=\"evenodd\""));
    }

    fn shape(&mut self, points: &[(f64, f64)], is_closed: bool, style: &str) {
        let mut way = String::new();
        let mut is_down = false;
        for (x, y) in points {
            if !x.is_finite() || !y.is_finite() {
                is_down = false;
                continue;
            }
            way.push_str(if is_down { "L" } else { "M" });
            way.push_str(&n(*x));
            way.push(' ');
            way.push_str(&n(*y));
            is_down = true;
        }
        if way.is_empty() {
            return;
        }
        if is_closed {
            way.push('Z');
        }
        self.text.push_str(&format!("<path d=\"{way}\" {style}/>\n"));
    }

    pub(super) fn words(&mut self, at: (f64, f64), size: f64, colour: &str, anchor: Anchor, text: &str) {
        self.write(at, size, colour, anchor, "", text);
    }

    pub(super) fn bold(&mut self, at: (f64, f64), size: f64, text: &str) {
        self.write(at, size, INK, Anchor::Start, " font-weight=\"600\"", text);
    }

    fn write(&mut self, at: (f64, f64), size: f64, colour: &str, anchor: Anchor, more: &str, text: &str) {
        let anchor = match anchor {
            Anchor::Start => "start",
            Anchor::Middle => "middle",
            Anchor::End => "end",
        };
        self.text.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"{colour}\" text-anchor=\"{anchor}\"{more}>{}</text>\n",
            n(at.0), n(at.1), n(size), escaped(text)
        ));
    }

    /// A short line of each series' colour with its name, from `x` to the right.
    pub(super) fn legend(&mut self, x: f64, y: f64, names: &[&str]) {
        let mut x = x;
        for (i, name) in names.iter().enumerate() {
            self.line((x, y - 4.0), (x + 18.0, y - 4.0), SERIES[i % SERIES.len()], 3.0);
            self.words((x + 24.0, y), 12.0, INK, Anchor::Start, name);
            x += 24.0 + 6.8 * name.chars().count() as f64 + 22.0;
        }
    }
}

/// From a range of values to a range of pixels.
#[derive(Clone, Copy)]
pub(super) struct Scale {
    pub(super) low: f64,
    pub(super) high: f64,
    pub(super) from: f64,
    pub(super) to: f64,
}

impl Scale {
    pub(super) fn at(&self, value: f64) -> f64 {
        self.from + (self.to - self.from) * divide_or(value - self.low, self.high - self.low, 0.0)
    }

    /// Not beyond its ends. NaN stays one.
    pub(super) fn held(&self, value: f64) -> f64 {
        if value.is_finite() { self.at(clamp(value, self.low, self.high)) } else { f64::NAN }
    }
}

/// Round numbers from `low` to `high`, about `count` of them.
pub(super) fn ticks(low: f64, high: f64, count: f64) -> Vec<f64> {
    let mut ticks = Vec::new();
    let span = high - low;
    if !(span > 0.0) || !span.is_finite() || !low.is_finite() {
        return ticks;
    }
    let rough = span / count.max(1.0);
    let mut unit = 1e-6;
    while unit * 10.0 <= rough && unit < 1e9 {
        unit *= 10.0;
    }
    let mut step = 10.0 * unit;
    for multiple in [1.0, 2.0, 5.0] {
        if multiple * unit >= rough {
            step = multiple * unit;
            break;
        }
    }
    let first = (low / step - 1e-9).ceil();
    for i in 0..100 {
        let tick = (first + i as f64) * step;
        if tick > high + 1e-9 * step {
            break;
        }
        ticks.push(if tick == 0.0 { 0.0 } else { tick });
    }
    ticks
}

/// A number on an axis whose neighbours are `step` away.
pub(super) fn tick_text(value: f64, step: f64) -> String {
    let digits = if step >= 1.0 {
        0
    } else if step >= 0.1 {
        1
    } else if step >= 0.01 {
        2
    } else {
        3
    };
    let plain = format!("{value:.digits$}");
    let (sign, digits) = match plain.strip_prefix('-') {
        Some(rest) => ("\u{2212}", String::from(rest)),
        None => ("", plain),
    };
    // Thousands are kept apart by a comma.
    if digits.len() > 3 && !digits.contains('.') && digits.len() < 7 {
        let (head, tail) = digits.split_at(digits.len() - 3);
        return format!("{sign}{head},{tail}");
    }
    format!("{sign}{digits}")
}

/// Leaves out what a picture can't show: of the points in each `width` pixels it keeps the first, the lowest, the
/// highest and the last.
pub(super) fn thinned(points: &[(f64, f64)], width: f64) -> Vec<(f64, f64)> {
    let mut kept = Vec::new();
    let mut from = 0;
    while from < points.len() {
        let mut to = from;
        let (mut low, mut high) = (from, from);
        while to < points.len() && points[to].1.is_finite() && (points[to].0 - points[from].0).abs() < width {
            if points[to].1 < points[low].1 {
                low = to;
            }
            if points[to].1 > points[high].1 {
                high = to;
            }
            to += 1;
        }
        if to == from {
            // It isn't finite.
            kept.push(points[from]);
            from += 1;
            continue;
        }
        let mut last = usize::MAX;
        for i in [from, low.min(high), low.max(high), to - 1] {
            if i != last {
                kept.push(points[i]);
            }
            last = i;
        }
        from = to;
    }
    kept
}
