//! The setups of a car: those that come with it and the player's own, which one the car has, and the page for them.
//!
//! The player chooses and changes on the page, and the car gets the result once the page closes. An own setup is a file
//! that saves itself when the player leaves it. docs/M2-SETUP.md has the design.

mod files;
mod page;
#[cfg(test)]
mod tests;
mod words;

use car_file::{parse_garage, with_setup, write_setup, Garage, Setup, Stop, Value};
use files::Own;
use page::Sheet;
use store::Store;

/// More own ones than this are neither made nor read.
pub const MOST_OWN: usize = 50;

/// Which setup it is. An own one goes by its file, since two may have the same name.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Choice {
    /// One that comes with the car, by its name. Another car may not have it, and is Standard then.
    Preset(String),
    Own(String),
}

impl Choice {
    /// Every car has it.
    fn standard() -> Choice {
        Choice::Preset(String::from("Standard"))
    }
}

/// What a page's answer leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    /// To the page before.
    Back,
    /// On with the drive.
    Drive,
}

pub struct Setups {
    /// Of the car's files, such as `setups/roadster`.
    folder: String,
    /// The text of the car's file, without a setup, and what it allows.
    text: String,
    garage: Garage,
    presets: Vec<Setup>,
    own: Vec<Own>,
    /// On the page.
    chosen: Choice,
    /// What the car has, as `fit` made it, and as it was saved. What the player changes on the page is in neither.
    on: Setup,
    on_saved: Setup,
    on_choice: Choice,
    files: files::Files,
    is_open: bool,
    sheet: Sheet,
    /// Why the last step of this value went no further.
    stop: Option<(Value, Stop)>,
    /// For the page, until the next change there.
    message: String,
    /// The same for `take_notice`.
    notice: String,
}

/// The car as its file with a setup has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Dressed {
    /// For the recording, and for `parse_car`. It is `with_setup(&own, &parse_setup(&setup).setup)`, to the last byte.
    pub text: String,
    /// The car's file before the setup. What tells two cars apart goes by this.
    pub own: String,
    /// The setup's name and the values that the car has other than its own, as in a player's file and at most 4 KiB.
    /// Standard has only its name.
    pub setup: String,
}

impl Setups {
    /// `car` is the name of the car's file, and `text` what is in it. The car is Standard until `pass` brings the setup of
    /// the last game.
    pub fn new(car: &str, text: &str, store: &Store) -> Result<Setups, String> {
        let garage = parse_garage(text).map_err(|error| format!("{error}"))?;
        let mut setups = Setups {
            folder: folder_of(car),
            text: String::from(text),
            presets: garage.presets(),
            garage,
            own: Vec::new(),
            chosen: Choice::standard(),
            on: Setup::new("Standard"),
            on_saved: Setup::new("Standard"),
            on_choice: Choice::standard(),
            files: files::Files::new(),
            is_open: false,
            sheet: Sheet::Values,
            stop: None,
            message: String::new(),
            notice: String::new(),
        };
        setups.recall(store);
        Ok(setups)
    }

    /// The name of the setup that the car has.
    pub fn name(&self) -> &str {
        &self.on.name
    }

    /// What the player has to hear also without the page, such as why the car hasn't the setup of the last game. Only once.
    pub fn take_notice(&mut self) -> Option<String> {
        if self.notice.is_empty() { None } else { Some(std::mem::take(&mut self.notice)) }
    }

    /// Whether the setup of the last game may still come.
    pub fn is_recalling(&self) -> bool {
        self.files.is_recalling()
    }

    /// Whether the car differs from the one in its file.
    pub fn has_changes(&self) -> bool {
        self.on.values.iter().any(|value| value.is_some())
    }

    /// Whether the player may change anything of this car.
    pub fn has_values(&self) -> bool {
        Value::ALL.iter().any(|value| self.garage.range(*value).is_some())
    }

    /// What the car has, as it drives with it.
    pub fn on(&self) -> &Setup {
        &self.on
    }

    /// Those of the car's file, and the player's own as far as their files were read already.
    pub fn all(&self) -> Vec<Setup> {
        self.presets.iter().chain(self.own.iter().map(|own| &own.setup)).cloned().collect()
    }

    /// The text of the car's file with the setup that the car has.
    pub fn dressed(&self) -> Dressed {
        let text = with_setup(&self.text, &self.on);
        Dressed { text, own: self.text.clone(), setup: write_setup(&self.on, &[]) }
    }

    /// The car's file was read anew, and has another car now. The setup that is on goes over to it as far as it allows.
    /// The rest is as before if the text is no car.
    pub fn change_car(&mut self, text: &str) -> Result<Dressed, String> {
        let garage = parse_garage(text).map_err(|error| format!("{error}"))?;
        self.text = String::from(text);
        self.presets = garage.presets();
        self.garage = garage;
        // A preset is the new car's own, if that has it.
        if let Choice::Preset(_) = self.on_choice {
            self.on_saved = self.saved(&self.on_choice).cloned().unwrap_or(Setup::new("Standard"));
        }
        self.on = self.garage.fit(&self.on_saved);
        self.stop = None;
        Ok(self.dressed())
    }

