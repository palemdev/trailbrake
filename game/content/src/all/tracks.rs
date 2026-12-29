//! The tracks of this run, each with a number: first those that come with the game and are offered, and then the file that
//! the command line names. And the change from one to another on the start screen.
//!
//! The next track is read and built beside the game, while the old one stays. Once it is there, the game ends and another
//! one begins in the same window, so nothing of the old track can stay behind. `play.rs` does that.

use crate::files::{stem, Built, Making, Progress};
use settings::{Setting, Settings, Values, TRACKS};

/// The one that stands in for one that can't be read.
pub const COMMON: usize = 0;

struct Entry {
    path: String,
    /// In `TRACKS`, and so in the settings.
    shipped: Option<usize>,
}

pub struct Tracks {
    entries: Vec<Entry>,
    /// Of `--track`.
    given: Option<usize>,
}

impl Tracks {
    /// `folder` is the content's for tracks. `has_all` offers those too that players don't get yet.
    pub fn new(folder: &str, given: Option<String>, has_all: bool) -> Tracks {
        let mut entries = Vec::new();
        for (number, track) in TRACKS.iter().enumerate() {
            if track.is_ready || has_all {
                entries.push(Entry { path: format!("{folder}/{}.track", track.file), shipped: Some(number) });
            }
        }
        let mut tracks = Tracks { entries, given: None };
        if let Some(path) = given {
            let known = tracks.entries.iter().position(|entry| entry.path == path);
            if known.is_none() {
                tracks.entries.push(Entry { path, shipped: None });
            }
            tracks.given = Some(known.unwrap_or(tracks.entries.len() - 1));
        }
        tracks
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn path(&self, number: usize) -> &str {
        self.entries.get(number).map_or("", |entry| &entry.path)
    }

    /// For whoever chooses one.
    pub fn name(&self, number: usize) -> &str {
        let shipped = self.entries.get(number).and_then(|entry| entry.shipped);
        shipped.map_or(stem(self.path(number)), |shipped| TRACKS[shipped].name)
    }

    pub fn about(&self, number: usize) -> &str {
        let shipped = self.entries.get(number).and_then(|entry| entry.shipped);
        shipped.map_or("From the command line, for this run only.", |shipped| TRACKS[shipped].about)
    }

    /// The one that a server means by this name. Of two, it is the one that comes with the game.
    pub fn named(&self, name: &str) -> Option<usize> {
        // Those come first.
        (0..self.count()).find(|number| stem(self.path(*number)) == name)
    }

    /// Of `--track`.
    pub fn given(&self) -> Option<usize> {
        self.given
    }

    /// The one to begin with. The settings may name one that isn't offered now.
    pub fn first(&self, values: &Values) -> usize {
        let wanted = Some(values.choice(Setting::Track));
        self.given.or(self.entries.iter().position(|entry| entry.shipped == wanted)).unwrap_or(COMMON)
    }

    /// The player drives on this one now. The settings can't name one of the command line.
    pub fn remember(&self, number: usize, settings: &mut Settings) {
        if let Some(shipped) = self.entries.get(number).and_then(|entry| entry.shipped) {
            settings.choose(Setting::Track, shipped as f64);
        }
    }
}

/// Another track, by its number in `Tracks`, on its way.
pub struct Coming<T> {
    on_its_way: Option<(usize, Making<Result<T, String>>)>,
    progress: Progress,
}

/// With its picture, which the graphics card doesn't have yet.
pub type NextTrack = Coming<Built>;

impl<T> Coming<T> {
    pub fn nothing() -> Coming<T> {
        Coming { on_its_way: None, progress: Progress::new() }
    }

    /// The player wants this one, of which `present` is there. What was on its way for another one is forgotten.
    pub fn choose(&mut self, number: usize, present: usize, start: impl FnOnce(&Progress) -> Making<Result<T, String>>) {
        if self.on_its_way.as_ref().is_some_and(|(coming, _)| *coming == number) {
            return;
        }
        self.progress = Progress::new();
        self.on_its_way = if number == present { None } else { Some((number, start(&self.progress))) };
    }

