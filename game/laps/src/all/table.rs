//! The laps of one car on this track, with their files.
//!
//! A folder in the player's own holds a file for each, such as `laps/falkenbruch/roadster/0115604-2026-12-24-141502z.lap`.
//! At first only the heads are read, and of the paths just the one that the ghost needs. Which laps are kept follows from
//! the laps themselves in `is_kept`, so there is no second file that could say something else.

use std::sync::Arc;
use std::thread::{self, JoinHandle};
use store::{Answer, Kind, Problem, Store, Ticket};
use timing::{Pace, Splits};
use trace::file::{self, FileError, HEAD_ROOM};
use trace::{Path, View};

use super::head::{Head, Rules};

pub(super) const LAP: Kind = Kind { ending: ".lap", most_bytes: 67_108_864 };
/// Beside the folder: which lap the player has picked.
const NOTE: Kind = Kind { ending: ".txt", most_bytes: 4096 };
/// So many of the quickest laps are kept.
const KEPT: usize = 10;
/// No more heads are read. The quickest laps come first, since their names begin with the time.
const MOST_FILES: usize = 400;
/// So many heads at a time, which leaves room in the store's queue for others.
const AT_ONCE: usize = 24;
/// How often a save is tried while the store has too much to do.
const TRIES: u32 = 100;
/// Between two looks at a path for its pace, in ticks.
const PACE_EVERY: u64 = 20;

/// A lap from line to line that one can drive against.
#[derive(Debug)]
pub(super) struct Kept {
    pub(super) ticks: u64,
    pub(super) splits: Splits,
    /// Its times are those of the drive that it was cut out of.
    pub(super) path: Path,
    pub(super) pace: Pace,
}

/// Why the player drives against this lap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rival {
    Best,
    /// By the player, in the list.
    Picked,
    /// The best one from before the driving, the car or the lap clock changed. The times don't compare.
    Earlier,
}

/// What a lap goes against, from its first tick to its last.
#[derive(Clone, Debug, Default)]
pub(super) struct Goal {
    pub(super) ghost: Option<(Rival, Arc<Kept>)>,
    pub(super) best: Option<u64>,
    /// The least time in each sector.
    pub(super) sectors: Vec<u64>,
}

impl Goal {
    /// The one that the lap is measured by. An earlier one only drives along.
    pub(super) fn measure(&self) -> Option<&Kept> {
        match &self.ghost {
            Some((Rival::Best | Rival::Picked, kept)) => Some(kept),
            _ => None,
        }
    }
}

enum Saving {
    /// Still to be written, after so many tries.
    New(u32),
    Writing(Ticket, u32),
    Saved,
    /// It lasts until the game ends.
    Failed,
}

pub(super) struct Entry {
    /// Of its file.
    pub(super) name: String,
    pub(super) head: Head,
    pub(super) kept: Option<Arc<Kept>>,
    saving: Saving,
    /// Its path can't be read.
    pub(super) is_broken: bool,
}

/// A path on its way from the disk.
pub(super) enum Loading {
    Reading(Ticket),
    /// It takes some milliseconds, so it isn't done between two frames.
    Opening(JoinHandle<Option<Opened>>),
}

impl Loading {
    /// Itself again while it takes its time, and then the lap or why there is none. `length` is that of the track.
    pub(super) fn pass(self, length: f64) -> Result<Loading, Result<Opened, String>> {
        match self {
            Loading::Reading(ticket) => match ticket.take() {
                None => Ok(Loading::Reading(ticket)),
                Some(Ok(Answer::Bytes(bytes))) => Ok(Loading::Opening(thread::spawn(move || open(&bytes, length)))),
                Some(Ok(_)) => Err(Err(String::from("its file can't be read"))),
                Some(Err(problem)) => Err(Err(told(&problem))),
            },
            Loading::Opening(thread) if !thread.is_finished() => Ok(Loading::Opening(thread)),
            Loading::Opening(thread) => match thread.join() {
                Ok(Some(opened)) => Err(Ok(opened)),
                _ => Err(Err(String::from("its file is damaged"))),
            },
        }
    }
}

