//! Records each drive into a file of its own, for `sim/replay` to play back, and each race for `sim/race/tape`.
//!
//! The car's thread hands over a block once a second and never waits for the disk: a thread of its own writes. If that
//! fails, the game says so once, this drive goes on without a recording, and the next one tries again. A game that ends
//! early leaves a good recording that lacks a second at most.

use content::complain;
use replay::{CarFile, Header, Recorder, TrackFile};
use race::Order;
use racecraft::Contest;
use session::{Jump, RaceTape, Tape};
use sim::State;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};
use tb_types::{ControlInput, Weather};

/// The folder keeps so many recordings of each kind, and the oldest ones go.
const KEPT: usize = 100;
const DRIVES: &str = ".replay";
const RACES: &str = ".race";
/// If the name of this second is taken, so many later ones are tried.
const LATER: u64 = 10;

/// What a recording begins with, apart from the car.
#[derive(Clone)]
pub struct Label {
    pub track: TrackFile,
    pub weather: Weather,
    /// For the recording's own name.
    pub track_name: String,
    pub program: String,
}

/// Between the car's thread and the one that writes. Both hold the lock only to move a block.
struct Exchange {
    /// With the number of the drive.
    full: Vec<(u64, Vec<u8>)>,
    /// Written, and ready to be filled again.
    empty: Vec<Vec<u8>>,
    is_finished: bool,
    /// The last drive whose file couldn't be written.
    failed: Option<u64>,
    /// Of the last file that was begun.
    path: Option<String>,
}

type Shared = Arc<(Mutex<Exchange>, Condvar)>;

/// The car's thread's end of the exchange. The writer ends some time after this is dropped.
struct Outlet {
    shared: Shared,
}

/// The end in the hands of the car's thread. The last recording is complete when it is dropped.
pub struct Recording {
    label: Label,
    outlet: Outlet,
    /// False without a folder.
    is_on: bool,
    /// The number of this drive, from 1 on.
    drive: u64,
    /// `None` before the start and once there is nothing more to record.
    recorder: Option<Recorder>,
}

/// The thread that writes. Dropping this waits for it too, so that a game that fails still has its recording. The
/// `Recording` has to be gone by then.
pub struct Writer {
    /// `None` once it was waited for.
    thread: Option<JoinHandle<Vec<String>>>,
    shared: Shared,
}

impl Writer {
    /// Waits until all is written, once the `Recording` is gone. Gives the files' paths, one for each drive that somebody
    /// drove and that didn't fail.
    pub fn finish(mut self) -> Vec<String> {
        self.wait()
    }

    fn wait(&mut self) -> Vec<String> {
        self.thread.take().and_then(|thread| thread.join().ok()).unwrap_or_default()
    }

    /// The number of the last drive whose file couldn't be written.
    pub fn failed(&self) -> Option<u64> {
        self.shared.0.lock().unwrap().failed
    }

    /// The file of the present drive, or of the last one that somebody drove. It lacks a second at most, and nothing while
    /// the car waits.
    pub fn path(&self) -> Option<String> {
        self.shared.0.lock().unwrap().path.clone()
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.wait();
    }
}

/// The same for one race.
pub struct RaceRecording {
    outlet: Outlet,
    /// `None` without a folder, and once there is nothing more to record.
    recorder: Option<tape::Recorder>,
}

/// `None` as the folder records nothing.
pub fn start(folder: &Option<String>, label: Label) -> (Recording, Option<Writer>) {
    let (outlet, writer) = open(folder, &label.track_name, DRIVES);
    (Recording { label, outlet, is_on: folder.is_some(), drive: 0, recorder: None }, writer)
}

/// For a race that begins as `header` says.
pub fn start_race(folder: &Option<String>, track: &str, header: &tape::Header) -> (RaceRecording, Option<Writer>) {
    let (outlet, writer) = open(folder, track, RACES);
    let recorder = if folder.is_some() { Some(tape::Recorder::new(header)) } else { None };
    (RaceRecording { outlet, recorder }, writer)
}

fn open(folder: &Option<String>, track: &str, ending: &'static str) -> (Outlet, Option<Writer>) {
    let exchange = Exchange { full: Vec::new(), empty: Vec::new(), is_finished: false, failed: None, path: None };
    let shared: Shared = Arc::new((Mutex::new(exchange), Condvar::new()));
    let writer = folder.clone().map(|folder| {
        let (theirs, track) = (shared.clone(), String::from(track));
        Writer { thread: Some(thread::spawn(move || write(&folder, &track, ending, &theirs))), shared: shared.clone() }
    });
    (Outlet { shared }, writer)
}

impl Outlet {
    /// Gives a used block for the next one, if there is one. False if this drive's file can't be written, so that no more
    /// blocks are wanted.
    fn send(&self, drive: u64, block: Vec<u8>) -> (bool, Option<Vec<u8>>) {
        let (exchange, bell) = &*self.shared;
        let mut held = exchange.lock().unwrap();
        if held.failed == Some(drive) {
            return (false, None);
        }
        held.full.push((drive, block));
        let empty = held.empty.pop();
        drop(held);
        bell.notify_one();
        (true, empty)
    }
}

