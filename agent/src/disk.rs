//! The player's folder. Whoever asks waits for the answer, since the agent does too.

use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use store::{Answer, Entry, Kind, Outcome, Problem, Store, Ticket};

/// A disk that needs longer than this is broken or asleep.
const PATIENCE: Duration = Duration::from_secs(20);

pub struct Disk {
    store: Store,
}

impl Disk {
    pub fn new(folder: Option<String>) -> Disk {
        Disk { store: Store::new(folder) }
    }

    /// Without the file it is `None`.
    pub fn read(&self, kind: &Kind, name: &str) -> Result<Option<Vec<u8>>, String> {
        found(waited(self.store.read(kind, name)), name)
    }

    pub fn read_start(&self, kind: &Kind, name: &str, bytes: usize) -> Result<Option<Vec<u8>>, String> {
        found(waited(self.store.read_start(kind, name, bytes)), name)
    }

    /// A text that isn't there or can't be read is empty.
    pub fn text(&self, kind: &Kind, name: &str) -> String {
        self.read(kind, name).ok().flatten().and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or_default()
    }

    /// Sorted by name.
    pub fn list(&self, kind: &Kind, folder: &str) -> Vec<Entry> {
        match waited(self.store.list(kind, folder)) {
            Ok(Answer::Files(files)) => files,
            _ => Vec::new(),
        }
    }

    pub fn write(&self, kind: &Kind, name: &str, text: String) -> Result<(), String> {
        waited(self.store.write(kind, name, text.into_bytes())).map(|_| ()).map_err(|problem| format!("The file can't be written: {problem:?}"))
    }
}

fn found(outcome: Outcome, name: &str) -> Result<Option<Vec<u8>>, String> {
    match outcome {
        Ok(Answer::Bytes(bytes)) => Ok(Some(bytes)),
        Ok(_) | Err(Problem::Missing) => Ok(None),
        Err(problem) => Err(format!("The file {name} can't be read: {problem:?}")),
    }
}

fn waited(ticket: Ticket) -> Outcome {
    let began = Instant::now();
    loop {
        if let Some(outcome) = ticket.take() {
            return outcome;
        }
        if began.elapsed() > PATIENCE {
            return Err(Problem::Busy);
        }
        thread::sleep(Duration::from_millis(1));
    }
}

/// Where the program is. If the system doesn't say, it is by the word that started it.
pub fn folder_of(program: &str) -> String {
    let own = std::env::current_exe().unwrap_or(PathBuf::from(program));
    match own.parent().and_then(|folder| folder.to_str()) {
        Some(folder) if !folder.is_empty() => String::from(folder),
        _ => String::from("."),
    }
}

/// Where the released game keeps the player's files: its starters for Windows and Linux say the same.
pub fn players_folder() -> Option<String> {
    let of = |name: &str| std::env::var(name).ok().filter(|folder| !folder.is_empty());
    if let Some(local) = of("LOCALAPPDATA") {
        return Some(format!("{local}\\Trailbrake"));
    }
    let data = of("XDG_DATA_HOME").filter(|folder| folder.starts_with('/')).or_else(|| of("HOME").map(|home| format!("{home}/.local/share")))?;
    Some(format!("{data}/trailbrake"))
}
