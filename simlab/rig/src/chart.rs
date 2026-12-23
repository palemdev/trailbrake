//! Line charts as SVG, with the same numbers as CSV.

use std::fmt::Write;

const WIDTH: f64 = 820.0;
const HEIGHT: f64 = 480.0;
const LEFT: f64 = 78.0;
const RIGHT: f64 = 24.0;
const TOP: f64 = 84.0;
const BOTTOM: f64 = 56.0;

/// Neighbours in this order can be told apart without colour vision too. Each thing keeps its colour in all charts.
const COLOURS: [&str; 6] = ["#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17"];
const INK: &str = "#191919";
const SOFT_INK: &str = "#666666";
const GRID: &str = "#e4e4e4";

#[derive(Clone, Copy, PartialEq)]
pub enum Stroke {
    /// A place in `COLOURS`.
    Line(usize),
    Dashed(usize),
    /// Grey and dashed, for a limit or a rule.
    Rule,
}

pub struct Series {
    pub name: String,
    pub stroke: Stroke,
    pub points: Vec<(f64, f64)>,
}

impl Series {
    pub fn new(name: &str, stroke: Stroke) -> Series {
        Series { name: name.to_string(), stroke, points: Vec::new() }
    }

    pub fn add(&mut self, x: f64, y: f64) {
        self.points.push((x, y));
    }
}

pub struct Chart {
    /// Of the files.
    pub name: &'static str,
    pub title: String,
    pub x: &'static str,
    pub y: &'static str,
    pub series: Vec<Series>,
}

/// One axis: the range of the numbers, and the distance between two grid lines.
#[derive(Clone, Copy)]
struct Scale {
    low: f64,
    high: f64,
    step: f64,
}

impl Scale {
    /// Whole steps of 1, 2 or 5 times a power of ten around the numbers.
    fn around(low: f64, high: f64) -> Scale {
        let span = (high - low).max(1e-9);
        let mut step = 1e-9;
        let mut next = [2.0, 2.5, 2.0].iter().cycle();
        while span / step > 8.0 {
            step *= next.next().unwrap_or(&2.0);
        }
        Scale { low: (low / step + 0.01).floor() * step, high: (high / step - 0.01).ceil() * step, step }
    }

    fn share(&self, value: f64) -> f64 {
        (value - self.low) / (self.high - self.low).max(1e-12)
    }

    fn lines(&self) -> Vec<f64> {
        let count = ((self.high - self.low) / self.step + 0.5) as i32;
        (0..count + 1).map(|i| self.low + i as f64 * self.step).collect()
    }

    fn label(&self, value: f64) -> String {
        let value = if value.abs() < 1e-6 * self.step { 0.0 } else { value };
        if self.step >= 0.999 {
            format!("{value:.0}")
        } else if self.step >= 0.0999 {
            format!("{value:.1}")
        } else {
            format!("{value:.2}")
        }
    }
}

impl Chart {
    pub fn new(name: &'static str, title: &str, x: &'static str, y: &'static str, series: Vec<Series>) -> Chart {
        Chart { name, title: title.to_string(), x, y, series }
    }

    /// One line for each point.
    pub fn csv(&self) -> String {
        let mut text = format!("series,{},{}\n", quoted(self.x), quoted(self.y));
        for series in &self.series {
            for (x, y) in &series.points {
                let _ = writeln!(text, "{},{x},{y}", quoted(&series.name));
            }
        }
        text
    }

    /// The scales of both axes. The vertical one always has 0 in it.
    fn scales(&self) -> (Scale, Scale) {
        let mut x_range = (f64::MAX, f64::MIN);
        let mut y_range = (0.0f64, 0.0f64);
        for series in &self.series {
            for (x, y) in &series.points {
                x_range = (x_range.0.min(*x), x_range.1.max(*x));
                y_range = (y_range.0.min(*y), y_range.1.max(*y));
            }
        }
        if !(x_range.0 <= x_range.1) {
            x_range = (0.0, 1.0);
        }
        (Scale::around(x_range.0, x_range.1), Scale::around(y_range.0, y_range.1))
    }

