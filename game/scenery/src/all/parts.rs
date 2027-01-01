//! What the kits of the quality "photo" replace, and where it was.

use super::Piece;
use math::Vec3;
use tb_types::{Draw, Shape};

/// What something is, of all that a track's kits may replace. `plants.places` has a sum of them, as tools/photo/FORMATS.md says.
pub struct Part;

impl Part {
    pub const PEOPLE: u16 = 1;
    /// Rails, and walls of concrete, also those behind tyres.
    pub const BARRIERS: u16 = 2;
    /// Stands, the pits, the gantry, bridges, marshals' posts and boards of brands. Not the braking boards, by which one drives,
    /// nor the masts, whose light lies on the road at night.
    pub const STANDS: u16 = 4;
    pub const TYRES: u16 = 8;
    /// Their wire and posts.
    pub const FENCES: u16 = 16;
    /// With doors, frames, sills, shutters and window boxes. Only those of houses in rows, but not of
    /// modern ones, and only on walls that look towards a road near them. And those of the large buildings, on all sides. A church's
    /// are of `CHAPEL` too.
    pub const WINDOWS: u16 = 32;
    /// Their fronts, awnings and signs, and the door of a town house that has one.
    pub const SHOPS: u16 = 64;
    pub const LAMPS: u16 = 128;
    /// Sailing ships and fishing boats. Freighters stay.
    pub const BOATS: u16 = 256;
    pub const CONTAINERS: u16 = 512;
    pub const HUTS: u16 = 1024;
    /// What stands before a garden and in its beds. The lawn stays.
    pub const HEDGES: u16 = 2048;
    pub const CHAPEL: u16 = 4096;
    /// Their posts and leaves, and the bare soil below them.
    pub const VINES: u16 = 8192;
    /// All of them.
    pub const ALL: u16 = 16383;
    /// The shade at the foot of barriers, which nothing replaces.
    pub const SHADE: u16 = 16384;
    /// What has something better in its place, from `Builder::finish_photo`, wherever photographs lie on walls. The game itself
    /// leaves it out there.
    pub const PLAIN: u16 = 32768;
}

/// A thing that kits may replace, in the world.
#[derive(Clone, Copy, Debug)]
pub struct Old {
    pub part: u16,
    pub kind: &'static str,
    /// The middle of its lower edge at its front. For ships it is their middle, at the water.
    pub foot: Vec3,
    /// Where its front looks to.
    pub out: Vec3,
    /// How wide, high and deep it is, in m.
    pub size: [f64; 3],
    /// Of a window's shutters, or of the thing itself, if it has one that differs.
    pub colour: Option<[f64; 3]>,
    /// The number of its house, and on which side of it: 0 the front, 1 the right, 2 the back, 3 the left, as seen from the street.
    /// A landmark's number is `LANDMARKS` and its place in the track's list, and a church's `CHURCHES` and its place there.
    pub house: Option<(usize, u8)>,
    /// What that house is, such as "timbered" or "hotel", or nothing.
    pub building: &'static str,
}

/// From here on, `Old::house` is no house in a row.
pub const LANDMARKS: usize = 10_000;
pub const CHURCHES: usize = 20_000;

/// While which scenery a piece is there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When {
    Always,
    /// Only while all of the track's own is.
    Old,
    /// Only while kits replace some of it.
    New,
    /// The same, and only while lamps shine: what glows in lamps that kits replace. By day a kit's own glass is there alone.
    Dark,
}

impl Piece {
    /// The part that each of its triangles belongs to.
    pub fn parts(&self) -> impl Iterator<Item = u16> + '_ {
        let mut run = 0;
        (0..self.shape.indices.len() / 3).map(move |triangle| {
            while self.runs.get(run).is_some_and(|run| run.0 <= 3 * triangle) {
                run += 1;
            }
            self.runs.get(run).map_or(0, |run| run.1)
        })
    }

    /// Whether anything of it is of one of these parts.
    pub fn has(&self, parts: u16) -> bool {
        self.runs.iter().any(|run| run.1 & parts != 0)
    }

    /// What isn't of a part yet belongs to this one. Where `has_people`, they are on the sheets.
    pub(super) fn mark(&mut self, part: u16, has_people: bool) {
        let part = if has_people && self.flags & Draw::LEAVES != 0 { Part::PEOPLE } else { part };
        for run in self.runs.iter_mut().filter(|run| run.1 == 0) {
            run.1 = part;
        }
    }

    /// The rest of it without these parts.
    fn without(&self, left_out: u16) -> Piece {
        let mut places = vec![u32::MAX; self.shape.vertices.len()];
        let mut shape = Shape { vertices: Vec::new(), indices: Vec::new() };
        for (corners, part) in self.shape.indices.chunks_exact(3).zip(self.parts()) {
            if part & left_out != 0 {
                continue;
            }
            for &corner in corners {
                let place = &mut places[corner as usize];
                if *place == u32::MAX {
                    *place = shape.vertices.len() as u32;
                    shape.vertices.push(self.shape.vertices[corner as usize]);
                }
                shape.indices.push(*place);
            }
        }
        Piece { origin: self.origin, radius: self.radius, level: self.level, casts: self.casts, flags: self.flags, runs: Vec::new(), old: Vec::new(), when: When::New, shape }
    }
}

/// Makes ready for kits that replace these parts: a piece with any of them is only there without the kits, and with them there is
/// another one of what is left of it. So the pieces themselves stay as they are, and with them the picture of all other qualities.
pub fn leave_out(pieces: &mut Vec<Piece>, left_out: u16) {
    if left_out & Part::PLAIN == 0 {
        pieces.retain(|piece| piece.when != When::New);
    }
    if left_out & Part::LAMPS == 0 {
        pieces.retain(|piece| piece.when != When::Dark);
    }
    let mut rest = Vec::new();
    for piece in pieces.iter_mut().filter(|piece| piece.has(left_out)) {
        let left = piece.without(left_out);
        if !left.shape.indices.is_empty() {
            rest.push(left);
        }
        // Better ones for photographs never were there without them.
        if piece.when == When::New {
            piece.shape = Shape { vertices: Vec::new(), indices: Vec::new() };
        } else {
            piece.when = When::Old;
        }
    }
    pieces.retain(|piece| !piece.shape.indices.is_empty());
    pieces.append(&mut rest);
}
