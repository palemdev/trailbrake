//! The tracks of this run, each with a number: first those that come with the game and are offered, then the file that the
//! command line names, and then the player's own ones, from the folder `tracks` among their data. And the change from one to
//! another on the start screen.
//!
//! The next track is read and built beside the game, while the old one stays. Once it is there, the game ends and another
//! one begins in the same window, so nothing of the old track can stay behind. `play.rs` does that.

use crate::complain;
use crate::files::{stem, Built, Making, Progress};
use settings::{Setting, Settings, Values, TRACKS};
use store::{Kind, Store};

/// The one that stands in for one that can't be read.
pub const COMMON: usize = 0;

/// Which of their own tracks the player drove on last, by its place in their folder, since two folders may have files with
/// the same name. The settings only know the tracks of the game. It is empty after one of these.
const LAST: Kind = Kind { ending: ".txt", most_bytes: 1024 };
const LAST_NAME: &str = "own-track";
/// Some programs unpack a zip into a folder of its name, in which there is another one.
const MOST_DEPTH: usize = 2;
const LONGEST_NAME: usize = 32;
/// Each start reads all of the player's tracks for their names. Those of the game have about 50 kB.
const MOST_BYTES: u64 = 2 << 20;

#[derive(Clone, Copy, PartialEq)]
enum Origin {
    /// The number in `TRACKS`, and so in the settings.
    Shipped(usize),
    CommandLine,
    Own,
}

struct Entry {
    path: String,
    /// For whoever chooses one. No two have the same: the picture while a track loads goes by it too.
    name: String,
    about: String,
    origin: Origin,
}

pub struct Tracks {
    entries: Vec<Entry>,
    /// Of `--track`.
    given: Option<usize>,
    /// The player's own one of the last time.
    last: Option<usize>,
    /// Where the player's own ones are.
    folder: String,
}

impl Tracks {
    /// `folder` is the content's for tracks. `has_all` offers those too that players don't get yet.
    pub fn new(folder: &str, given: Option<String>, has_all: bool) -> Tracks {
        let mut entries = Vec::new();
        for (number, track) in TRACKS.iter().enumerate() {
            if track.is_ready || has_all {
                let (path, name) = (format!("{folder}/{}.track", track.file), String::from(track.name));
                entries.push(Entry { path, name, about: String::from(track.about), origin: Origin::Shipped(number) });
            }
        }
        let mut tracks = Tracks { entries, given: None, last: None, folder: String::new() };
        if let Some(path) = given {
            let known = tracks.entries.iter().position(|entry| entry.path == path);
            if known.is_none() {
                let (name, about) = (tracks.free_name(&path), String::from("From the command line, for this run only."));
                tracks.entries.push(Entry { path, name, about, origin: Origin::CommandLine });
            }
            tracks.given = Some(known.unwrap_or(tracks.entries.len() - 1));
        }
        tracks
    }

    /// The files in the folder `tracks` among the player's `data`. Each has the lines of the computer's drivers beside it, if
    /// it is to have opponents.
    pub fn add_own(&mut self, data: &str) {
        let (folder, mut paths) = (format!("{data}/tracks"), Vec::new());
        // Whoever gets a track from somebody else finds the place for it then. Without the player's folder, there is none yet.
        let _ = std::fs::create_dir(&folder);
        find_in(&folder, MOST_DEPTH, &mut paths);
        paths.sort_unstable();
        self.folder = folder;
        for path in paths {
            // The command line may name one of them, on Windows with other separators.
            let known = self.entries.iter().position(|entry| slashed(&entry.path) == slashed(&path));
            let about = format!("One of your own tracks: {}", self.place_of(&path));
            match known.and_then(|known| self.entries.get_mut(known)) {
                Some(known) => (known.origin, known.about) = (Origin::Own, about),
                None => self.entries.push(Entry { name: self.free_name(&path), path, about, origin: Origin::Own }),
            }
        }
        let last = std::fs::read_to_string(format!("{data}/{LAST_NAME}{}", LAST.ending)).unwrap_or_default();
        self.last = self.entries.iter().position(|entry| entry.origin == Origin::Own && self.place_of(&entry.path) == last.trim());
    }

    /// What the file calls its track, with a number if another one has that name already.
    fn free_name(&self, path: &str) -> String {
        let name = name_in(path);
        let is_free = |name: &String| self.entries.iter().all(|entry| entry.name != *name);
        let numbered = (2..).map(|number| format!("{name} {number}"));
        std::iter::once(name.clone()).chain(numbered).find(is_free).unwrap_or(name)
    }

