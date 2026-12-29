//! A closed track: read from a file and driven on.
//!
//! The ground is one smooth function of the place on the map. `line` has the centreline and all that changes along it
//! as cubic splines over even steps of 2 m, `land` has the country around as a spline over a grid, and `surface` puts
//! the two and the kerbs together: beside the asphalt, the road's own shape goes over into the land's. Every part of
//! that has a continuous slope, and so has the sum. `game/scenery` draws the same function, out of `parts`. Only `bumps`,
//! a few mm in the asphalt, are for the wheels alone.
//!
//! Offsets count along the surface: 1 m to the left on a banked road is less than 1 m on the map.

mod bumps;
mod land;
mod line;
mod locate;
pub mod parts;
mod range;
mod read;
mod ribs;
mod surface;
#[cfg(test)]
mod tests;
mod walls;
mod water;

use math::{Vec3, vec3};
use parts::{Forest, Parts, Stand};
use surface::Ground as Lay;
use tb_text::TextError;
use tb_types::{Barrier, Ground, Road, Segment, Surface, SurfaceKind, TrackInfo, TrackPoint, Under, Weather};
use walls::Walls;
use water::Wetness;

/// A valid track, with what the lookups need.
#[derive(Clone, Debug)]
pub struct Track {
    info: TrackInfo,
    pole: usize,
    lay: Lay,
    walls: Walls,
    wetness: Wetness,
    stands: Vec<Stand>,
    forests: Vec<Forest>,
}

/// The centreline at one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Centre {
    pub position: Vec3,
    /// Of length 1, the way that one drives.
    pub forward: Vec3,
    /// Of length 1, along the surface.
    pub left: Vec3,
    /// In 1/m as seen from above, positive in a left turn.
    pub curvature: f64,
    /// From the centreline to the edges of the asphalt in m.
    pub width_left: f64,
    pub width_right: f64,
}

/// The track in the dry. Takes any text without panicking.
pub fn parse_track(text: &str) -> Result<Track, TextError> {
    read::read_track(text)
}

impl Track {
    pub fn info(&self) -> &TrackInfo {
        &self.info
    }

    /// The same track in this weather.
    pub fn in_weather(mut self, weather: Weather) -> Track {
        self.wetness.weather = weather;
        self
    }

    /// The side on which the first car of a race stands: 0 left, 1 right. The others stand on the two by turns.
    pub fn pole(&self) -> usize {
        self.pole
    }

    /// `distance` may be any number, since the track is closed. One that isn't finite counts as 0.
    pub fn centre(&self, distance: f64) -> Centre {
        let at = self.lay.line.frame_at(distance);
        let piece = &self.lay.line.pieces[at.segment];
        let left = at.left() * at.level;
        Centre {
            position: vec3(at.x, at.y, at.height),
            forward: vec3(at.ahead_x * at.pace, at.ahead_y * at.pace, at.climb).normalized_or(math::FORWARD),
            left: vec3(left.x, left.y, at.lean),
            curvature: at.curvature,
            width_left: piece.width[0].value(at.past),
            width_right: piece.width[1].value(at.past),
        }
    }

    /// From the asphalt's edge to the middle of a kerb's top in m on the left and on the right, along the surface. It is
    /// 0 without a kerb, and grows and shrinks over the kerb's first and last 8 m.
    pub fn kerb_tops(&self, distance: f64) -> [f64; 2] {
        let line = &self.lay.line;
        let (segment, past) = line.split(distance);
        let distance = segment as f64 * line.step + past;
        let mut tops = [0.0; 2];
        for side in 0..2 {
            if let Some(kerb) = self.lay.kerb(segment, distance, side) {
                let (from, to) = surface::KERB_TOP;
                let past = kerb.range.past(distance, line.length);
                let end = if kerb.range.is_whole(line.length) { 8.0 } else { past.min(kerb.range.reach - past) };
                tops[side] = 0.5 * (from + to) * kerb.width * math::smooth_step(0.0, 8.0, end);
            }
        }
        tops
    }

    /// From the centreline to the wall's face in m on the left and on the right, or `None` where there is no wall.
    pub fn walls(&self, distance: f64) -> [Option<f64>; 2] {
        let line = &self.lay.line;
        let (segment, past) = line.split(distance);
        let distance = segment as f64 * line.step + past;
        let mut offsets = [None; 2];
        for side in 0..2 {
            if let Some(wall) = self.walls.at(segment, distance, side, line.length) {
                offsets[side] = Some(wall.offset_at(wall.range.past(distance, line.length)).0);
            }
        }
        offsets
    }