    /// Of the one on its way.
    pub fn progress(&self) -> Option<&Progress> {
        self.on_its_way.as_ref().map(|_| &self.progress)
    }

    /// Whether `take` would give one that can be had.
    pub fn is_there(&self) -> bool {
        self.on_its_way.as_ref().is_some_and(|(_, making)| making.is_done()) && !self.progress.has_failed()
    }

    pub fn number(&self) -> Option<usize> {
        self.on_its_way.as_ref().map(|(number, _)| *number)
    }

    /// Once it is there, or it is known why it can't be.
    pub fn take(&mut self) -> Option<(usize, Result<T, String>)> {
        if !self.on_its_way.as_ref().is_some_and(|(_, making)| making.is_done()) {
            return None;
        }
        let (number, making) = self.on_its_way.take()?;
        Some((number, making.take().and_then(|made| made)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::making;

    fn values(track: usize) -> Values {
        let mut settings = Settings::new(Values::standard());
        settings.choose(Setting::Track, track as f64);
        *settings.present()
    }

    /// The settings go by `TRACKS`, of which a release may not offer all.
    #[test]
    fn a_track_that_isnt_offered_gives_way() {
        let all = Tracks::new("content/tracks", None, true);
        assert!(all.count() == TRACKS.len() && all.path(1) == "content/tracks/rabenkamm.track" && all.name(1) == "Rabenkamm");
        assert!((0..TRACKS.len()).all(|track| all.first(&values(track)) == track));
        let offered = Tracks::new("content/tracks", None, false);
        for (number, track) in TRACKS.iter().enumerate() {
            let first = offered.first(&values(number));
            assert!(offered.named(track.file).is_some() == track.is_ready && all.named(track.file) == Some(number));
            assert!(offered.name(first) == if track.is_ready { track.name } else { TRACKS[COMMON].name });
        }
    }

    #[test]
    fn the_command_line_beats_the_settings_and_doesnt_get_into_them() {
        let mut settings = Settings::new(Values::standard());
        let tracks = Tracks::new("content/tracks", Some(String::from("mine/own.track")), true);
        let own = tracks.first(&values(1));
        assert!(own == TRACKS.len() && tracks.name(own) == "own" && tracks.given() == Some(own));
        assert!(tracks.named("own") == Some(own) && tracks.named("other").is_none());
        tracks.remember(1, &mut settings);
        tracks.remember(own, &mut settings);
        assert!(settings.saved().choice(Setting::Track) == 1);
        // A file that is there already isn't a second one. This one is offered, since it was asked for.
        let same = Tracks::new("content/tracks", Some(String::from("content/tracks/falkenbruch.track")), true);
        assert!(same.count() == TRACKS.len() && same.first(&values(1)) == 0);
    }

    fn wait(coming: &mut Coming<u32>) -> (usize, Result<u32, String>) {
        loop {
            if let Some(there) = coming.take() {
                return there;
            }
            std::thread::yield_now();
        }
    }

    fn until_made(coming: &Coming<u32>) {
        while !coming.on_its_way.as_ref().is_some_and(|(_, making)| making.is_done()) {
            std::thread::yield_now();
        }
    }

    #[test]
    fn the_last_choice_counts() {
        let mut coming = Coming::nothing();
        coming.choose(1, 0, |_| making(|| Ok(10)));
        coming.choose(2, 0, |_| making(|| Ok(20)));
        // The same one again doesn't begin anew.
        coming.choose(2, 0, |_| panic!());
        until_made(&coming);
        assert!(coming.is_there());
        assert!(coming.number() == Some(2) && wait(&mut coming) == (2, Ok(20)));
        // Back to the one that is there.
        coming.choose(1, 0, |_| making(|| Ok(10)));
        coming.choose(0, 0, |_| panic!());
        assert!(coming.number().is_none() && coming.take().is_none());
        coming.choose(1, 0, |progress| {
            let progress = progress.clone();
            making(move || {
                progress.fail();
                Err(String::from("no"))
            })
        });
        // The world stays bright for one that won't come.
        until_made(&coming);
        assert!(!coming.is_there());
        assert!(wait(&mut coming) == (1, Err(String::from("no"))) && coming.number().is_none());
    }
}