    /// The player has chosen another car, whose name and text these are, and which has its own setups. It is Standard until
    /// `pass` brings the one that it had last. The rest is as before if the text is no car.
    pub fn choose_car(&mut self, car: &str, text: &str, store: &Store) -> Result<Dressed, String> {
        if self.folder == folder_of(car) {
            return self.change_car(text);
        }
        let next = Setups::new(car, text, store)?;
        // What couldn't be saved before gets a last chance.
        self.save(store);
        let notice = std::mem::take(&mut self.notice);
        *self = Setups { notice, ..next };
        Ok(self.dressed())
    }

    /// The page opens. The files are read anew, since others may write there too.
    pub fn open(&mut self, store: &Store) {
        self.sheet = Sheet::Values;
        self.chosen = self.on_choice.clone();
        self.stop = None;
        self.message = String::new();
        self.notice = String::new();
        self.is_open = true;
        self.list(store);
    }

    /// The page closes, or the game ends. What the player has changed is saved. Gives the car if it is another one now.
    pub fn close(&mut self, store: &Store) -> Option<Dressed> {
        self.save(store);
        if !self.is_open {
            return None;
        }
        self.is_open = false;
        let next = self.now();
        let has_changed = next.values != self.on.values;
        self.on = next;
        self.on_saved = self.saved(&self.chosen).cloned().unwrap_or(Setup::new("Standard"));
        self.on_choice = self.chosen.clone();
        self.remember(store);
        if has_changed { Some(self.dressed()) } else { None }
    }

    /// Whether closing the page would change the car.
    fn is_pending(&self) -> bool {
        self.now().values != self.on.values
    }

    fn own_at(&self, file: &str) -> Option<usize> {
        self.own.iter().position(|own| own.file == file)
    }

    /// As it was saved, whether this car takes it or not.
    fn saved(&self, choice: &Choice) -> Option<&Setup> {
        match choice {
            Choice::Preset(name) => self.presets.iter().find(|preset| preset.name == *name),
            Choice::Own(file) => self.own_at(file).map(|at| &self.own[at].setup),
        }
    }

    /// As the car can drive with it.
    fn fitted(&self, choice: &Choice) -> Option<Setup> {
        self.saved(choice).map(|setup| self.garage.fit(setup))
    }

    /// The chosen one, or Standard if this car or the folder hasn't got it any more.
    fn now(&self) -> Setup {
        self.fitted(&self.chosen).unwrap_or(Setup::new("Standard"))
    }

    fn choose(&mut self, choice: Choice, store: &Store) {
        self.save(store);
        self.stop = None;
        self.message = String::new();
        self.chosen = choice;
    }

    /// Makes `next` what the player has chosen: in its file if it is an own one, and else in a new one. `file` is the
    /// time of now, for that one's name.
    fn change(&mut self, next: &Setup, file: &str) {
        if next.values == self.now().values {
            return;
        }
        let at = if let Choice::Own(old) = &self.chosen { self.own_at(old) } else { None };
        match at {
            // A file that somebody has written badly stays as it is.
            Some(at) if self.own[at].complaint.is_none() => {
                let now = self.now();
                let mut kept = self.own[at].setup.clone();
                for value in Value::ALL {
                    let place = value as usize;
                    if now.values[place] != next.values[place] {
                        kept.values[place] = next.values[place];
                    }
                }
                // The values that this car doesn't take stay in the file, unless they would bend the others.
                if self.garage.fit(&kept).values != next.values {
                    kept.values = next.values;
                }
                self.own[at].setup = kept;
                self.own[at].is_changed = true;
            }
            _ => {
                self.copy(next, file);
            }
        }
    }

    /// A new own setup with these values, which is chosen then. False if there are too many.
    fn copy(&mut self, setup: &Setup, file: &str) -> bool {
        if self.own.len() >= MOST_OWN {
            self.message = format!("There are {MOST_OWN} setups of your own already. Delete one first.");
            return false;
        }
        let name = files::free_name(file, &self.own);
        let setup = Setup { name: files::next_title(&self.own), values: setup.values };
        // Until the others have been read, one of them may have the same name.
        let is_unsure = self.is_reading();
        self.own.push(Own { file: name.clone(), setup, complaint: None, unknown: Vec::new(), is_changed: true, is_unsure });
        self.chosen = Choice::Own(name);
        true
    }

    /// The setups can't be used while this is there.
    fn is_reading(&self) -> bool {
        self.files.is_reading()
    }
}

/// Of a car's file by its name, for its setups.
fn folder_of(car: &str) -> String {
    format!("setups/{}", files::plain(car))
}