    /// The ground at a place along the track: `offset` m to the left, along the surface. For whoever has no point in
    /// the world. It is right as long as no other place on the centreline is nearer.
    pub fn ground_at(&self, place: TrackPoint) -> Ground {
        let at = self.lay.line.frame_at(place.distance);
        let across = if place.offset.is_finite() { line::held(place.offset) * at.level } else { 0.0 };
        let (x, y) = at.point(across);
        self.ground_of(x, y, &at, across)
    }

    fn ground_of(&self, x: f64, y: f64, at: &line::Frame, across: f64) -> Ground {
        let mut lie = self.lay.lie(at, across);
        if let Some(bump) = self.lay.bump(at, across, x, y) {
            lie.height += bump.height;
            lie.ribs = Some((bump.slope_x, bump.slope_y));
        }
        let base = lie.base();
        Ground {
            point: vec3(x, y, lie.height),
            normal: if lie.ribs.is_some() { lie.normal() } else { base },
            base,
            surface: self.surface_of(at, across),
        }
    }

    fn surface_of(&self, at: &line::Frame, across: f64) -> Surface {
        let (line, dry) = (&self.lay.line, surface::surface(self.lay.kind(at, across)));
        let distance = at.segment as f64 * line.step + at.past;
        self.wetness.on(dry, at.segment, distance, across / at.level, line.length)
    }

    /// What it is made of, for the picture.
    pub fn parts(&self) -> Parts<'_> {
        Parts { pole: self.pole, lay: &self.lay, walls: &self.walls, wetness: &self.wetness, stands: &self.stands, forests: &self.forests }
    }
}

/// No lookup panics, whatever the numbers. Beyond 1000 km from the origin, the ground is level.
impl Road for Track {
    /// The plane touches the ground right below or above the point. A point that isn't finite gets level grass at the
    /// origin, so its caller has to stop by itself.
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        if !point.is_finite() {
            *near = Segment::UNKNOWN;
            return Ground::even(math::ZERO, math::UP, surface::surface(SurfaceKind::Grass));
        }
        let (x, y) = (line::held(point.x), line::held(point.y));
        let found = self.locate(x, y, near);
        self.ground_of(point.x, point.y, &found.at, found.across)
    }

    fn under(&self, point: Vec3, near: &mut Segment) -> Under {
        if !point.is_finite() {
            *near = Segment::UNKNOWN;
            return Under { surface: surface::surface(SurfaceKind::Grass), rib_height: 0.0, ribs: math::ZERO, bumps: 0.0 };
        }
        let found = self.locate(line::held(point.x), line::held(point.y), near);
        let (rib_height, ribs) = self.lay.ribs(&found.at, found.across).unwrap_or((0.0, math::ZERO));
        let bumps = self.lay.bumps_at(&found.at, found.across);
        Under { surface: self.surface_of(&found.at, found.across), rib_height, ribs, bumps }
    }

    fn weather(&self) -> Weather {
        self.wetness.weather
    }

    /// Walls stand upright and have no upper end, so that nothing flies over them. They are blocks 1 m thick. The
    /// normal is level, and towards the road unless the point is in the back half of the block or behind it. `None`
    /// if there is no wall within 5 m, or for a point that isn't finite.
    fn barrier(&self, point: Vec3, near: &mut Segment) -> Option<Barrier> {
        if !point.is_finite() {
            *near = Segment::UNKNOWN;
            return None;
        }
        let touch = self.touch(line::held(point.x), line::held(point.y), near)?;
        Some(Barrier { point: point + touch.normal * touch.depth, normal: touch.normal, depth: touch.depth })
    }

    /// `None` only for a point that isn't finite.
    fn place(&self, point: Vec3, near: &mut Segment) -> Option<TrackPoint> {
        if !point.is_finite() {
            *near = Segment::UNKNOWN;
            return None;
        }
        let found = self.locate(line::held(point.x), line::held(point.y), near);
        let at = &found.at;
        Some(TrackPoint { distance: self.lay.line.distance(at.segment, at.past), offset: found.across / at.level })
    }
}
