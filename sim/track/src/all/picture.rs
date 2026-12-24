//! The track as meshes, in colours alone. The ground is the function that wheels stand on, between points on it.
//!
//! Nothing lies in the plane of something else: lines on the asphalt and kerbs are parts of the ground's own mesh, and
//! the boxes of the grid lie 12 mm above it.

mod build;
mod furniture;
mod ground;
mod ribbed;
mod speed;
mod trees;

use super::range::Range;
use super::{Piece, Track};
use build::Builder;
use ground::Stations;

/// A grandstand.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stand {
    pub range: Range,
    pub side: usize,
    /// From the centreline to its front.
    pub offset: f64,
    pub depth: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Forest {
    pub range: Range,
    pub side: usize,
    pub offset: f64,
    pub depth: f64,
    /// In trees per m^2.
    pub density: f64,
}

/// What is only looked at.
#[derive(Clone, Debug)]
pub(super) struct Scenery {
    pub stands: Vec<Stand>,
    pub forests: Vec<Forest>,
}

/// About how much of the track is in one piece, in m.
const CHUNK: f64 = 60.0;

/// The ground below each board beside the track.
pub(super) fn board_feet(track: &Track) -> Vec<math::Vec3> {
    furniture::board_feet(track, &speed::Pace::new(&track.lay.line))
}

pub(super) fn pieces(track: &Track) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let stations = Stations::new(track);
    ground_pieces(track, &stations, &mut pieces);
    ground::undercoat(track, &mut pieces);
    for (from, to) in stations.chunks() {
        let mut builder = Builder::new();
        furniture::walls(track, &stations, from, to, &mut builder);
        builder.finish(&mut pieces);
    }
    furniture::start(track, &mut pieces);
    furniture::boards(track, &stations.pace, &mut pieces);
    furniture::stands(track, &mut pieces);
    trees::forests(track, &mut pieces);
    pieces
}

/// The ground alone, for the tests that compare it with where wheels stand.
#[cfg(test)]
pub(super) fn only_ground(track: &Track) -> Vec<Piece> {
    let mut pieces = Vec::new();
    ground_pieces(track, &Stations::new(track), &mut pieces);
    pieces
}

/// Kerbs with ribs alone, and the colours of their blocks on top of a rib.
#[cfg(test)]
pub(super) fn only_ribs(track: &Track) -> (Vec<Piece>, [[f64; 3]; 2]) {
    let mut pieces = Vec::new();
    let stations = Stations::new(track);
    for (from, to) in stations.chunks() {
        stations.ribs(track, from, to, &mut pieces);
    }
    (pieces, [ground::RED.colour, ground::WHITE.colour])
}

/// Only what wheels can stand on.
fn ground_pieces(track: &Track, stations: &Stations, pieces: &mut Vec<Piece>) {
    for (from, to) in stations.chunks() {
        let mut road = Builder::new();
        stations.road(track, from, to, &mut road);
        stations.kerbs(track, from, to, &mut road);
        road.finish_flat(pieces);
        stations.ribs(track, from, to, pieces);
        for side in 0..2 {
            let mut verge = Builder::new();
            stations.verge(track, from, to, side, &mut verge);
            verge.finish_flat(pieces);
        }
    }
    ground::land(track, stations, pieces);
}
