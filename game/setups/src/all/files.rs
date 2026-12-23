//! The player's own setups in their files.

use super::{Choice, Dressed, Setups, MOST_OWN};
use car_file::{parse_setup, write_setup, Setup};
use tb_text::Unknown;
use store::{Answer, Kind, Problem, Store, Ticket};

pub(super) const SETUP: Kind = Kind { ending: ".txt", most_bytes: 4096 };
const TITLE: &str = "Setup ";

/// One of the player's own.
pub(super) struct Own {
    /// The file's name in the folder, without its ending: when it was made.
    pub file: String,
    /// As it was saved, whether the car takes it or not.
    pub setup: Setup,
    /// What is wrong with the file. It then stays as it is.
    pub complaint: Option<String>,
    /// What a newer version has written into it.
    pub unknown: Vec<Unknown>,
    /// The file has something else.
    pub is_changed: bool,
}

/// What the store is still to answer.
pub(super) struct Files {
    /// The note with the name of the setup that the car had in the last game, and then its file.
    note: Option<Ticket>,
    recalled: Option<(String, Ticket)>,
    list: Option<Ticket>,
    /// Those of the list that are being read, and those that have come.
    waiting: Vec<(String, Ticket)>,
    read: Vec<Own>,
    /// Those that can't be used, for the page.
    pub refused: Vec<String>,
    /// More were there than the page takes.
    pub are_too_many: bool,
    saving: Vec<(String, Ticket)>,
    deleting: Vec<Ticket>,
    has_failed: bool,
}

impl Files {
    pub fn new() -> Files {
        Files {
            note: None,
            recalled: None,
            list: None,
            waiting: Vec::new(),
            read: Vec::new(),
            refused: Vec::new(),
            are_too_many: false,
            saving: Vec::new(),
            deleting: Vec::new(),
            has_failed: false,
        }
    }

    pub fn is_recalling(&self) -> bool {
        self.note.is_some() || self.recalled.is_some()
    }

    pub fn is_reading(&self) -> bool {
        self.list.is_some() || !self.waiting.is_empty()
    }
}

impl Setups {
    /// Asks which setup the car had in the last game.
    pub(super) fn recall(&mut self, store: &Store) {
        self.files.note = Some(store.read(&SETUP, &self.folder));
    }

    /// The next game begins with the setup that the car has now.
    pub(super) fn remember(&self, store: &Store) {
        let name = match &self.on_choice {
            Choice::Preset(at) => self.presets.get(*at).map_or(String::new(), |preset| preset.name.to_lowercase()),
            Choice::Own(file) => file.clone(),
        };
        // If that fails, a message about the setup itself comes too.
        drop(store.write(&SETUP, &self.folder, format!("# The setup that the car had last.\n{name}\n").into_bytes()));
    }

    pub(super) fn list(&mut self, store: &Store) {
        self.files.list = Some(store.list(&SETUP, &self.folder));
        self.files.waiting = Vec::new();
        self.files.read = Vec::new();
    }

    /// Once per frame, for what the files say. Gives the car if the setup of the last game has come now.
    pub fn pass(&mut self, store: &Store) -> Option<Dressed> {
        self.take_list(store);
        self.take_files();
        self.take_saved();
        let is_new = self.take_note(store);
        self.take_recalled().or(is_new)
    }

    /// Whether the player has chosen something before the files came.
    fn has_chosen(&self) -> bool {
        self.on_choice != Choice::Preset(0) || self.chosen != Choice::Preset(0)
    }

    fn take_note(&mut self, store: &Store) -> Option<Dressed> {
        let answer = self.files.note.as_ref()?.take()?;
        self.files.note = None;
        let Ok(Answer::Bytes(bytes)) = answer else { return None };
        let text = std::str::from_utf8(&bytes).ok()?;
        let name = text.lines().map(|line| line.trim()).find(|line| !line.is_empty() && !line.starts_with('#'))?;
        if self.has_chosen() {
            return None;
        }
        if let Some(at) = self.presets.iter().position(|preset| preset.name.eq_ignore_ascii_case(name)) {
            self.on_choice = Choice::Preset(at);
            self.chosen = Choice::Preset(at);
            return self.recalled();
        }
        let ticket = store.read(&SETUP, &format!("{}/{name}", self.folder));
        self.files.recalled = Some((String::from(name), ticket));
        None
    }

