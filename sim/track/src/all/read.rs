//! The track's file, in the format of `tb_text`. docs/M1B.md has its sections and columns.
//!
//! It is read in two passes. The first one takes the numbers, and `tb_text` tells of what is malformed, missing or
//! unknown. The second one builds the track and stops at the first thing that makes no sense.

use super::Track;
use super::bumps::Bumps;
use super::land::Land;
use super::line::{Cubic, Line, Piece, closed_cubics, length_of, rooms};
use super::parts::{Forest, Stand};
use super::range::{Range, Touching};
use super::ribs::Ribs;
use super::surface::{Ground, Kerb, Strip};
use super::walls::{self, Wall, Walls};
use super::water::{Pool, Wetness};
use math::{Spline, blend, smooth_step, vec3};
use tb_text::{Reader, Row, TextError};
use tb_types::{SurfaceKind, TrackInfo};

/// How far beside the asphalt the road's shape goes over into the land's, at most, in m.
const RUN: f64 = 15.0;
/// This much of the way to the next stretch, or to the middle of a bend, may be used.
const USED: f64 = 0.85;
/// Beside the asphalt and its kerb, there has to be so much ground in m before the next stretch's half begins.
const VERGE: f64 = 0.5;
/// A distance may be this much beyond the lap's end, since other programs measure it a little differently, in m. Two
/// walls with a gap below this are one, and a range that misses less of the lap is the whole lap.
const SLACK: f64 = 1.0;
/// Ranges are written with rounded distances, so one that ends this near to the start line, in m, reaches it.
const ROUNDING: f64 = 0.1;

/// Higher ribs let the wheels of a fast car leave the ground, in m.
const HIGHEST_RIBS: f64 = 0.015;
/// Their height divided by their pitch. A rib is no steeper than three times that.
const STEEPEST_RIBS: f64 = 1.0 / 30.0;
/// In m. At 240 km/h a car crosses the closest ribs in 6 steps of the simulation.
const LEAST_PITCH: f64 = 0.4;
const MOST_PITCH: f64 = 2.0;
/// The bumps take at least this many m from none to their full strength, about a second for a fast car.
const BUMPS_CHANGE: f64 = 60.0;
const PITCH: &str = "the pitch of a kerb's ribs in m, with a whole number of them on the kerb,";

struct Raw {
    name: String,
    sector_starts: Vec<f64>,
    sector_line: usize,
    start: f64,
    start_line: usize,
    pole: usize,
    points: Vec<Row<3>>,
    profile: Vec<Row<4>>,
    kerbs: Vec<Row<7>>,
    ground: Vec<Row<5>>,
    walls: Vec<Row<5>>,
    stands: Vec<Row<6>>,
    trees: Vec<Row<6>>,
    pools: Vec<Row<5>>,
    pattern: f64,
    pattern_line: usize,
    bumps: Vec<Row<2>>,
}

pub(super) fn read_track(text: &str) -> Result<Track, TextError> {
    let raw = tb_text::read(text, |file| Raw {
        name: file.words("track", "name"),
        sector_starts: file.list("track", "sector_starts"),
        sector_line: file.line_of("track", "sector_starts"),
        start: file.number("track", "start"),
        start_line: file.line_of("track", "start"),
        pole: file.choice_or("track", "pole", &["left", "right"], 0),
        points: file.rows("centreline", ["x", "y", "z"]),
        profile: file.rows("profile", ["distance", "left", "right", "banking"]),
        kerbs: optional(file, "kerbs", ["from", "to", "side", "width", "height", "ribs", "pitch"]),
        ground: optional(file, "ground", ["from", "to", "side", "kind", "width"]),
        walls: optional(file, "walls", ["from", "to", "side", "offset", "height"]),
        stands: optional(file, "stands", ["from", "to", "side", "offset", "depth", "height"]),
        trees: optional(file, "trees", ["from", "to", "side", "offset", "depth", "density"]),
        pools: optional(file, "water", ["at", "offset", "length", "width", "depth"]),
        pattern: if file.has_section("bumps") { file.number("bumps", "pattern") } else { 0.0 },
        pattern_line: file.line_of("bumps", "pattern"),
        bumps: optional(file, "bumps", ["distance", "strength"]),
    })?;
    build(&raw)
}

