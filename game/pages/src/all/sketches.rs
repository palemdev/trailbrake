//! Small maps of the tracks that servers drive on, made one after the other while the game goes on.

use canvas::Map;
use content::files::{start_outline, Making};
use math::Vec3;

/// In units of `MAP_SIZE`, so that the line is clear where the map is drawn at a third of that.
const LINE: f64 = 7.5;

#[derive(Default)]
pub struct Sketches {
    /// By the tracks' files. `None` for one that can't be read, so that it isn't tried again.
    known: Vec<(String, Option<Map>)>,
    making: Option<(String, Making<Option<Vec<Vec3>>>)>,
}

impl Sketches {
    pub fn of(&self, path: &str) -> Option<&Map> {
        self.known.iter().find(|(known, _)| known == path).and_then(|(_, map)| map.as_ref())
    }

    /// Once per frame while these are to be seen.
    pub fn pass(&mut self, paths: &[&str]) {
        match self.making.take() {
            Some((path, making)) if making.is_done() => {
                let outline = making.take().ok().flatten();
                self.known.push((path, outline.and_then(|outline| Map::with_line(&outline, LINE))));
            }
            Some(other) => self.making = Some(other),
            None => {
                let next = paths.iter().find(|path| !self.known.iter().any(|(known, _)| known == *path));
                self.making = next.map(|path| (String::from(*path), start_outline(path)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Tests have no content, and the picture of the page shows the good ones.
    #[test]
    fn a_track_that_is_not_there_is_tried_once() {
        let (paths, began) = (["nowhere.track", "nor-here.track"], Instant::now());
        let mut sketches = Sketches::default();
        while sketches.known.len() < 2 && began.elapsed() < Duration::from_secs(20) {
            sketches.pass(&paths);
        }
        assert!(sketches.known.len() == 2 && sketches.of(paths[0]).is_none());
        sketches.pass(&paths);
        assert!(sketches.making.is_none());
    }
}