    /// The car gets what is chosen, if that is anything else than its own values.
    fn recalled(&mut self) -> Option<Dressed> {
        self.on = self.now();
        if self.on.values.iter().any(|value| value.is_some()) { Some(self.dressed()) } else { None }
    }

    fn take_recalled(&mut self) -> Option<Dressed> {
        let (file, answer) = match &self.files.recalled {
            Some((file, ticket)) => (file.clone(), ticket.take()?),
            None => return None,
        };
        self.files.recalled = None;
        let own = match read(&file, answer) {
            Ok(own) => own,
            Err(reason) => {
                self.notice = format!("The setup of the last game {reason}. The car is Standard.");
                return None;
            }
        };
        if self.has_chosen() {
            return None;
        }
        if self.own_at(&file).is_none() {
            self.own.push(own);
        }
        self.chosen = Choice::Own(file.clone());
        self.on_choice = Choice::Own(file);
        self.recalled()
    }

    fn take_list(&mut self, store: &Store) {
        let Some(answer) = self.files.list.as_ref().and_then(|ticket| ticket.take()) else { return };
        self.files.list = None;
        self.files.refused = Vec::new();
        self.files.are_too_many = false;
        match answer {
            Ok(Answer::Files(mut entries)) => {
                self.files.are_too_many = entries.len() > MOST_OWN;
                // The latest ones.
                let first = entries.len().saturating_sub(MOST_OWN);
                for entry in entries.split_off(first) {
                    let ticket = store.read(&SETUP, &format!("{}/{}", self.folder, entry.name));
                    self.files.waiting.push((entry.name, ticket));
                }
                if self.files.waiting.is_empty() {
                    self.take_over();
                }
            }
            Ok(_) => {}
            Err(problem) => self.message = format!("Your own setups can't be read: {}", told(&problem)),
        }
    }

    fn take_files(&mut self) {
        if self.files.waiting.is_empty() {
            return;
        }
        let mut waiting = Vec::new();
        for (file, ticket) in std::mem::take(&mut self.files.waiting) {
            match ticket.take() {
                None => waiting.push((file, ticket)),
                // Deleted since the list was made.
                Some(Err(Problem::Missing)) => {}
                Some(answer) => match read(&file, answer) {
                    Ok(own) => self.files.read.push(own),
                    Err(reason) => self.files.refused.push(format!("{file}{} {reason}", SETUP.ending)),
                },
            }
        }
        self.files.waiting = waiting;
        if self.files.waiting.is_empty() {
            self.take_over();
        }
    }

    /// All files have come. What the player has changed since then, or what couldn't be saved, stays.
    fn take_over(&mut self) {
        let mut own = std::mem::take(&mut self.files.read);
        for old in std::mem::take(&mut self.own) {
            let is_on = self.on_choice == Choice::Own(old.file.clone());
            let is_chosen = self.chosen == Choice::Own(old.file.clone());
            let is_saving = self.files.saving.iter().any(|(file, _)| *file == old.file);
            match own.iter().position(|new| new.file == old.file) {
                Some(at) if old.is_changed || is_saving => own[at] = old,
                Some(_) => {}
                // Its file has gone, and the car still has it. It stays for this game, and the next change saves it.
                None if old.is_changed || is_saving || is_on || is_chosen => own.push(old),
                None => {}
            }
        }
        own.sort_by(|a, b| a.file.cmp(&b.file));
        self.own = own;
    }

    /// Writes what has changed.
    pub fn save(&mut self, store: &Store) {
        for own in &mut self.own {
            if own.is_changed {
                own.is_changed = false;
                let ticket = store.write(&SETUP, &format!("{}/{}", self.folder, own.file), write_setup(&own.setup, &own.unknown).into_bytes());
                self.files.saving.push((own.file.clone(), ticket));
            }
        }
    }

