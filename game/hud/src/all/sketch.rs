//! A piece of the track, large, for the review of an exercise: where time was won and lost, and where two cars braked.

use super::gauges::{AMBER, BLUE, CORNER, DARK, GREEN, INK, PANEL, QUIET};
use super::Hud;
use canvas::{Align, Area, Canvas, Colour, Grid, Map};
use math::{clamp, Vec3};
use tb_types::Quad;

#[derive(Clone, Debug, PartialEq)]
pub struct Sketch {
    /// Points of the piece's centreline, evenly spaced, in the direction of driving.
    pub line: Vec<Vec3>,
    /// In the order of driving.
    pub stretches: Vec<SketchStretch>,
    /// Where each of the two began to brake, as shares of the piece. `None` if that was before it or not at all.
    pub own: Option<f64>,
    pub other: Option<f64>,
    /// What the two marks mean, below the picture.
    pub own_text: String,
    pub other_text: String,
}

/// From the end of the one before to its own.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchStretch {
    pub name: String,
    /// Where it ends, as a share of the piece.
    pub to: f64,
    /// In ticks, below 0 if they were won. `None` if nobody knows.
    pub lost: Option<f64>,
    /// Such as the speeds there.
    pub detail: String,
}

/// Less than this is no difference, in ticks.
const NOTHING: f64 = 20.0;
/// Around the line, for the names beside it.
const ROOM: f64 = 62.0;
const LINE: f64 = 5.0;
const LEGEND: f64 = 58.0;
const NAME: f64 = 15.0;
const DETAIL: f64 = 12.0;
const ROW: f64 = 21.0;
/// The smallest picture that is of any use, in pixels.
const LEAST: f64 = 260.0;
const TRIES: usize = 24;

fn colour_of(lost: Option<f64>) -> Colour {
    match lost {
        Some(lost) if lost > NOTHING => AMBER,
        Some(lost) if lost < -NOTHING => GREEN,
        Some(_) => INK,
        None => QUIET,
    }
}

/// Such as `+0.12 s`.
pub fn lost_text(lost: f64) -> String {
    let hundredths = (0.1 * lost).round();
    format!("{}{:.2} s", if hundredths > 0.0 { "+" } else if hundredths < 0.0 { "-" } else { "" }, hundredths.abs() * 0.01)
}

fn shared(a: &Area, b: &Area) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

impl Hud {
    /// In this part of a window of `size`, in pixels. Nothing if that is too small or the piece has no extent.
    pub fn sketch(&self, sketch: &Sketch, place: Area, size: (u32, u32)) -> Vec<Quad> {
        let mut canvas = Canvas::new(&self.sheet, self.letters, size.0 as f64, size.1 as f64);
        if place.w >= LEAST && place.h >= LEAST {
            draw(&mut canvas, sketch, place, size.1 as f64);
        }
        canvas.into_quads()
    }
}