/// A track may have no walls, no trees and so on.
fn optional<const N: usize>(file: &mut Reader<'_>, section: &str, columns: [&str; N]) -> Vec<Row<N>> {
    if file.has_section(section) { file.rows(section, columns) } else { Vec::new() }
}

fn wrong<T>(line: usize, message: String) -> Result<T, TextError> {
    Err(TextError { line, message })
}

/// `what` with its unit, if it has one.
fn check(line: usize, what: &str, value: f64, low: f64, high: f64) -> Result<(), TextError> {
    if math::is_within(value, low, high) {
        return Ok(());
    }
    wrong(line, format!("{what} has to be from {low} to {high}, found {value}"))
}

fn build(raw: &Raw) -> Result<Track, TextError> {
    let curve = centreline(raw)?;
    let length = curve.length();
    let count = Line::count_for(length);
    let step = length / count as f64;

    let mut places = [Vec::new(), Vec::new(), Vec::new()];
    for i in 0..count {
        let at = curve.at(i as f64 * step).position;
        places[0].push(at.x);
        places[1].push(at.y);
        places[2].push(at.z);
    }
    let [x, y, z] = [
        closed_cubics(&places[0], step),
        closed_cubics(&places[1], step),
        closed_cubics(&places[2], step),
    ];
    let shape = Shape { length, step, x: &x, y: &y };
    let profile = profile(&raw.profile, &shape)?;

    let ranged = shape.ranged("kerb", &raw.kerbs)?;
    in_order("kerb", &ranged, length)?;
    let mut kerbs = Vec::new();
    for i in 0..ranged.len() {
        let Row { line, values: [_, _, _, width, height, ribs, pitch] } = raw.kerbs[i];
        check(line, "a kerb's width in m", width, 0.2, 5.0)?;
        check(line, "a kerb's height in m", height, 0.0, 0.2)?;
        check(line, "a kerb's length in m", ranged[i].range.reach, 2.0, length)?;
        // Its steepest part. A car that drives over it at speed would only be thrown up.
        check(line, "a kerb's height divided by its width", height / width, 0.0, 0.2)?;
        if (ribs != 0.0) != (pitch != 0.0) {
            return wrong(line, String::from("a kerb with ribs needs their height and their pitch, and a smooth one has 0 for both"));
        }
        check(line, "the height of a kerb's ribs in m", ribs, 0.0, (2.0 * height).min(HIGHEST_RIBS))?;
        // Its ribs come further below, since they need the centreline.
        kerbs.push(Kerb { range: ranged[i].range, side: ranged[i].side, width, height, ribs: None });
    }
    let kerbs_at = Touching::new(&ranges_of(&ranged), 0.0, count, step);
    let kerb_width = |node: usize, side: usize| {
        let mut widest: f64 = 0.0;
        for &number in kerbs_at.at(node) {
            let kerb = &kerbs[number as usize];
            if kerb.side == side {
                widest = widest.max(kerb.width);
            }
        }
        widest
    };

    let rooms = rooms(&x, &y);
    let mut runs = [Vec::new(), Vec::new()];
    for side in 0..2 {
        for i in 0..count {
            let edge = profile.width[side][i] + kerb_width(i, side);
            let (room, other) = rooms[side][i];
            if edge + VERGE > USED * room {
                return Err(shape.too_narrow(raw, i, side, edge, room, other));
            }
            runs[side].push((USED * room - profile.width[side][i]).min(RUN));
        }
        runs[side] = smoothed(&runs[side]);
    }

    let ranged = shape.ranged("strip of ground", &raw.ground)?;
    let mut strips = Vec::new();
    for i in 0..ranged.len() {
        let Row { line, values: [_, _, _, kind, width] } = raw.ground[i];
        let kind = if kind == 0.0 {
            SurfaceKind::RunOff
        } else if kind == 2.0 {
            SurfaceKind::Grass
        } else if kind == 3.0 {
            SurfaceKind::Gravel
        } else {
            return wrong(line, format!("a kind of ground is 0 for asphalt, 2 for grass or 3 for gravel, found {kind}"));
        };
        check(line, "a strip's width in m", width, 0.1, 200.0)?;
        strips.push(Strip { range: ranged[i].range, side: ranged[i].side, kind, width });
    }
    let strips_at = Touching::new(&ranges_of(&ranged), 0.0, count, step);

    let walls = walls(raw, &shape, &profile, &rooms, kerb_width)?;
    let (stands, forests) = (stands(raw, &shape)?, forests(raw, &shape)?);
    let wetness = Wetness::new(pools(raw, &shape)?, count, step);

    let lean = closed_cubics(&profile.lean, step);
    let widths = [closed_cubics(&profile.width[0], step), closed_cubics(&profile.width[1], step)];
    let runs = [closed_cubics(&runs[0], step), closed_cubics(&runs[1], step)];
    let mut pieces = Vec::with_capacity(count);
    for i in 0..count {
        let safe = |side: usize| {
            let room = rooms[side][i].0.min(rooms[side][(i + 1) % count].0).min(rooms[side][(i + count - 1) % count].0);
            0.9 * room - 0.2
        };
        pieces.push(Piece {
            x: x[i],
            y: y[i],
            z: z[i],
            lean: lean[i],
            width: [widths[0][i], widths[1][i]],
            run: [runs[0][i], runs[1][i]],
            safe: [safe(0), safe(1)],
            room: [rooms[0][i].0, rooms[1][i].0],
            beyond: [rooms[0][i].1 as u32, rooms[1][i].1 as u32],
        });
    }
    let bumps = bumps(raw, &shape)?;
    let land = Land::new(&pieces);
    let line = Line::new(pieces, length);
    for i in 0..kerbs.len() {
        let Row { line: row, values: [_, _, _, _, _, height, pitch] } = raw.kerbs[i];
        if height > 0.0 {
            check(row, PITCH, pitch, LEAST_PITCH, MOST_PITCH)?;
            let ribs = Ribs::new(&line, &kerbs[i].range, kerbs[i].side, 0.5 * kerbs[i].width, height, pitch);
            check(row, PITCH, ribs.pitch, LEAST_PITCH, MOST_PITCH)?;
            check(row, "the height of a kerb's ribs divided by their pitch", height / ribs.pitch, 0.0, STEEPEST_RIBS)?;
            kerbs[i].ribs = Some(ribs);
        }
    }
    let info = info(raw, &line)?;
    Ok(Track { info, pole: raw.pole, lay: Ground { line, land, kerbs, strips, kerbs_at, strips_at, bumps }, walls, wetness, stands, forests })
}