    /// Where one of the player's own is in their folder.
    fn place_of(&self, path: &str) -> String {
        let (path, folder) = (slashed(path), slashed(&self.folder));
        let place = path.strip_prefix(&folder).map_or(path.as_str(), |place| place.trim_start_matches('/'));
        String::from(place)
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn path(&self, number: usize) -> &str {
        self.entries.get(number).map_or("", |entry| &entry.path)
    }

    /// For whoever chooses one.
    pub fn name(&self, number: usize) -> &str {
        self.entries.get(number).map_or("", |entry| &entry.name)
    }

    pub fn about(&self, number: usize) -> &str {
        self.entries.get(number).map_or("", |entry| &entry.about)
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
        let wanted = Origin::Shipped(values.choice(Setting::Track));
        self.given.or(self.last).or(self.entries.iter().position(|entry| entry.origin == wanted)).unwrap_or(COMMON)
    }

    /// The player drives on this one now, and the next time. One of the command line is for this run only.
    pub fn remember(&self, number: usize, settings: &mut Settings, store: &Store) {
        let Some(entry) = self.entries.get(number) else { return };
        let last = match entry.origin {
            Origin::Shipped(shipped) => {
                settings.choose(Setting::Track, shipped as f64);
                String::new()
            }
            Origin::Own => self.place_of(&entry.path),
            Origin::CommandLine => return,
        };
        // Who has no track of their own needs no file.
        if self.entries.iter().any(|entry| entry.origin == Origin::Own) {
            keep_last(&last, store);
        }
    }

    /// While the game begins on the player's own track of the last time, the next start doesn't count on it. So one that
    /// ends the game while it loads does that only once.
    pub fn doubt(&self, number: usize, store: &Store) {
        if self.last == Some(number) {
            keep_last("", store);
        }
    }

    /// It has loaded after all.
    pub fn trust(&self, number: usize, store: &Store) {
        if self.last == Some(number) {
            keep_last(&self.place_of(self.path(number)), store);
        }
    }
}

/// If it can't be written, it's only about where the next time begins.
fn keep_last(last: &str, store: &Store) {
    let _ = store.write(&LAST, LAST_NAME, format!("{last}\n").into_bytes());
}

/// Windows takes both separators.
fn slashed(path: &str) -> String {
    path.replace('\\', "/")
}

fn find_in(folder: &str, depth: usize, found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries {
        let Ok(entry) = entry else { continue };
        let Ok(name) = entry.file_name().into_string() else { continue };
        let path = format!("{folder}/{name}");
        let Ok(metadata) = entry.metadata() else { continue };
        if metadata.is_dir() && depth > 0 {
            find_in(&path, depth - 1, found);
        } else if metadata.is_file() && name.ends_with(".track") {
            if metadata.len() > MOST_BYTES {
                complain(&format!("{path} is left out: a track has {MOST_BYTES} bytes at most"));
                continue;
            }
            found.push(path);
        }
    }
}

/// What the file calls its track, or else its own name. Whether the rest of it can be read turns out once it is chosen.
fn name_in(path: &str) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let content = |line: &'_ str| -> String { String::from(line.split('#').next().unwrap_or("").trim()) };
    let mut lines = text.lines().map(content).skip_while(|line| line != "[track]").skip(1).take_while(|line| !line.starts_with('['));
    let name = lines.find_map(|line| Some(String::from(line.strip_prefix("name")?.trim_start().strip_prefix('=')?.trim()))).unwrap_or_default();
    let is_plain = |letter: char| letter == ' ' || letter.is_ascii_graphic() || "ÄÖÜäöüß".contains(letter);
    let is_good = !name.is_empty() && name.chars().count() <= LONGEST_NAME && name.chars().all(is_plain);
    if is_good { name } else { String::from(stem(path)) }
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
        let store = Store::new(None);
        tracks.remember(1, &mut settings, &store);
        tracks.remember(own, &mut settings, &store);
        assert!(settings.saved().choice(Setting::Track) == 1);
        // A file that is there already isn't a second one. This one is offered, since it was asked for.
        let same = Tracks::new("content/tracks", Some(String::from("content/tracks/falkenbruch.track")), true);
        assert!(same.count() == TRACKS.len() && same.first(&values(1)) == 0);
    }

    /// A folder for one test.
    struct Data(String);

    impl Data {
        fn new(name: &str) -> Data {
            let path = format!("{}/trailbrake-tracks-{}-{name}", std::env::temp_dir().display(), std::process::id());
            let _ = std::fs::remove_dir_all(&path);
            Data(path.replace('\\', "/"))
        }

        fn write(&self, file: &str, text: &str) {
            let path = format!("{}/{file}", self.0);
            let (folder, _) = path.rsplit_once('/').unwrap();
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(&path, text).unwrap();
        }

        fn tracks(&self, given: Option<&str>) -> Tracks {
            let mut tracks = Tracks::new("content/tracks", given.map(String::from), true);
            tracks.add_own(&self.0);
            tracks
        }

        /// What the player drives on now, and with what the game begins the next time.
        fn next(&self, now: usize, settings: &mut Settings) -> String {
            let (tracks, store) = (self.tracks(None), Store::new(Some(self.0.clone())));
            tracks.remember(now, settings, &store);
            assert!(store.finish(std::time::Duration::from_secs(10)));
            let tracks = self.tracks(None);
            String::from(tracks.name(tracks.first(settings.saved())))
        }
    }

    impl Drop for Data {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_players_own_tracks_come_after_the_games() {
        let data = Data::new("list");
        assert!(data.tracks(None).count() == TRACKS.len());
        data.write("tracks/mein-oel.track", "# A comment, name = No\n[track] # This one\nname = Mein Öl # Yes\n[stands]\nname = No\n");
        data.write("tracks/mein-oel.gt3.line", "");
        data.write("tracks/friend/friend/loop.track", "[track]\nstart = 5\n[stands]\nname = No\n");
        data.write("tracks/a/b/c/deep.track", "");
        data.write("tracks/odd.track", "[track]\nname = \u{1f600}\n");
        // Nobody waits for a file that is far too large.
        data.write("tracks/huge.track", "");
        std::fs::File::options().write(true).open(format!("{}/tracks/huge.track", data.0)).unwrap().set_len(MOST_BYTES + 1).unwrap();
        let tracks = data.tracks(None);
        let names: Vec<&str> = (TRACKS.len()..tracks.count()).map(|number| tracks.name(number)).collect();
        assert!(names == ["loop", "Mein Öl", "odd"], "{names:?}");
        assert!(tracks.named("mein-oel") == Some(TRACKS.len() + 1) && tracks.first(&values(1)) == 1);
        // The command line may name one of them, and then it is no second one.
        for path in [format!("{}/tracks/mein-oel.track", data.0), format!("{}\\tracks\\mein-oel.track", data.0)] {
            let tracks = data.tracks(Some(&path));
            assert!(tracks.count() == TRACKS.len() + 3 && tracks.first(&values(1)) == TRACKS.len());
            assert!(tracks.about(TRACKS.len()) == "One of your own tracks: mein-oel.track" && tracks.path(TRACKS.len()) == path);
        }
    }

    #[test]
    fn no_two_tracks_have_the_same_name() {
        let data = Data::new("same");
        for file in ["a/loop", "b/loop"] {
            data.write(&format!("tracks/{file}.track"), "[track]\nname = Rabenkamm\n");
        }
        let tracks = data.tracks(None);
        let own = TRACKS.len();
        assert!(tracks.name(1) == "Rabenkamm" && tracks.name(own) == "Rabenkamm 2" && tracks.name(own + 1) == "Rabenkamm 3");
        assert!(tracks.about(own + 1) == "One of your own tracks: b/loop.track");
    }

    #[test]
    fn a_track_that_ends_the_game_does_it_once() {
        let data = Data::new("doubt");
        let mut settings = Settings::new(Values::standard());
        data.write("tracks/loop.track", "");
        let own = TRACKS.len();
        assert!(data.next(own, &mut settings) == "loop");
        let began = |trusts: bool| {
            let (tracks, store) = (data.tracks(None), Store::new(Some(data.0.clone())));
            tracks.doubt(own, &store);
            if trusts {
                tracks.trust(own, &store);
            }
            assert!(store.finish(std::time::Duration::from_secs(10)));
            data.tracks(None).first(&values(1))
        };
        assert!(began(true) == own && began(false) == 1);
    }

    #[test]
    fn the_next_time_begins_where_the_last_one_ended() {
        let data = Data::new("last");
        let mut settings = Settings::new(Values::standard());
        assert!(data.next(1, &mut settings) == "Rabenkamm");
        assert!(std::fs::metadata(format!("{}/own-track.txt", data.0)).is_err());
        data.write("tracks/loop.track", "");
        assert!(data.next(TRACKS.len(), &mut settings) == "loop" && data.next(0, &mut settings) == "Falkenbruchring");
        assert!(data.next(1, &mut settings) == "Rabenkamm" && data.next(TRACKS.len(), &mut settings) == "loop");
        // Another folder has a file with the same name, and comes first.
        data.write("tracks/friend/loop.track", "[track]\nname = Friend\n");
        assert!(data.next(TRACKS.len() + 1, &mut settings) == "loop" && data.next(TRACKS.len(), &mut settings) == "Friend");
        // The same one, as the command line of Windows may name it.
        let given = format!("{}\\tracks\\loop.track", data.0);
        let (tracks, store) = (data.tracks(Some(&given)), Store::new(Some(data.0.clone())));
        tracks.remember(tracks.first(settings.saved()), &mut settings, &store);
        assert!(store.finish(std::time::Duration::from_secs(10)));
        let tracks = data.tracks(None);
        assert!(tracks.name(tracks.first(settings.saved())) == "loop");
        // It is gone, and the settings still have the one before it.
        std::fs::remove_file(format!("{}/tracks/loop.track", data.0)).unwrap();
        let tracks = data.tracks(None);
        assert!(tracks.name(tracks.first(settings.saved())) == "Rabenkamm");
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
