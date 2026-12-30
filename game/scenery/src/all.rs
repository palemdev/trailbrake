//! What one sees of a track: meshes of the ground and of all that stands beside it, and the places of cameras. The
//! ground is the function that wheels stand on, between points on it.
//!
//! Nothing lies in the plane of something else: lines on the asphalt and kerbs are parts of the ground's own mesh, and
//! the boxes of the grid lie 12 mm above it.

mod barriers;
mod blocks;
mod build;
mod canopy;
mod country;
mod facade;
mod furniture;
mod ground;
mod harbour;
mod images;
mod names;
mod plots;
mod pools;
mod posts;
mod ribbed;
mod scans;
mod scene;
mod sea;
mod shapes;
mod sheet;
mod sights;
mod signs;
mod site;
mod speed;
mod stands;
mod taste;
mod terraces;
#[cfg(test)]
mod tests;
mod town;
mod trees;
mod yards;

use build::Builder;
use ground::Stations;
pub use images::{ImageFile, MOST_BYTES, write_images};
use math::Vec3;
pub use pools::Pools;
pub use posts::{Post, post_for};
pub use scene::{Scene, read_scene};
pub use shapes::{DISTANCES, TreeShape, read_trees};
use terraces::Terraces;
use tb_types::{Draw, Shape};
use track::Track;
use track::parts::Parts;
pub use trees::{KINDS, Tree};

/// A part of the picture, small enough for `f32` and for leaving it out when nobody sees it.
#[derive(Clone, Debug)]
pub struct Piece {
    /// In the world. The shape's points are relative to it.
    pub origin: Vec3,
    /// No point of the shape is further from the origin than this, in m.
    pub radius: f64,
    /// The cosine of the angle of its steepest triangle: 1 if all of it is level.
    pub level: f64,
    /// Whether it throws a shadow at any hour. The ground does so only while the sun is lower than its slopes.
    pub casts: bool,
    /// `Draw::LEAVES` if it needs a sheet, `Draw::GLASS` if one sees through it, or 0.
    pub flags: u32,
    /// What the quality "photo" may leave out, since a track's own files have it better: one of the `Part` numbers, or 0.
    pub part: u8,
    pub shape: Shape,
}

/// What `Piece::part` says. `plants.places` of the quality "photo" has a sum of all but the last.
pub struct Part;

impl Part {
    pub const PEOPLE: u8 = 1;
    /// Rails, and walls of concrete, also those behind tyres.
    pub const BARRIERS: u8 = 2;
    /// Stands, the pits, the gantry, bridges, marshals' posts and boards of brands. Not the braking boards, by which one drives,
    /// nor the masts, whose light lies on the road at night.
    pub const STANDS: u8 = 4;
    pub const TYRES: u8 = 8;
    /// Their wire and posts.
    pub const FENCES: u8 = 16;
    /// Besides one of the others: only there while that is left out.
    pub const INSTEAD: u8 = 128;
}

/// Says of the pieces from this one on what they are. Where `has_people`, they are on the sheets.
fn mark(pieces: &mut [Piece], from: usize, part: u8, has_people: bool) {
    for piece in pieces.iter_mut().skip(from).filter(|piece| piece.part == 0) {
        piece.part = if has_people && piece.flags & Draw::LEAVES != 0 { Part::PEOPLE } else { part };
    }
}

/// About how much of the track is in one piece, in m.
const CHUNK: f64 = 60.0;

/// Where the gantry over the start line stands.
fn gate_feet(track: &Track) -> [Vec3; 2] {
    furniture::gate_feet(&track.parts())
}

/// The ground below each board beside the track.
fn board_feet(track: &Track) -> Vec<Vec3> {
    let track = &track.parts();
    furniture::board_feet(track, &speed::Pace::new(&track.lay.line))
}

/// How many layers the file of sheets has: two for the trees, and one for people and boards.
pub const SHEETS: u32 = 3;

/// For when there are no sheets.
pub fn leave_out_sheets(pieces: &mut Vec<Piece>) {
    pieces.retain(|piece| piece.flags & Draw::LEAVES == 0);
}

/// Everything that stands still but trees: asphalt with its lines, kerbs, grass, gravel, walls and what is beside the track.
pub fn pieces(track: &Track, scene: &Scene) -> Vec<Piece> {
    pieces_told(track, scene, |_| {})
}