    fn take_saved(&mut self) {
        let mut saving = Vec::new();
        for (file, ticket) in std::mem::take(&mut self.files.saving) {
            match ticket.take() {
                None => saving.push((file, ticket)),
                Some(Ok(_)) => self.files.has_failed = false,
                Some(Err(problem)) => {
                    // The next time that the player leaves a setup, it is tried again. It is told once.
                    if let Some(at) = self.own_at(&file) {
                        self.own[at].is_changed = true;
                    }
                    if !self.files.has_failed {
                        self.files.has_failed = true;
                        let text = format!("Your setups can't be saved, and last until the game ends: {}", told(&problem));
                        self.message = text.clone();
                        self.notice = text;
                    }
                }
            }
        }
        self.files.saving = saving;
        let mut deleting = Vec::new();
        for ticket in std::mem::take(&mut self.files.deleting) {
            match ticket.take() {
                None => deleting.push(ticket),
                Some(Ok(_) | Err(Problem::Missing)) => {}
                Some(Err(problem)) => self.message = format!("The setup can't be deleted: {}", told(&problem)),
            }
        }
        self.files.deleting = deleting;
    }

    /// Deletes the chosen one if it is an own one. Standard is chosen then.
    pub(super) fn delete(&mut self, store: &Store) {
        let Choice::Own(file) = self.chosen.clone() else { return };
        let Some(at) = self.own_at(&file) else { return };
        self.own.remove(at);
        self.files.deleting.push(store.delete(&SETUP, &format!("{}/{file}", self.folder)));
        self.chosen = Choice::Preset(0);
        // The car keeps its values until the page closes, but there is no name for them any more.
        if self.on_choice == Choice::Own(file) {
            self.on_choice = Choice::Preset(0);
        }
    }
}

fn read(file: &str, answer: Result<Answer, Problem>) -> Result<Own, &'static str> {
    match answer {
        Ok(Answer::Bytes(bytes)) => match std::str::from_utf8(&bytes) {
            Ok(text) => {
                let read = parse_setup(text);
                let complaint = read.errors.first().map(|error| format!("{file}{}, {error}", SETUP.ending));
                Ok(Own { file: String::from(file), setup: read.setup, complaint, unknown: read.unknown, is_changed: false })
            }
            Err(_) => Err("isn't text"),
        },
        Err(Problem::Missing) => Err("is no longer there"),
        Err(Problem::TooLarge) => Err("is too long for a setup"),
        Err(Problem::BadName) => Err("has a name that no setup has"),
        _ => Err("can't be read"),
    }
}

fn told(problem: &Problem) -> String {
    match problem {
        Problem::Missing => String::from("there is no such file"),
        Problem::TooLarge => String::from("the file is too large"),
        Problem::BadName => String::from("the file's name can't be used"),
        Problem::Busy => String::from("there is no folder for them"),
        Problem::Other(words) => words.clone(),
    }
}

/// A part of a file's name that `store` takes.
pub(super) fn plain(name: &str) -> String {
    let mut plain = String::new();
    for letter in name.chars() {
        if plain.len() < 40 {
            plain.push(if letter.is_ascii_alphanumeric() { letter.to_ascii_lowercase() } else { '-' });
        }
    }
    if plain.is_empty() { String::from("car") } else { plain }
}

/// `file`, or with a number behind it if there is one of this second already.
pub(super) fn free_name(file: &str, own: &[Own]) -> String {
    let base = plain(file);
    let mut name = base.clone();
    let mut number = 2;
    while own.iter().any(|other| other.file == name) {
        name = format!("{base}-{number}");
        number += 1;
    }
    name
}

/// "Setup" and a number above all others.
pub(super) fn next_title(own: &[Own]) -> String {
    let mut highest = 0_u32;
    for other in own {
        if let Some(Ok(number)) = other.setup.name.strip_prefix(TITLE).map(|rest| rest.parse::<u32>()) {
            highest = highest.max(number);
        }
    }
    format!("{TITLE}{}", highest.saturating_add(1))
}