/// A lap's file.
pub(super) struct Opened {
    pub(super) head: Head,
    pub(super) kept: Kept,
}

/// Takes any bytes. `None` if they aren't a lap of a track with this length.
pub(super) fn open(bytes: &[u8], length: f64) -> Option<Opened> {
    let (text, path) = file::read(bytes).ok()?;
    let head = Head::of(&text)?;
    if path.end() - path.start() != head.ticks || !path.breaks().is_empty() {
        return None;
    }
    let mut view = View::new(path.clone());
    let mut places = Vec::new();
    let mut ticks = 0;
    loop {
        if let Some(place) = view.at((path.start() + ticks) as f64).snapshot.place {
            places.push((place.distance, ticks));
        }
        if ticks == head.ticks {
            break;
        }
        ticks = (ticks + PACE_EVERY).min(head.ticks);
    }
    let pace = Pace::new(length, places)?;
    let kept = Kept { ticks: head.ticks, splits: Splits::of(&head.splits), path, pace };
    Some(Opened { head, kept })
}

pub(super) struct Table {
    /// The name of the car, and of the folder in the player's own.
    pub(super) car: String,
    folder: String,
    pub(super) entries: Vec<Entry>,
    pub(super) picked: Option<String>,
    /// False until the store has been asked, without a folder too.
    has_begun: bool,
    /// Without a folder nothing is saved, and nobody is told: the settings have done so.
    has_folder: bool,
    list: Option<Ticket>,
    note: Option<Ticket>,
    /// Names whose heads are still to be read, the next one last.
    unread: Vec<String>,
    heads: Vec<(String, Ticket)>,
    /// Every file of the folder is known, so one may be deleted.
    is_whole: bool,
    /// Whether the player has picked a lap is known.
    knows_note: bool,
    /// Files that are no laps or damaged ones, and those of newer versions of the format.
    pub(super) unreadable: usize,
    pub(super) newer: usize,
    loading: Option<(String, Loading)>,
    /// Nobody waits for these.
    asides: Vec<Ticket>,
    /// The player has heard that laps can't be saved.
    has_told: bool,
    notice: String,
}

impl Table {
    pub(super) fn new(track: &str, car: &str) -> Table {
        Table {
            car: String::from(car),
            folder: format!("laps/{}/{}", plain(track), plain(car)),
            entries: Vec::new(),
            picked: None,
            has_begun: false,
            has_folder: true,
            list: None,
            note: None,
            unread: Vec::new(),
            heads: Vec::new(),
            is_whole: false,
            knows_note: false,
            unreadable: 0,
            newer: 0,
            loading: None,
            asides: Vec::new(),
            has_told: false,
            notice: String::new(),
        }
    }

    pub(super) fn is_reading(&self) -> bool {
        self.list.is_some() || !self.unread.is_empty() || !self.heads.is_empty()
    }

    pub(super) fn take_notice(&mut self) -> Option<String> {
        if self.notice.is_empty() { None } else { Some(std::mem::take(&mut self.notice)) }
    }

    fn path_of(&self, name: &str) -> String {
        format!("{}/{name}", self.folder)
    }