    pub fn svg(&self) -> String {
        let (x_scale, y_scale) = self.scales();
        let x_at = |value: f64| LEFT + x_scale.share(value) * (WIDTH - LEFT - RIGHT);
        let y_at = |value: f64| HEIGHT - BOTTOM - y_scale.share(value) * (HEIGHT - TOP - BOTTOM);
        let mut text = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {WIDTH} {HEIGHT}\" width=\"{WIDTH}\" \
             height=\"{HEIGHT}\" font-family=\"sans-serif\" font-size=\"13\">\n\
             <rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n"
        );
        written(&mut text, 16.0, 26.0, "start", INK, "font-size=\"17\" font-weight=\"600\"", &self.title);
        for value in x_scale.lines() {
            let x = x_at(value);
            line(&mut text, (x, TOP), (x, HEIGHT - BOTTOM), GRID);
            written(&mut text, x, HEIGHT - BOTTOM + 18.0, "middle", SOFT_INK, "", &x_scale.label(value));
        }
        for value in y_scale.lines() {
            let y = y_at(value);
            line(&mut text, (LEFT, y), (WIDTH - RIGHT, y), GRID);
            written(&mut text, LEFT - 8.0, y + 4.0, "end", SOFT_INK, "", &y_scale.label(value));
        }
        line(&mut text, (LEFT, y_at(0.0)), (WIDTH - RIGHT, y_at(0.0)), SOFT_INK);
        written(&mut text, 0.5 * (LEFT + WIDTH - RIGHT), HEIGHT - 14.0, "middle", INK, "", self.x);
        let middle = 0.5 * (TOP + HEIGHT - BOTTOM);
        written(&mut text, 18.0, middle, "middle", INK, &format!("transform=\"rotate(-90 18 {middle:.1})\""), self.y);
        let mut legend = 16.0;
        for series in &self.series {
            let look = look(series.stroke);
            if self.series.len() > 1 {
                let _ = writeln!(text, "<path d=\"M{legend:.1} 50h24\" {look}/>");
                written(&mut text, legend + 30.0, 54.0, "start", INK, "", &series.name);
                legend += 50.0 + 6.7 * series.name.chars().count() as f64;
            }
            let mut path = String::new();
            for (x, y) in &series.points {
                let letter = if path.is_empty() { 'M' } else { 'L' };
                let _ = write!(path, "{letter}{:.1} {:.1}", x_at(*x), y_at(*y));
            }
            let _ = writeln!(text, "<path d=\"{path}\" {look}/>");
        }
        text.push_str("</svg>\n");
        text
    }
}

fn look(stroke: Stroke) -> String {
    let (colour, dashes) = match stroke {
        Stroke::Line(i) => (COLOURS[i % COLOURS.len()], ""),
        Stroke::Dashed(i) => (COLOURS[i % COLOURS.len()], " stroke-dasharray=\"7 4\""),
        Stroke::Rule => (SOFT_INK, " stroke-dasharray=\"3 3\""),
    };
    format!("fill=\"none\" stroke=\"{colour}\" stroke-width=\"2\" stroke-linejoin=\"round\"{dashes}")
}

fn line(text: &mut String, from: (f64, f64), to: (f64, f64), colour: &str) {
    let _ = writeln!(
        text,
        "<path d=\"M{:.1} {:.1}L{:.1} {:.1}\" stroke=\"{colour}\" stroke-width=\"1\"/>",
        from.0, from.1, to.0, to.1
    );
}

fn written(text: &mut String, x: f64, y: f64, anchor: &str, colour: &str, more: &str, words: &str) {
    let words = words.replace('&', "&amp;").replace('<', "&lt;");
    let _ = writeln!(text, "<text x=\"{x:.1}\" y=\"{y:.1}\" text-anchor=\"{anchor}\" fill=\"{colour}\" {more}>{words}</text>");
}

fn quoted(word: &str) -> String {
    if word.contains(',') { format!("\"{word}\"") } else { word.to_string() }
}
