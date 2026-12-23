//! Records each drive into a file, for `sim/replay` to play back.
//!
//! The car's thread hands over a block once a second and never waits for the disk: a thread of its own writes. If that
//! fails, the game says so once and goes on without a recording. A game that ends early leaves a good recording that
//! lacks a second at most.

use crate::complain;
use replay::{CarFile, Header, Recorder, TrackFile};
use session::{Jump, Tape};
use sim::State;
use std::fs::{self, File};
use std::io::Write;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};
use tb_types::ControlInput;

/// The folder keeps so many recordings, and the oldest ones go.
const KEPT: usize = 100;
const ENDING: &str = ".replay";

/// What a recording begins with, apart from the car.
pub struct Label {
    pub track: TrackFile,
    /// For the recording's own name.
    pub track_name: String,
    pub program: String,
}

/// Between the car's thread and the one that writes. Both hold the lock only to move a block.
struct Exchange {
    full: Vec<Vec<u8>>,
    /// Written, and ready to be filled again.
    empty: Vec<Vec<u8>>,
    is_finished: bool,
    has_failed: bool,
}

type Shared = Arc<(Mutex<Exchange>, Condvar)>;

/// The end in the hands of the car's thread. The recording is complete when it is dropped.
pub struct Recording {
    label: Label,
    shared: Shared,
    /// `None` before the start and once there is nothing more to record.
    recorder: Option<Recorder>,
}

/// The thread that writes. Dropping this waits for it too, so that a game that fails still has its recording. The
/// `Recording` has to be gone by then.
pub struct Writer {
    /// `None` once it was waited for.
    thread: Option<JoinHandle<Option<String>>>,
    shared: Shared,
}

impl Writer {
    /// Waits until all is written, once the `Recording` is gone. Gives the file's path, or `None` if nobody drove or it
    /// failed.
    pub fn finish(mut self) -> Option<String> {
        self.wait()
    }

    fn wait(&mut self) -> Option<String> {
        self.thread.take().and_then(|thread| thread.join().ok().flatten())
    }

    /// Nothing more is written then.
    pub fn has_failed(&self) -> bool {
        self.shared.0.lock().unwrap().has_failed
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.wait();
    }
}

/// `None` as the folder records nothing.
pub fn start(folder: &Option<String>, label: Label) -> (Recording, Option<Writer>) {
    let exchange = Exchange { full: Vec::new(), empty: Vec::new(), is_finished: false, has_failed: folder.is_none() };
    let shared: Shared = Arc::new((Mutex::new(exchange), Condvar::new()));
    let writer = folder.clone().map(|folder| {
        let (theirs, track) = (shared.clone(), label.track_name.clone());
        Writer { thread: Some(thread::spawn(move || write(&folder, &track, &theirs))), shared: shared.clone() }
    });
    (Recording { label, shared, recorder: None }, writer)
}

impl Recording {
    /// A game that was opened and closed again leaves no file.
    fn end(&mut self) {
        if let Some(recorder) = self.recorder.take() {
            if recorder.ticks() > 0 {
                self.hand_over(Some(recorder.finish()));
            }
        }
    }

    fn hand_over(&mut self, block: Option<Vec<u8>>) {
        let Some(block) = block else { return };
        let (exchange, bell) = &*self.shared;
        let mut held = exchange.lock().unwrap();
        if held.has_failed {
            drop(held);
            self.recorder = None;
            return;
        }
        held.full.push(block);
        let empty = held.empty.pop();
        drop(held);
        bell.notify_one();
        if let (Some(recorder), Some(empty)) = (&mut self.recorder, empty) {
            recorder.reuse(empty);
        }
    }
}

impl Tape for Recording {
    fn jump(&mut self, why: Jump, file: &Option<CarFile>, state: &State) {
        let Some(file) = file else {
            // What was driven so far stays.
            self.end();
            return;
        };
        let why = match why {
            Jump::Start => {
                if !self.shared.0.lock().unwrap().has_failed {
                    let Label { track, program, .. } = &self.label;
                    let header = Header { car: file.clone(), track: track.clone(), program: program.clone() };
                    self.recorder = Some(Recorder::new(&header, state));
                }
                return;
            }
            Jump::Reset | Jump::Spoilt => replay::Jump::Reset,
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
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.end();
        let (exchange, bell) = &*self.shared;
        exchange.lock().unwrap().is_finished = true;
        bell.notify_one();
    }
}

/// The thread's whole life. The file begins with the first block.
fn write(folder: &str, track: &str, shared: &Shared) -> Option<String> {
    let (exchange, bell) = &**shared;
    let mut open: Option<(File, String)> = None;
    let mut blocks = Vec::new();
    loop {
        let mut held = exchange.lock().unwrap();
        held.empty.append(&mut blocks);
        while held.full.is_empty() && !held.is_finished {
            held = bell.wait(held).unwrap();
        }
        std::mem::swap(&mut held.full, &mut blocks);
        let is_finished = held.is_finished;
        drop(held);
        if let Err(message) = append(folder, track, &mut open, &blocks) {
            complain(&format!("this drive isn't recorded: {message}"));
            exchange.lock().unwrap().has_failed = true;
            return None;
        }
        if is_finished {
            return open.map(|(_, path)| path);
        }
    }
}

fn append(
    folder: &str,
    track: &str,
    open: &mut Option<(File, String)>,
    blocks: &[Vec<u8>],
) -> Result<(), String> {
    if blocks.is_empty() {
        return Ok(());
    }
    if open.is_none() {
        fs::create_dir_all(folder).map_err(|error| format!("can't make the folder {folder}: {error}"))?;
        make_room(folder);
        let path = format!("{folder}/{}", name(seconds_since_1970(), track));
        let file = File::create_new(&path).map_err(|error| format!("can't write {path}: {error}"))?;
        *open = Some((file, path));
    }
    if let Some((file, path)) = open {
        for block in blocks {
            file.write_all(block).map_err(|error| format!("can't write {path}: {error}"))?;
        }
    }
    Ok(())
}

/// Takes the oldest recordings away, so that one more makes `KEPT`. A file that somebody renamed isn't one of them. It
/// doesn't matter if that fails.
fn make_room(folder: &str) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    let mut names = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else { continue };
        let Ok(name) = entry.file_name().into_string() else { continue };
        if is_our_name(&name) {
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

fn seconds_since_1970() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |passed| passed.as_secs())
}

/// Such as `2026-12-23-141530Z-falkenbruch.replay`. The time is UTC, so it goes on evenly when clocks change.
fn name(seconds: u64, track: &str) -> String {
    let (year, month, day) = date(seconds / 86_400);
    let of_day = seconds % 86_400;
    let (hour, minute, second) = (of_day / 3600, of_day / 60 % 60, of_day % 60);
    format!("{year:04}-{month:02}-{day:02}-{hour:02}{minute:02}{second:02}Z-{track}{ENDING}")
}

fn is_our_name(name: &str) -> bool {
    const PATTERN: &[u8] = b"0000-00-00-000000Z-";
    let bytes = name.as_bytes();
    if bytes.len() < PATTERN.len() || !name.ends_with(ENDING) {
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
