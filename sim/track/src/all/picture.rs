use super::range::Range;
#[derive(Clone, Copy, Debug)]
pub(super) struct Stand { pub range: Range, pub side: usize, pub offset: f64, pub depth: f64, pub height: f64 }
#[derive(Clone, Copy, Debug)]
pub(super) struct Forest { pub range: Range, pub side: usize, pub offset: f64, pub depth: f64, pub density: f64 }
#[derive(Clone, Debug)]
pub(super) struct Scenery { pub stands: Vec<Stand>, pub forests: Vec<Forest> }
pub(super) fn pieces(_t: &super::Track) -> Vec<super::Piece> { Vec::new() }