impl Drop for Outlet {
    fn drop(&mut self) {
        let (exchange, bell) = &*self.shared;
        exchange.lock().unwrap().is_finished = true;
        bell.notify_one();
    }
}

impl Recording {
    /// A drive in which nobody drove leaves no file.
    fn end(&mut self) {
        if let Some(recorder) = self.recorder.take() {
            if recorder.ticks() > 0 {
                self.hand_over(Some(recorder.finish()));
            }
        }
    }

    fn hand_over(&mut self, block: Option<Vec<u8>>) {
        let Some(block) = block else { return };
        let (is_wanted, empty) = self.outlet.send(self.drive, block);
        if !is_wanted {
            self.recorder = None;
        }
        if let (Some(recorder), Some(empty)) = (&mut self.recorder, empty) {
            recorder.reuse(empty);
        }
    }
}

impl Tape for Recording {
    fn jump(&mut self, why: Jump, file: &Option<CarFile>, state: &State) {
        if why == Jump::Start {
            self.end();
            self.drive += 1;
        }
        let Some(file) = file else {
            // What was driven so far stays.
            self.end();
            return;
        };
        let why = match why {
            Jump::Start => {
                if self.is_on {
                    let Label { track, weather, program, .. } = &self.label;
                    let header = Header { car: file.clone(), track: track.clone(), weather: *weather, program: program.clone() };
                    self.recorder = Some(Recorder::new(&header, state));
                }
                return;
            }
            Jump::Reset | Jump::Attempt | Jump::Spoilt => replay::Jump::Reset,
            Jump::Fault | Jump::Recovery => replay::Jump::Recovery,
            Jump::Reload => replay::Jump::Reload(file.clone()),
        };
        let block = match &mut self.recorder {
            Some(recorder) => recorder.jump(why, state),
            None => None,
        };
        self.hand_over(block);
    }

    fn tick(&mut self, control: &ControlInput, after: &State) {
        let block = match &mut self.recorder {
            Some(recorder) => recorder.tick(control, after),
            None => None,
        };
        self.hand_over(block);
    }

    fn rest(&mut self) {
        // Of a drive in which nobody has driven yet, there is to be no file.
        let block = match &mut self.recorder {
            Some(recorder) if recorder.ticks() > 0 => Some(recorder.flush()),
            _ => None,
        };
        self.hand_over(block.filter(|block| !block.is_empty()));
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.end();
    }
}

impl RaceTape for RaceRecording {
    fn tick(&mut self, people: &[Order], contest: &Contest) {
        let Some(recorder) = &mut self.recorder else { return };
        let Some(block) = recorder.tick(people, contest) else { return };
        match self.outlet.send(1, block) {
            (true, Some(empty)) => recorder.reuse(empty),
            (true, None) => {}
            (false, _) => self.recorder = None,
        }
    }

    /// A race that nobody has begun leaves no file.
    fn finish(&mut self, contest: &Contest) {
        if let Some(recorder) = self.recorder.take() {
            if recorder.ticks() > 0 {
                self.outlet.send(1, recorder.finish(contest));
            }
        }
    }
}

/// The file of one drive.
struct Open {
    drive: u64,
    file: File,
    path: String,
}

/// The thread's whole life. A file begins with a drive's first block. Gives the paths of all files.
fn write(folder: &str, track: &str, ending: &str, shared: &Shared) -> Vec<String> {
    let (exchange, bell) = &**shared;
    let mut paths = Vec::new();
    let mut open: Option<Open> = None;
    let mut failed = None;
    let mut blocks: Vec<(u64, Vec<u8>)> = Vec::new();
    loop {
        let mut held = exchange.lock().unwrap();
        while let Some((_, block)) = blocks.pop() {
            held.empty.push(block);
        }
        while held.full.is_empty() && !held.is_finished {
            held = bell.wait(held).unwrap();
        }
        std::mem::swap(&mut held.full, &mut blocks);
        let is_finished = held.is_finished;
        drop(held);
        for (drive, block) in &blocks {
            // The rest of a drive without its middle would be worth nothing.
            if failed == Some(*drive) {
                continue;
            }
            let count = paths.len();
            let result = append(folder, track, ending, &mut open, &mut paths, *drive, block);
            if paths.len() > count {
                exchange.lock().unwrap().path = paths.last().cloned();
            }
            if let Err(message) = result {
                complain(&format!("this {} isn't recorded: {message}", if ending == RACES { "race" } else { "drive" }));
                if open.take().is_some_and(|open| open.drive == *drive) {
                    paths.pop();
                }
                failed = Some(*drive);
                exchange.lock().unwrap().failed = failed;
            }
        }
        if is_finished {
            return paths;
        }
    }
}

/// Another drive begins another file, whose path goes to the end of `paths`.
fn append(
    folder: &str,
    track: &str,
    ending: &str,
    open: &mut Option<Open>,
    paths: &mut Vec<String>,
    drive: u64,
    block: &[u8],
) -> Result<(), String> {
    if open.as_ref().is_none_or(|open| open.drive != drive) {
        // The one before is complete, also if this one can't be made.
        *open = None;
        let (file, path) = create(folder, track, ending)?;
        paths.push(path.clone());
        *open = Some(Open { drive, file, path });
    }
    match open {
        Some(Open { file, path, .. }) => {
            file.write_all(block).map_err(|error| format!("can't write {path}: {error}"))
        }
        None => Ok(()),
    }
}