/// The same, which says now and then how much of it is done, from 0 to 1. The shares are by the time that each part takes.
pub fn pieces_told(track: &Track, scene: &Scene, mut tell: impl FnMut(f64)) -> Vec<Piece> {
    let track = &track.parts();
    let mut pieces = Vec::new();
    let stations = Stations::new(track, scene);
    let terraces = Terraces::new(track, scene);
    ground_pieces(track, &stations, &mut pieces, |share| tell(0.6 * share));
    ground::undercoat(track, &scene.shores, &mut pieces);
    sea::sea(track, scene, &mut pieces);
    let mut free = [0.0; 2];
    for chunk in stations.chunks() {
        let from = pieces.len();
        barriers::walls(track, scene, &stations, chunk, &mut free, &mut pieces);
        mark(&mut pieces, from, Part::BARRIERS, false);
    }
    tell(0.7);
    furniture::start(track, scene, &mut pieces);
    furniture::boards(track, &stations.pace, &mut pieces);
    let from = pieces.len();
    stands::stands(track, scene, &mut pieces);
    mark(&mut pieces, from, Part::STANDS, true);
    let from = pieces.len();
    signs::boards(track, scene, &mut pieces);
    mark(&mut pieces, from, Part::STANDS, false);
    let from = pieces.len();
    signs::marshals(track, scene, &mut pieces);
    mark(&mut pieces, from, Part::STANDS, true);
    signs::masts(track, scene, &mut pieces);
    let from = pieces.len();
    signs::bridges(track, scene, &mut pieces);
    mark(&mut pieces, from, Part::STANDS, false);
    signs::gates(track, scene, &mut pieces);
    tell(0.75);
    country::vines(track, scene, &terraces, &mut pieces);
    country::banks(track, scene, &mut pieces);
    terraces::terraces(track, scene, &stations, &terraces, &mut pieces);
    country::chapels(track, scene, &mut pieces);
    tell(0.85);
    town::houses(track, scene, &mut pieces);
    harbour::landmarks(track, scene, &mut pieces);
    harbour::lamps(track, scene, &mut pieces);
    tell(1.0);
    pieces
}

/// The light of the lamps beside the track, for the night. `None` if there are none.
pub fn pools(track: &Track, scene: &Scene) -> Option<Pools> {
    pools::pools(&track.parts(), scene)
}

/// Where trees and what grows below them are. Their shapes are from `read_trees`, which has to have `KINDS` of them.
pub fn trees(track: &Track, scene: &Scene) -> Vec<Tree> {
    trees::grown(&track.parts(), scene)
}

/// The same trees in plain shapes, for when there is no file with better ones.
pub fn plain_trees(track: &Track, scene: &Scene) -> Vec<Piece> {
    let mut pieces = Vec::new();
    trees::plain(&track.parts(), scene, &mut pieces);
    pieces
}

/// Cameras beside the track, for a lap that is watched. It takes some 100 ms.
pub fn posts(track: &Track) -> Vec<Post> {
    posts::all(track)
}

/// Whether no hill, wall or tree is between a camera at `eye` and a car in the middle of the road.
pub fn sees(track: &Track, eye: Vec3, distance: f64) -> bool {
    posts::sees(track, eye, distance, 0.0)
}

/// The ground alone, for the tests that compare it with where wheels stand.
#[cfg(test)]
fn only_ground(track: &Track) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let track = &track.parts();
    ground_pieces(track, &Stations::new(track, &Scene::default()), &mut pieces, |_| {});
    pieces
}

/// Kerbs with ribs alone, and the colours of their blocks on top of a rib.
#[cfg(test)]
fn only_ribs(track: &Track) -> (Vec<Piece>, [[f64; 3]; 2]) {
    let track = &track.parts();
    let mut pieces = Vec::new();
    let stations = Stations::new(track, &Scene::default());
    for (from, to) in stations.chunks() {
        stations.ribs(track, from, to, &mut pieces);
    }
    (pieces, [ground::RED.colour, ground::WHITE.colour])
}

/// Only what wheels can stand on. It says how much of it is done.
fn ground_pieces(track: &Parts, stations: &Stations, pieces: &mut Vec<Piece>, mut tell: impl FnMut(f64)) {
    let chunks = stations.chunks();
    for (i, &(from, to)) in chunks.iter().enumerate() {
        tell(i as f64 / chunks.len() as f64);
        let mut road = Builder::new();
        stations.road(track, from, to, &mut road);
        stations.kerbs(track, from, to, &mut road);
        road.finish_flat(pieces);
        stations.ribs(track, from, to, pieces);
        for side in 0..2 {
            let mut verge = Builder::new();
            stations.verge(track, from, to, side, &mut verge);
            verge.cut(&stations.shores);
            verge.finish_flat(pieces);
        }
    }
    ground::land(track, stations, pieces);
}