    pub(super) fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.name == name)
    }

    /// A lap that has just ended, if it is one of those that are kept. `stamp` is the time of now for its name.
    pub(super) fn add(&mut self, head: Head, kept: Kept, stamp: &str) {
        let base = format!("{:07}-{}", head.ticks, plain(stamp));
        let mut name = base.clone();
        let mut number = 2;
        while self.entries.iter().any(|entry| entry.name == name) {
            name = format!("{base}-{number}");
            number += 1;
        }
        let rules = head.rules;
        let kept = Some(Arc::new(kept));
        self.entries.push(Entry { name: name.clone(), head, kept, saving: Saving::New(0), is_broken: false });
        if !self.is_kept(&name, rules) {
            self.entries.pop();
        }
        // What isn't on the disk only takes up memory once it is pushed out.
        let gone: Vec<String> = self
            .entries
            .iter()
            .filter(|entry| matches!(entry.saving, Saving::Failed) || !self.has_folder)
            .filter(|entry| entry.head.rules == rules && !self.is_kept(&entry.name, rules))
            .map(|entry| entry.name.clone())
            .collect();
        self.entries.retain(|entry| !gone.contains(&entry.name));
    }

    /// The laps that can be compared, from the quickest on. Of two with the same time, the earlier one comes first.
    fn in_order(&self, rules: Rules) -> Vec<&Entry> {
        let mut order: Vec<&Entry> = self.entries.iter().filter(|entry| entry.head.rules == rules).collect();
        order.sort_by_key(|entry| (entry.head.ticks, entry.head.time));
        order
    }

    /// Whether a lap is among the quickest, has the best time of a sector, or is the one that the player picked.
    fn is_kept(&self, name: &str, rules: Rules) -> bool {
        let order = self.in_order(rules);
        if order.iter().take(KEPT).any(|entry| entry.name == name) || self.picked.as_deref() == Some(name) {
            return true;
        }
        let sectors = order.iter().map(|entry| entry.head.splits.len()).max().unwrap_or(0);
        (0..sectors).any(|sector| {
            let quickest = order
                .iter()
                .filter(|entry| sector < entry.head.splits.len())
                .min_by_key(|entry| (entry.head.splits[sector], entry.head.time));
            quickest.is_some_and(|entry| entry.name == name)
        })
    }

    pub(super) fn sectors(&self, rules: Rules) -> Vec<u64> {
        let mut best: Vec<u64> = Vec::new();
        for entry in &self.entries {
            if entry.head.rules != rules {
                continue;
            }
            for (i, &ticks) in entry.head.splits.iter().enumerate() {
                match best.get_mut(i) {
                    Some(best) => *best = ticks.min(*best),
                    None => best.push(ticks),
                }
            }
        }
        best
    }

    /// The lap that the ghost drives, whether its path is here yet or not.
    fn rival(&self, rules: Rules) -> Option<(Rival, &Entry)> {
        if let Some(entry) = self.picked.as_ref().and_then(|name| self.entry(name)) {
            if entry.head.rules == rules && !entry.is_broken {
                return Some((Rival::Picked, entry));
            }
        }
        let order = self.in_order(rules);
        if !order.is_empty() {
            return order.into_iter().find(|entry| !entry.is_broken).map(|entry| (Rival::Best, entry));
        }
        // While the files are being read, there may still be one of today's.
        if self.is_reading() {
            return None;
        }
        let earlier = || self.entries.iter().filter(|entry| entry.head.rules.track == rules.track && !entry.is_broken);
        let last = earlier().max_by_key(|entry| entry.head.time)?.head.rules;
        earlier()
            .filter(|entry| entry.head.rules == last)
            .min_by_key(|entry| (entry.head.ticks, entry.head.time))
            .map(|entry| (Rival::Earlier, entry))
    }

    pub(super) fn goal(&self, rules: Rules) -> Goal {
        let ghost = self.rival(rules).and_then(|(rival, entry)| entry.kept.clone().map(|kept| (rival, kept)));
        let best = self.in_order(rules).first().map(|entry| entry.head.ticks);
        Goal { ghost, best, sectors: self.sectors(rules) }
    }

    /// Once per frame. `rules` are those of the present car if this is its table.
    pub(super) fn pass(&mut self, store: &Store, rules: Option<Rules>, length: f64) {
        if !self.has_begun {
            self.has_begun = true;
            self.note = Some(store.read(&NOTE, &self.folder));
            self.list = Some(store.list(&LAP, &self.folder));
        }
        self.take_note();
        self.take_list();
        self.take_heads(store);
        self.save(store);
        if let Some(rules) = rules {
            self.load(store, rules, length);
        }
        self.asides.retain(|ticket| ticket.take().is_none());
    }

    fn take_note(&mut self) {
        let Some(answer) = self.note.as_ref().and_then(|note| note.take()) else { return };
        self.note = None;
        self.knows_note = matches!(answer, Ok(_) | Err(Problem::Missing));
        // A choice that was made meanwhile counts.
        if let (Ok(Answer::Bytes(bytes)), None) = (answer, &self.picked) {
            let text = String::from_utf8(bytes).unwrap_or_default();
            self.picked = tb_text::read_leniently(&text, |from| from.words_if("laps", "picked")).value;
        }
    }

    fn take_list(&mut self) {
        let Some(answer) = self.list.as_ref().and_then(|list| list.take()) else { return };
        self.list = None;
        match answer {
            Ok(Answer::Files(files)) => {
                self.is_whole = files.len() <= MOST_FILES && self.knows_note;
                self.unread = files.into_iter().take(MOST_FILES).map(|file| file.name).collect();
                self.unread.reverse();
            }
            Err(Problem::Busy) => self.has_folder = false,
            Ok(_) => {}
            Err(problem) => self.notice = format!("Your laps can't be read: {}", told(&problem)),
        }
    }

    fn take_heads(&mut self, store: &Store) {
        while self.heads.len() < AT_ONCE {
            let Some(name) = self.unread.pop() else { break };
            // One of this run, which was saved before the list was made.
            if self.entry(&name).is_none() {
                let ticket = store.read_start(&LAP, &self.path_of(&name), HEAD_ROOM);
                self.heads.push((name, ticket));
            }
        }
        let mut waiting = Vec::new();
        for (name, ticket) in std::mem::take(&mut self.heads) {
            let Some(answer) = ticket.take() else {
                waiting.push((name, ticket));
                continue;
            };
            match answer {
                Ok(Answer::Bytes(bytes)) => match file::read_head(&bytes).map(|text| Head::of(&text)) {
                    Ok(Some(head)) => {
                        self.entries.push(Entry { name, head, kept: None, saving: Saving::Saved, is_broken: false });
                    }
                    Err(FileError::OtherVersion(_)) => self.newer += 1,
                    _ => self.unreadable += 1,
                },
                // Somebody deleted it.
                Err(Problem::Missing) => {}
                Err(Problem::Busy) => self.unread.push(name),
                _ => self.unreadable += 1,
            }
        }
        self.heads = waiting;
    }

    /// Writes what is new, and deletes what a lap that is safe on the disk has pushed out.
    fn save(&mut self, store: &Store) {
        if !self.has_folder {
            return;
        }
        let mut saved = None;
        for at in 0..self.entries.len() {
            let next = match std::mem::replace(&mut self.entries[at].saving, Saving::Failed) {
                Saving::New(tries) => self.write(store, at, tries),
                Saving::Writing(ticket, tries) => match ticket.take() {
                    None => Saving::Writing(ticket, tries),
                    Some(Ok(_)) => {
                        saved = Some(self.entries[at].head.rules);
                        Saving::Saved
                    }
                    Some(Err(Problem::Busy)) if tries < TRIES => Saving::New(tries + 1),
                    Some(Err(problem)) => {
                        self.tell_failure(&told(&problem));
                        Saving::Failed
                    }
                },
                same => same,
            };
            self.entries[at].saving = next;
        }
        if let Some(rules) = saved {
            self.clear_out(store, rules);
        }
    }

    fn write(&mut self, store: &Store, at: usize, tries: u32) -> Saving {
        let entry = &self.entries[at];
        let bytes = entry.kept.as_ref().and_then(|kept| file::write(&entry.head.text(), &kept.path));
        match bytes {
            Some(bytes) => Saving::Writing(store.write(&LAP, &self.path_of(&entry.name), bytes), tries),
            None => {
                self.tell_failure("the lap is too long");
                Saving::Failed
            }
        }
    }

    fn tell_failure(&mut self, reason: &str) {
        if !self.has_told {
            self.has_told = true;
            self.notice = format!("Your laps can't be saved, and last until the game ends: {reason}");
        }
    }

    /// Only laps of these rules, whose files are known in full, and that are on the disk.
    fn clear_out(&mut self, store: &Store, rules: Rules) {
        if !self.is_whole || self.is_reading() {
            return;
        }
        let gone: Vec<String> = self
            .entries
            .iter()
            .filter(|entry| entry.head.rules == rules && matches!(entry.saving, Saving::Saved))
            .filter(|entry| !self.is_kept(&entry.name, rules))
            .map(|entry| entry.name.clone())
            .collect();
        for name in gone {
            self.remove(store, &name);
        }
    }

    fn remove(&mut self, store: &Store, name: &str) {
        let Some(at) = self.entries.iter().position(|entry| entry.name == name) else { return };
        let entry = self.entries.remove(at);
        // The store does everything in order, so one that is being written is gone after that.
        if !matches!(entry.saving, Saving::New(_)) {
            self.asides.push(store.delete(&LAP, &self.path_of(name)));
        }
    }

    /// The player doesn't want this lap any more.
    pub(super) fn delete(&mut self, store: &Store, name: &str) {
        self.remove(store, name);
        if self.picked.as_deref() == Some(name) {
            self.pick(store, None);
        }
    }

    /// The ghost of the next lap. `None` is the best lap, whichever that is.
    pub(super) fn pick(&mut self, store: &Store, name: Option<&str>) {
        self.picked = name.map(String::from);
        let mut to = tb_text::Writer::new();
        if let Some(name) = name {
            to.words("laps", "picked", name);
        }
        let text = to.finish("The lap that the ghost drives. Without one, it is the best.");
        self.asides.push(store.write(&NOTE, &self.folder, text.into_bytes()));
    }

    /// Fetches the path of the ghost if that isn't here, and lets go of all others that are on the disk.
    fn load(&mut self, store: &Store, rules: Rules, length: f64) {
        if let Some((name, loading)) = self.loading.take() {
            match loading.pass(length) {
                Ok(loading) => self.loading = Some((name, loading)),
                Err(outcome) => {
                    if let Some(entry) = self.entries.iter_mut().find(|entry| entry.name == name) {
                        match outcome {
                            Ok(Opened { kept, .. }) if kept.ticks == entry.head.ticks => entry.kept = Some(Arc::new(kept)),
                            // The next best one takes its place.
                            _ => entry.is_broken = true,
                        }
                    }
                }
            }
        }
        if self.loading.is_some() {
            return;
        }
        let Some((_, entry)) = self.rival(rules) else { return };
        let (name, is_here) = (entry.name.clone(), entry.kept.is_some());
        if !is_here {
            let ticket = store.read(&LAP, &self.path_of(&name));
            self.loading = Some((name, Loading::Reading(ticket)));
            return;
        }
        for entry in &mut self.entries {
            if entry.name != name && matches!(entry.saving, Saving::Saved) {
                entry.kept = None;
            }
        }
    }

    /// For watching a lap.
    pub(super) fn fetch(&self, store: &Store, name: &str) -> Loading {
        Loading::Reading(store.read(&LAP, &self.path_of(name)))
    }

    #[cfg(test)]
    pub(super) fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    /// A lap isn't on the disk yet, and may still get there.
    pub(super) fn is_saving(&self) -> bool {
        let waits = |entry: &Entry| matches!(entry.saving, Saving::New(_) | Saving::Writing(..));
        self.has_folder && self.entries.iter().any(waits)
    }
}

pub(super) fn told(problem: &Problem) -> String {
    match problem {
        Problem::Missing => String::from("its file is gone"),
        Problem::TooLarge => String::from("the file is too large"),
        Problem::BadName => String::from("the file's name can't be used"),
        Problem::Busy => String::from("the disk is busy"),
        Problem::Other(words) => words.clone(),
    }
}

/// A part of a file's name that `store` takes.
fn plain(name: &str) -> String {
    let mut plain = String::new();
    for letter in name.chars() {
        if plain.len() < 40 {
            plain.push(if letter.is_ascii_alphanumeric() { letter.to_ascii_lowercase() } else { '-' });
        }
    }
    if plain.is_empty() { String::from("x") } else { plain }
}