/// A new file with a name of its own. Two drives, or two games, may begin in the same second.
fn create(folder: &str, track: &str, ending: &str) -> Result<(File, String), String> {
    fs::create_dir_all(folder).map_err(|error| format!("can't make the folder {folder}: {error}"))?;
    let now = seconds_since_1970();
    let mut message = String::new();
    for later in 0..=LATER {
        let name = name(now + later, track, ending);
        let path = format!("{folder}/{name}");
        match File::create_new(&path) {
            Ok(file) => {
                make_room(folder, &name, ending);
                return Ok((file, path));
            }
            Err(error) => {
                message = format!("can't write {path}: {error}");
                if error.kind() != ErrorKind::AlreadyExists {
                    break;
                }
            }
        }
    }
    Err(message)
}

/// Takes the oldest recordings of this kind away, so that `KEPT` stay, and `new` among them whatever its name. A file that somebody
/// renamed isn't one of them. It doesn't matter if that fails.
fn make_room(folder: &str, new: &str, ending: &str) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    let mut names = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else { continue };
        let Ok(name) = entry.file_name().into_string() else { continue };
        if is_our_name(&name, ending) && name != new {
            names.push(name);
        }
    }
    // By their names, which begin with the time.
    names.sort_unstable();
    let excess = (names.len() + 1).saturating_sub(KEPT);
    for name in &names[..excess.min(names.len())] {
        let _ = fs::remove_file(&format!("{folder}/{name}"));
    }
}

/// The recording of the drive on this track in which a lap ended then, in seconds since 1970: the last one that had begun.
pub fn drive_at(folder: &str, track: &str, time: u64) -> Option<String> {
    let last = name(time, track, DRIVES);
    let ending = &last[stamp(time).len()..];
    let mut found = String::new();
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let Ok(name) = entry.file_name().into_string() else { continue };
        // By their names, which begin with the time.
        if is_our_name(&name, ending) && name.len() == last.len() && name <= last && name > found {
            found = name;
        }
    }
    if found.is_empty() { None } else { Some(format!("{folder}/{found}")) }
}

pub fn seconds_since_1970() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |passed| passed.as_secs())
}

/// Such as `2026-12-23-141530Z-falkenbruch.replay`.
fn name(seconds: u64, track: &str, ending: &str) -> String {
    format!("{}-{track}{ending}", stamp(seconds))
}

/// The time of now for the name of a file.
pub fn stamp_of_now() -> String {
    stamp(seconds_since_1970())
}

/// For a lap that ends now.
pub fn now() -> laps::Now {
    let seconds = seconds_since_1970();
    laps::Now { seconds, stamp: stamp(seconds) }
}

/// Such as `2026-12-23-141530Z`. The time is UTC, so it goes on evenly when clocks change.
fn stamp(seconds: u64) -> String {
    let (year, month, day) = date(seconds / 86_400);
    let of_day = seconds % 86_400;
    let (hour, minute, second) = (of_day / 3600, of_day / 60 % 60, of_day % 60);
    format!("{year:04}-{month:02}-{day:02}-{hour:02}{minute:02}{second:02}Z")
}

/// How long ago that was, for people. After a month it is the day.
pub fn ago(seconds: u64) -> String {
    let passed = seconds_since_1970().saturating_sub(seconds);
    match passed {
        0..60 => String::from("just now"),
        60..3600 => format!("{} min ago", passed / 60),
        3600..86_400 => format!("{} h ago", passed / 3600),
        86_400..172_800 => String::from("1 day ago"),
        172_800..2_592_000 => format!("{} days ago", passed / 86_400),
        _ => {
            let (year, month, day) = date(seconds / 86_400);
            format!("{year:04}-{month:02}-{day:02}")
        }
    }
}

fn is_our_name(name: &str, ending: &str) -> bool {
    const PATTERN: &[u8] = b"0000-00-00-000000Z-";
    let bytes = name.as_bytes();
    if bytes.len() < PATTERN.len() || !name.ends_with(ending) {
        return false;
    }
    for i in 0..PATTERN.len() {
        let fits = if PATTERN[i] == b'0' { bytes[i].is_ascii_digit() } else { bytes[i] == PATTERN[i] };
        if !fits {
            return false;
        }
    }
    true
}

/// The year, month and day that begins so many days after 1 January 1970.
fn date(days: u64) -> (u64, u64, u64) {
    // From 1 March of the year 0, so that a leap day is the last of its year. 400 years have 146,097 days.
    let days = days + 719_468;
    let (era, of_era) = (days / 146_097, days % 146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    // From March on, five months have 153 days.
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let (month, is_next_year) = if month < 10 { (month + 3, 0) } else { (month - 9, 1) };
    (era * 400 + year + is_next_year, month, day)
}