fn info(raw: &Raw, line: &Line) -> Result<TrackInfo, TextError> {
    if raw.name.is_empty() {
        return wrong(0, String::from("the track needs a name"));
    }
    let mut last = 0.0;
    for &start in &raw.sector_starts {
        if !(start > last && start < line.length) {
            return wrong(
                raw.sector_line,
                format!("`sector_starts` have to increase between 0 and the length, {:.1}, found {start}", line.length),
            );
        }
        last = start;
    }
    check(raw.start_line, "`start` in m", raw.start, -line.length, line.length)?;
    let start = line.frame_at(raw.start);
    Ok(TrackInfo {
        length: line.length,
        sector_starts: raw.sector_starts.clone(),
        start: vec3(start.x, start.y, start.height),
        start_facing: vec3(start.ahead_x, start.ahead_y, 0.0),
    })
}

fn centreline(raw: &Raw) -> Result<Spline, TextError> {
    let rows = &raw.points;
    if rows.len() < 4 || rows.len() > 5000 {
        return wrong(0, format!("[centreline] needs 4 to 5000 points, found {}", rows.len()));
    }
    let mut points = Vec::with_capacity(rows.len());
    for i in 0..rows.len() {
        let [x, y, z] = rows[i].values;
        for value in [x, y, z] {
            check(rows[i].line, "a coordinate in m", value, -20_000.0, 20_000.0)?;
        }
        let [next_x, next_y, next_z] = rows[(i + 1) % rows.len()].values;
        let level = length_of(next_x - x, next_y - y);
        if level < 0.5 {
            let message = if i + 1 == rows.len() {
                "the last point is less than 0.5 m from the first one, which isn't to be repeated"
            } else {
                "this point is less than 0.5 m from the next one"
            };
            return wrong(rows[i].line, String::from(message));
        }
        let slope = (next_z - z) / level;
        if slope.abs() > 0.2 {
            return wrong(rows[i].line, format!("it is too steep from here on: {:.0}%, and 20% is allowed", slope * 100.0));
        }
        points.push(vec3(x, y, z));
    }
    let Some(curve) = Spline::new(&points, true) else {
        return wrong(0, String::from("[centreline] doesn't make a curve"));
    };
    if !math::is_within(curve.length(), 200.0, 20_000.0) {
        return wrong(0, format!("the track has to be 200 m to 20 km long, and this one is {:.1} m", curve.length()));
    }
    Ok(curve)
}