fn draw(canvas: &mut Canvas<'_>, sketch: &Sketch, place: Area, height: f64) {
    // A map's line is closed, so this one goes there and back.
    let there = sketch.line.iter().copied();
    let outline: Vec<Vec3> = there.clone().chain(there.rev().skip(1)).collect();
    let Some(map) = Map::with_line(&outline, LINE) else { return };
    // Of the texts, and of the picture.
    let scale = clamp(height / 1080.0, 0.6, 2.0);
    let (wide, high) = (place.w / scale, place.h / scale);
    let zoom = ((wide - 2.0 * ROOM) / map.width.max(1.0)).min((high - 2.0 * ROOM - LEGEND) / map.height.max(1.0)).min(3.6);
    if !(zoom > 0.1) {
        return;
    }
    let grid = Grid { x: place.x, y: place.y, scale };
    canvas.panel(place, scale * CORNER, PANEL);
    let left = place.x + 0.5 * scale * (wide - zoom * map.width);
    let top = place.y + 0.5 * scale * (high - LEGEND - zoom * map.height);
    let zoom = scale * zoom;
    // Of all dashes, the first half goes there.
    let count = map.line.len().div_ceil(2);
    let point = |share: f64| {
        let dash = map.line[((clamp(share, 0.0, 1.0) * count as f64) as usize).min(count - 1)];
        (left + zoom * dash.x, top + zoom * dash.y)
    };
    let mut taken = Vec::new();
    for (i, dash) in map.line.iter().take(count).enumerate() {
        let share = (i as f64 + 0.5) / count as f64;
        let stretch = sketch.stretches.iter().find(|stretch| share <= stretch.to).or(sketch.stretches.last());
        let (x, y) = (left + zoom * dash.x, top + zoom * dash.y);
        canvas.dash(x, y, dash.way, zoom * LINE, colour_of(stretch.and_then(|stretch| stretch.lost)));
        let half = 0.75 * zoom * LINE;
        taken.push(Area { x: x - half, y: y - half, w: 2.0 * half, h: 2.0 * half });
    }
    let ends = sketch.stretches.iter().take(sketch.stretches.len().saturating_sub(1)).map(|stretch| stretch.to);
    for (x, y) in ends.map(point) {
        canvas.disc(x, y, 0.35 * zoom * LINE, DARK);
    }
    for (share, colour) in [(sketch.other, BLUE), (sketch.own, INK)] {
        if let Some((x, y)) = share.map(point) {
            canvas.disc(x, y, 0.95 * zoom * LINE, DARK);
            canvas.disc(x, y, 0.7 * zoom * LINE, colour);
        }
    }

    let inside = Area { h: place.h - scale * LEGEND, ..place };
    let start = [(String::from("START"), scale * DETAIL, QUIET)];
    label(canvas, &start, point(0.0), &inside, scale, &mut taken);
    let mut from = 0.0;
    for stretch in &sketch.stretches {
        let middle = point(0.5 * (from + stretch.to));
        from = stretch.to;
        let mut lines = vec![(stretch.name.clone(), scale * NAME, INK)];
        lines.extend(stretch.lost.map(|lost| (lost_text(lost), scale * NAME, colour_of(Some(lost)))));
        if !stretch.detail.is_empty() {
            lines.push((stretch.detail.clone(), scale * DETAIL, QUIET));
        }
        label(canvas, &lines, middle, &inside, scale, &mut taken);
    }

    // A mark that isn't there needs no words.
    let marks = [(sketch.own, &sketch.own_text, INK), (sketch.other, &sketch.other_text, BLUE)];
    for (i, (_, text, colour)) in marks.into_iter().filter(|mark| mark.0.is_some()).enumerate() {
        let down = high - LEGEND + 14.0 + 24.0 * i as f64;
        canvas.disc(grid.across(26.0), grid.down(down), scale * 6.0, colour);
        let capital = canvas.fitting(text, scale * DETAIL, scale * (wide - 60.0));
        canvas.text(grid.across(42.0), grid.down(down + 5.0), Align::Left, capital, text, INK);
    }
}

/// Texts below each other, as near to `point` as there is room for them.
fn label(canvas: &mut Canvas<'_>, lines: &[(String, f64, Colour)], point: (f64, f64), inside: &Area, scale: f64, taken: &mut Vec<Area>) {
    let wide = lines.iter().map(|(text, capital, _)| canvas.measure(text, *capital)).fold(0.0, f64::max) + 8.0 * scale;
    let high = scale * (ROW * lines.len() as f64 + 4.0);
    let mut best: Option<(f64, Area)> = None;
    for away in [24.0, 44.0, 70.0, 110.0] {
        for i in 0..TRIES {
            let angle = 2.0 * std::f64::consts::PI * i as f64 / TRIES as f64;
            // From the point to the nearest edge of the text.
            let (x, y) = (angle.cos(), angle.sin());
            let place = Area {
                x: point.0 + x * (scale * away + 0.5 * wide) - 0.5 * wide,
                y: point.1 + y * (scale * away + 0.5 * high) - 0.5 * high,
                w: wide,
                h: high,
            };
            let is_inside = place.x >= inside.x && place.y >= inside.y && place.x + place.w <= inside.x + inside.w && place.y + place.h <= inside.y + inside.h;
            if !is_inside {
                continue;
            }
            let covered = taken.iter().filter(|other| shared(&place, other)).count();
            let cost = 1000.0 * covered as f64 + away;
            if best.as_ref().is_none_or(|(least, _)| cost < *least) {
                best = Some((cost, place));
            }
        }
    }
    let Some((_, place)) = best else { return };
    for (i, (text, capital, colour)) in lines.iter().enumerate() {
        let baseline = (place.y + scale * (ROW * (i + 1) as f64 - 3.0)).round();
        canvas.text((place.x + 0.5 * wide).round(), baseline, Align::Centre, *capital, text, *colour);
    }
    taken.push(place);
}