/// Each number for each node.
struct Profile {
    width: [Vec<f64>; 2],
    /// The sine of the banking.
    lean: Vec<f64>,
}

fn profile(rows: &[Row<4>], shape: &Shape<'_>) -> Result<Profile, TextError> {
    if rows.is_empty() {
        return wrong(0, String::from("[profile] needs at least one row"));
    }
    for i in 0..rows.len() {
        let Row { line, values: [distance, left, right, banking] } = rows[i];
        check(line, "a distance in m", distance, 0.0, shape.length + SLACK)?;
        check(line, "the width on the left in m", left, 2.0, 40.0)?;
        check(line, "the width on the right in m", right, 2.0, 40.0)?;
        check(line, "the banking in rad", banking, -0.35, 0.35)?;
        let next = &rows[(i + 1) % rows.len()];
        let mut gap = next.values[0] - distance;
        if i + 1 == rows.len() {
            gap += shape.length;
        } else if gap <= 0.0 {
            return wrong(next.line, String::from("the distances in [profile] have to increase"));
        }
        // By 1.5 times the average between two rows, at the most.
        let steepest = (next.values[1] - left).abs().max((next.values[2] - right).abs());
        let turn = (next.values[3] - banking).abs() * left.max(right);
        if rows.len() > 1 && (1.5 * steepest > 0.5 * gap || 1.5 * turn > 0.15 * gap) {
            return wrong(line, format!("the width or the banking changes too fast in the {gap:.1} m after this row"));
        }
    }
    let mut result = Profile { width: [Vec::new(), Vec::new()], lean: Vec::new() };
    for (from, to, share) in shape.between(rows) {
        result.width[0].push(blend(from[1], to[1], share));
        result.width[1].push(blend(from[2], to[2], share));
        result.lean.push(elementary::sin(blend(from[3], to[3], share)));
    }
    Ok(result)
}

/// Bumps whose strength is told for a few places along the lap. `None` without the section.
fn bumps(raw: &Raw, shape: &Shape<'_>) -> Result<Option<Bumps>, TextError> {
    let rows = &raw.bumps;
    if rows.is_empty() {
        return if raw.pattern_line == 0 { Ok(None) } else { wrong(raw.pattern_line, String::from("[bumps] needs at least one row")) };
    }
    check(raw.pattern_line, "the number of the bumps' pattern", raw.pattern, 1.0, 1e6)?;
    if raw.pattern != raw.pattern.floor() {
        return wrong(raw.pattern_line, format!("the number of the bumps' pattern has to be a whole one, found {}", raw.pattern));
    }
    for i in 0..rows.len() {
        let Row { line, values: [distance, strength] } = rows[i];
        check(line, "a distance in m", distance, 0.0, shape.length + SLACK)?;
        check(line, "the bumps' strength", strength, 0.0, 1.0)?;
        let next = &rows[(i + 1) % rows.len()];
        let mut gap = next.values[0] - distance;
        if i + 1 == rows.len() {
            gap += shape.length;
        } else if gap <= 0.0 {
            return wrong(next.line, String::from("the distances in [bumps] have to increase"));
        }
        if rows.len() > 1 && (next.values[1] - strength).abs() > gap / BUMPS_CHANGE {
            return wrong(line, format!("the bumps change too fast in the {gap:.1} m after this row"));
        }
    }
    let strength: Vec<f64> = shape.between(rows).iter().map(|(from, to, share)| blend(from[1], to[1], *share)).collect();
    Ok(Some(Bumps::new(raw.pattern as u64, closed_cubics(&strength, shape.step))))
}

/// The least of the values within 20 m, and then an average that is no greater than any of them allows.
fn smoothed(values: &[f64]) -> Vec<f64> {
    const REACH: usize = 10;
    let count = values.len();
    let mut least = Vec::with_capacity(count);
    for i in 0..count {
        let mut value = f64::INFINITY;
        for j in 0..2 * REACH + 1 {
            value = value.min(values[(i + j + count * REACH - REACH) % count]);
        }
        least.push(value);
    }
    for _ in 0..2 {
        let mut average = Vec::with_capacity(count);
        for i in 0..count {
            let mut sum = 0.0;
            for j in 0..REACH + 1 {
                sum += least[(i + j + count * REACH - REACH / 2) % count];
            }
            average.push(sum / (REACH + 1) as f64);
        }
        least = average;
    }
    least
}

#[derive(Clone, Copy)]
struct Ranged {
    line: usize,
    range: Range,
    side: usize,
}

fn ranges_of(ranged: &[Ranged]) -> Vec<Range> {
    ranged.iter().map(|each| each.range).collect()
}

/// The centreline's nodes, and how to speak of them.
struct Shape<'a> {
    length: f64,
    step: f64,
    x: &'a [Cubic],
    y: &'a [Cubic],
}

const SIDES: [&str; 2] = ["left", "right"];
/// Rows in a table of ranges. Each one is compared with the others, so a file with more would take too long to read.
const MOST_RANGES: usize = 2000;
const MOST_POOLS: usize = 200;

impl Shape<'_> {
    /// For each node the rows before and after it, and how much of the smooth way from one to the other lies behind it.
    /// The rows begin with a distance, which increases.
    fn between<'r, const N: usize>(&self, rows: &'r [Row<N>]) -> Vec<(&'r [f64; N], &'r [f64; N], f64)> {
        let mut all = Vec::with_capacity(self.x.len());
        // How many rows are at or before the node. Before the first row, it is the last one's turn.
        let mut passed = 0;
        for i in 0..self.x.len() {
            let distance = i as f64 * self.step;
            while passed < rows.len() && rows[passed].values[0] <= distance {
                passed += 1;
            }
            let from = &rows[(passed + rows.len() - 1) % rows.len()].values;
            let to = &rows[passed % rows.len()].values;
            let mut gap = to[0] - from[0];
            let mut past = distance - from[0];
            if gap <= 0.0 {
                gap += self.length;
            }
            if past < 0.0 {
                past += self.length;
            }
            all.push((from, to, smooth_step(0.0, gap, past)));
        }
        all
    }

    /// The first three columns of a table: `from`, `to` and `side`.
    fn ranged<const N: usize>(&self, what: &str, rows: &[Row<N>]) -> Result<Vec<Ranged>, TextError> {
        if rows.len() > MOST_RANGES {
            return wrong(rows[MOST_RANGES].line, format!("a table can't have more than {MOST_RANGES} rows"));
        }
        let mut all = Vec::with_capacity(rows.len());
        for row in rows {
            let [from, to, side] = [row.values[0], row.values[1], row.values[2]];
            for distance in [from, to] {
                if !math::is_within(distance, 0.0, self.length + SLACK) {
                    let message = format!("a distance has to be from 0 to the length, {:.1}, found {distance}", self.length);
                    return wrong(row.line, message);
                }
            }
            if side != 1.0 && side != -1.0 {
                return wrong(row.line, format!("a side is 1 for left or -1 for right, found {side}"));
            }
            if to > from && to - from < 0.1 {
                return wrong(row.line, format!("this {what} is shorter than 0.1 m"));
            }
            let last = self.length - ROUNDING;
            let from = if from > last { 0.0 } else { from };
            let mut reach = if to > last { self.length } else { to } - from;
            if reach <= 0.0 {
                reach += self.length;
            }
            if reach > self.length - SLACK {
                reach = self.length;
            }
            all.push(Ranged { line: row.line, range: Range { from, reach }, side: if side > 0.0 { 0 } else { 1 } });
        }
        Ok(all)
    }

    /// The line of the point that is nearest to a node.
    fn line_of(&self, raw: &Raw, node: usize) -> usize {
        let (x, y) = (self.x[node].value(0.0), self.y[node].value(0.0));
        let (mut line, mut best) = (0, f64::INFINITY);
        for row in &raw.points {
            let away = length_of(row.values[0] - x, row.values[1] - y);
            if away < best {
                best = away;
                line = row.line;
            }
        }
        line
    }

    /// Why the asphalt and its kerb don't fit beside a node. `other` is where the centreline is in the way.
    fn too_narrow(&self, raw: &Raw, node: usize, side: usize, edge: f64, room: f64, other: usize) -> TextError {
        let count = self.x.len();
        let line = self.line_of(raw, node);
        let (here, there) = (node as f64 * self.step, other as f64 * self.step);
        let between = (other + count - node) % count;
        let along = between.min(count - between) as f64 * self.step;
        let message = if let Some((a, b)) = self.crossing() {
            let (here, there) = (a as f64 * self.step, b as f64 * self.step);
            return TextError {
                line: self.line_of(raw, a),
                message: format!("the centreline crosses itself, at {here:.0} m and at {there:.0} m"),
            };
        } else if along <= 3.2 * room + 2.0 * self.step {
            // At most half of a circle away, so it is the same bend.
            format!(
                "the bend at {here:.0} m is too sharp: its radius is {room:.1} m, and the asphalt and its kerb reach \
                 {edge:.1} m to the {}, so they would fold over",
                SIDES[side]
            )
        } else {
            format!(
                "the track at {here:.0} m comes too close to itself at {there:.0} m: there are {room:.1} m to the \
                 middle between them, and the asphalt and its kerb reach {edge:.1} m to the {}",
                SIDES[side]
            )
        };
        TextError { line, message }
    }

    fn crossing(&self) -> Option<(usize, usize)> {
        let count = self.x.len();
        let at = |i: usize| (self.x[i % count].value(0.0), self.y[i % count].value(0.0));
        for i in 0..count {
            let (a, b) = (at(i), at(i + 1));
            for j in i + 2..count {
                // Neighbours meet at their ends.
                if i == 0 && j + 1 == count {
                    continue;
                }
                let (c, d) = (at(j), at(j + 1));
                if is_split(a, b, c, d) && is_split(c, d, a, b) {
                    return Some((i, j));
                }
            }
        }
        None
    }
}

/// Whether the line through `a` and `b` has `c` and `d` on different sides.
fn is_split(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> bool {
    let side = |p: (f64, f64)| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    side(c) * side(d) <= 0.0
}

/// On each side, the rows have to follow each other the way one drives, once round at the most.
fn in_order(what: &str, rows: &[Ranged], length: f64) -> Result<(), TextError> {
    for side in 0..2 {
        let mut first: Option<Ranged> = None;
        let mut last = Ranged { line: 0, range: Range { from: 0.0, reach: 0.0 }, side };
        let mut end = 0.0;
        for row in rows {
            if row.side != side {
                continue;
            }
            let start = match first {
                Some(first) => first.range.past(row.range.from, length),
                None => 0.0,
            };
            if first.is_some() && (start < end - 0.01 || start == 0.0) || start + row.range.reach > length + 0.01 {
                let line = if first.is_some() { last.line } else { row.line };
                return wrong(
                    row.line,
                    format!("this {what} on the {} overlaps the one of line {line} or comes before it", SIDES[side]),
                );
            }
            if first.is_none() {
                first = Some(*row);
            }
            end = start + row.range.reach;
            last = *row;
        }
    }
    Ok(())
}

fn walls(
    raw: &Raw,
    shape: &Shape<'_>,
    profile: &Profile,
    rooms: &[Vec<(f64, usize)>; 2],
    kerb_width: impl Fn(usize, usize) -> f64,
) -> Result<Walls, TextError> {
    let length = shape.length;
    let ranged = shape.ranged("wall", &raw.walls)?;
    in_order("wall", &ranged, length)?;
    let mut all = Vec::with_capacity(ranged.len());
    for i in 0..ranged.len() {
        let Row { line, values: [_, _, _, offset, height] } = raw.walls[i];
        let Ranged { range, side, .. } = ranged[i];
        check(line, "a wall's offset in m", offset, 2.0, 500.0)?;
        check(line, "a wall's height in m", height, 0.2, 20.0)?;
        for node in 0..shape.x.len() {
            let distance = node as f64 * shape.step;
            if !range.holds(distance, length) {
                continue;
            }
            let edge = profile.width[side][node] + kerb_width(node, side);
            if offset < edge {
                return wrong(
                    line,
                    format!("at {distance:.0} m this wall is on the track, whose asphalt and kerb reach {edge:.1} m"),
                );
            }
            // What is beyond that belongs to another stretch, or lies behind the middle of the bend.
            let most = 0.95 * rooms[side][node].0;
            if offset > most {
                return wrong(
                    line,
                    format!(
                        "at {distance:.0} m this wall is too far out: beyond {most:.1} m comes the other half of the \
                         bend, or another stretch"
                    ),
                );
            }
        }
        all.push(Wall { range, side, offset, height, before: None, after: None, nearest: offset });
    }
    // Walls that go on as another one.
    let mut links = Vec::new();
    for i in 0..all.len() {
        let mut best: Option<(usize, f64)> = None;
        for j in 0..all.len() {
            let (one, next) = (all[i], all[j]);
            if i == j || one.side != next.side || one.range.is_whole(length) {
                continue;
            }
            let gap = one.range.past(next.range.from, length) - one.range.reach;
            if gap.abs() <= SLACK && best.map_or(true, |(_, least)| gap.abs() < least.abs()) {
                best = Some((j, gap));
            }
        }
        if let Some((j, gap)) = best {
            all[i].range.reach += gap;
            links.push((i, j));
        }
    }
    walls::join(&mut all, &links);
    Ok(Walls::new(all, shape.x.len(), shape.step))
}

fn stands(raw: &Raw, shape: &Shape<'_>) -> Result<Vec<Stand>, TextError> {
    let ranged = shape.ranged("stand", &raw.stands)?;
    let mut all = Vec::with_capacity(ranged.len());
    for i in 0..ranged.len() {
        let Row { line, values: [_, _, _, offset, depth, height] } = raw.stands[i];
        check(line, "a stand's offset in m", offset, 2.0, 500.0)?;
        check(line, "a stand's depth in m", depth, 2.0, 60.0)?;
        check(line, "a stand's height in m", height, 1.0, 40.0)?;
        all.push(Stand { range: ranged[i].range, side: ranged[i].side, offset, depth, height });
    }
    Ok(all)
}

/// A pool's place is that of its middle, and its depth is in mm.
fn pools(raw: &Raw, shape: &Shape<'_>) -> Result<Vec<Pool>, TextError> {
    if raw.pools.len() > MOST_POOLS {
        return wrong(raw.pools[MOST_POOLS].line, format!("a track can't have more than {MOST_POOLS} pools"));
    }
    let mut all = Vec::with_capacity(raw.pools.len());
    for row in &raw.pools {
        let [at, offset, length, width, depth] = row.values;
        check(row.line, "a distance in m", at, 0.0, shape.length)?;
        check(row.line, "a pool's offset in m", offset, -40.0, 40.0)?;
        // At speed, a wheel is in a shorter one for only a few steps of the simulation.
        check(row.line, "a pool's length in m", length, 4.0, 100.0)?;
        check(row.line, "a pool's width in m", width, 0.5, 20.0)?;
        check(row.line, "a pool's depth in mm", depth, 0.1, 10.0)?;
        let from = at - 0.5 * length;
        let from = if from < 0.0 { from + shape.length } else { from };
        all.push(Pool { range: Range { from, reach: length }, offset, width, depth });
    }
    Ok(all)
}

fn forests(raw: &Raw, shape: &Shape<'_>) -> Result<Vec<Forest>, TextError> {
    let ranged = shape.ranged("forest", &raw.trees)?;
    let mut all = Vec::with_capacity(ranged.len());
    for i in 0..ranged.len() {
        let Row { line, values: [_, _, _, offset, depth, density] } = raw.trees[i];
        check(line, "a forest's offset in m", offset, 2.0, 1000.0)?;
        check(line, "a forest's depth in m", depth, 1.0, 500.0)?;
        check(line, "a forest's density in trees per m^2", density, 0.0, 1.0)?;
        all.push(Forest { range: ranged[i].range, side: ranged[i].side, offset, depth, density });
    }
    Ok(all)
}
