//! The page of the setups, and what the player's answers do there.

use super::words::{complaints, heading, help_for, look, stopped, ways_out, Remedy};
use super::{Choice, Outcome, Setups, MOST_OWN};
use car_file::{Setup, Stop, Value};
use menu::{Answer, Id, Item, Kind, Page, Place};
use store::Store;

const CHOICE: Id = 1;
const COMPLAINING: Id = 2;
const COPY: Id = 3;
const DELETE: Id = 4;
const KEEP: Id = 5;
const VALUE: Id = 10;
const COMPLAINT: Id = 30;

/// Which of the pages is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sheet {
    Values,
    /// "What is the car doing?"
    Complaints,
    /// Whether to delete the chosen one.
    Deleting,
}

/// For someone who knows Standard. The numbers are shares of the load that a bend moves.
const CALM: f64 = 0.01;
const VERY_CALM: f64 = 0.06;
const AT_THE_LIMIT: f64 = 0.004;

impl Setups {
    /// `player_folder` is where the files are, for people who want to share one. `is_driving` if there is a drive to go on
    /// with.
    pub fn page(&self, player_folder: &str, is_driving: bool) -> Page {
        match self.sheet {
            Sheet::Values => self.values_page(player_folder, is_driving),
            Sheet::Complaints => self.complaints_page(),
            Sheet::Deleting => self.deleting_page(),
        }
    }

    fn values_page(&self, player_folder: &str, is_driving: bool) -> Page {
        let now = self.now();
        let (options, at) = self.options();
        let mut choice = Item::new(CHOICE, "Setup", Kind::Choice { options, at });
        let own_file = if let Choice::Own(file) = &self.chosen { Some(file) } else { None };
        let is_own = own_file.is_some();
        choice.help = if self.is_reading() {
            String::from("Your own setups are being read.")
        } else if let Some(file) = own_file {
            format!("It saves itself, and you can share its file: {file}.txt in {player_folder}/{}", self.folder)
        } else {
            String::from("It came with the car. If you change something, you get a setup of your own.")
        };
        if is_own && !self.is_reading() {
            choice.second = Some(String::from("Delete"));
        }
        let mut items = vec![choice, Item::fact("The car now", self.in_a_word(&now))];
        if self.has_values() {
            let help = "Choose what bothers you, and the page changes the right value by one step.";
            items.push(Item::button(COMPLAINING, "What is the car doing?").with_help(help));
        }
        for value in Value::ALL {
            // The heading stands above the first value of its group that the car has.
            if let Some(slider) = self.slider(&now, value) {
                if !heading(value).is_empty() {
                    items.push(Item::heading(heading(value)));
                }
                items.push(slider);
            }
        }
        let mut copy = Item::button(COPY, "Copy").with_help("A new setup of your own with the same values.");
        if self.own.len() >= MOST_OWN {
            copy.why_not = Some(format!("There are {MOST_OWN} setups of your own already. Delete one first."));
        }
        items.push(copy);
        Page { text: self.text_of_page(is_driving), ..page("Car setup", items) }
    }

    /// The names, and the number of the chosen one.
    fn options(&self) -> (Vec<String>, usize) {
        let mut options = Vec::new();
        let mut at = 0;
        for preset in &self.presets {
            if self.chosen == Choice::Preset(preset.name.clone()) {
                at = options.len();
            }
            options.push(preset.name.clone());
        }
        for own in &self.own {
            if matches!(&self.chosen, Choice::Own(file) if *file == own.file) {
                at = options.len();
            }
            options.push(own.setup.name.clone());
        }
        (options, at)
    }

    fn is_front_driven(&self) -> bool {
        self.garage.car().powertrain.is_front_driven
    }

    fn slider(&self, now: &Setup, value: Value) -> Option<Item> {
        let range = self.garage.range(value)?;
        let look = look(value);
        let shown = |number: f64| (number * look.factor * 1e4).round() / 1e4;
        let number = self.garage.value(now, value);
        // The car's own value may lie outside.
        let (least, most) = (range.least.min(number), range.most.max(number));
        let kind = Kind::Slider {
            value: shown(number),
            least: shown(least),
            most: shown(most),
            step: shown(range.step),
            unit: String::from(if look.unit == "N/mm" { "" } else { look.unit }),
        };
        let mut item = Item::new(VALUE + value as Id, look.label, kind);
        item.help = match self.stop {
            Some((stopped_value, stop)) if stopped_value == value => {
                let mut help = String::from(stopped(stop, self.is_front_driven()));
                for (other, is_up, order) in ways_out(stop) {
                    if *other != value && self.garage.stepped(now, *other, *is_up).is_ok() {
                        help.push_str(&format!(" {order}"));
                        break;
                    }
                }
                help
            }
            _ => match self.saved(&self.chosen).and_then(|saved| saved.values[value as usize]) {
                Some(saved) if (saved - number).abs() > 0.01 * range.step => {
                    format!("Saved as {}, which this car doesn't take now. {}", written(value, saved), help_for(value, self.is_front_driven()))
                }
                _ => String::from(help_for(value, self.is_front_driven())),
            },
        };
        if now.values[value as usize].is_some() {
            item.second = Some(String::from("Car's own"));
        }
        Some(item)
    }

    /// How it feels against Standard.
    fn in_a_word(&self, now: &Setup) -> &'static str {
        if now.values.iter().all(|value| value.is_none()) {
            return "Standard";
        }
        if self.garage.margin(now) < AT_THE_LIMIT {
            return "Lively, and any looser it would spin";
        }
        let (standard, now) = (self.garage.balance(&Setup::new("Standard")), self.garage.balance(now));
        let above = 0.5 * (now.on_throttle + now.on_brakes - standard.on_throttle - standard.on_brakes);
        if above > VERY_CALM {
            "Very calm, and runs wide early"
        } else if above > CALM {
            "Calmer than Standard"
        } else if above > -CALM {
            "Much like Standard"
        } else {
            "Livelier than Standard"
        }
    }

    fn text_of_page(&self, is_driving: bool) -> String {
        let mut parts = Vec::new();
        if !self.has_values() {
            parts.push(String::from("Nothing can be changed about this car."));
        }
        if !self.message.is_empty() {
            parts.push(self.message.clone());
        } else if let Some(words) = self.words_on_chosen() {
            parts.push(words);
        } else if let Some(reason) = self.files.refused.first() {
            parts.push(format!("{reason}."));
        } else if self.files.are_too_many {
            parts.push(format!("Only the latest {MOST_OWN} of your setups are here."));
        }
        if self.is_pending() {
            parts.push(String::from("The car gets this when you close the page."));
            if is_driving {
                parts.push(String::from("The lap ends, and you go on from a standstill, on new tyres."));
            }
        }
        parts.join(" ")
    }

    /// What is odd about the file of the chosen one.
    fn words_on_chosen(&self) -> Option<String> {
        let Choice::Own(file) = &self.chosen else { return None };
        let own = &self.own[self.own_at(file)?];
        if let Some(complaint) = &own.complaint {
            Some(format!("{complaint}. The file stays as it is, and a change makes a new setup."))
        } else if !own.unknown.is_empty() {
            Some(String::from("Its file has something that this version of the game doesn't know."))
        } else {
            None
        }
    }

    fn complaints_page(&self) -> Page {
        let now = self.now();
        let mut items = Vec::new();
        for (at, complaint) in complaints(self.is_front_driven()).iter().enumerate() {
            let mut item = Item::button(COMPLAINT + at as Id, complaint.text);
            match complaint.remedies.iter().find(|remedy| self.cured(&now, remedy).is_some()) {
                Some(remedy) => item.help = format!("One step of {}.", remedy.name),
                None => item.why_not = Some(String::from("Both remedies are at their end, or would make the car spin.")),
            }
            items.push(item);
        }
        Page { text: self.message.clone(), ..page("What is the car doing?", items) }
    }

    /// The setup after all steps of a remedy, or `None` if one of them can't be made.
    fn cured(&self, now: &Setup, remedy: &Remedy) -> Option<Setup> {
        let take = |steps: &mut dyn Iterator<Item = &(Value, bool)>| {
            let mut next = now.clone();
            for (value, is_up) in steps {
                next = self.garage.stepped(&next, *value, *is_up).ok()?;
            }
            Some(next)
        };
        // Near a limit, one order may be allowed and the other not.
        take(&mut remedy.steps.iter()).or(take(&mut remedy.steps.iter().rev()))
    }

    fn deleting_page(&self) -> Page {
        let name = self.saved(&self.chosen).map_or("", |setup| setup.name.as_str());
        let items = vec![Item::button(KEEP, "Keep it").large(), Item::button(DELETE, "Delete")];
        Page {
            text: String::from("Its file will be gone."),
            place: Place::Centre,
            is_sudden: true,
            ..page(&format!("Delete {name}?"), items)
        }
    }

    /// `now` is the time, which becomes the name of a new file, such as `20261223-141502`.
    pub fn answer(&mut self, answer: &Answer, store: &Store, now: &str) -> Outcome {
        if *answer == Answer::Go {
            return Outcome::Drive;
        }
        match self.sheet {
            Sheet::Values => return self.answer_values(answer, store, now),
            Sheet::Complaints => self.answer_complaints(answer, now),
            Sheet::Deleting => match answer {
                Answer::Chosen(DELETE) => {
                    self.delete(store);
                    self.sheet = Sheet::Values;
                }
                Answer::Chosen(KEEP) | Answer::Back => self.sheet = Sheet::Values,
                _ => {}
            },
        }
        Outcome::Stay
    }

    fn answer_values(&mut self, answer: &Answer, store: &Store, now: &str) -> Outcome {
        match answer {
            Answer::Back => return Outcome::Back,
            Answer::Picked(CHOICE, at) => {
                let choice = if *at < self.presets.len() {
                    Choice::Preset(self.presets[*at].name.clone())
                } else if let Some(own) = self.own.get(*at - self.presets.len()) {
                    Choice::Own(own.file.clone())
                } else {
                    return Outcome::Stay;
                };
                self.choose(choice, store);
            }
            Answer::Second(CHOICE) => {
                if matches!(self.chosen, Choice::Own(_)) && !self.is_reading() {
                    self.message = String::new();
                    self.sheet = Sheet::Deleting;
                }
            }
            Answer::Chosen(COMPLAINING) => {
                self.message = String::new();
                self.stop = None;
                self.sheet = Sheet::Complaints;
            }
            Answer::Chosen(COPY) => {
                self.save(store);
                self.stop = None;
                self.message = String::new();
                let setup = self.now();
                if self.copy(&setup, now) {
                    self.message = format!("This is {} now.", self.now().name);
                }
            }
            Answer::Moved(id, shown) => {
                if let Some(value) = value_of(*id) {
                    self.slide(value, *shown / look(value).factor, now);
                }
            }
            Answer::Second(id) => {
                if let Some(value) = value_of(*id) {
                    self.slide(value, value.of(self.garage.car()), now);
                }
            }
            _ => {}
        }
        Outcome::Stay
    }

    fn slide(&mut self, value: Value, goal: f64, now: &str) {
        self.message = String::new();
        let before = self.now();
        let (mut next, mut stop) = self.garage.moved(&before, value, goal);
        let way = goal - self.garage.value(&before, value);
        // The menu counts steps from the slider's end, and the car's own value may lie between two of them or outside the
        // range. Then the place nearest to the goal is where the slider is, and it goes one on.
        if next.values == before.values && matches!(stop, None | Some(Stop::Range)) && way.abs() > 1e-6 * goal.abs() {
            match self.garage.stepped(&before, value, way > 0.0) {
                Ok(stepped) => (next, stop) = (stepped, None),
                Err(reason) => stop = Some(reason),
            }
        }
        self.stop = stop.map(|stop| (value, stop));
        self.change(&next, now);
    }

    fn answer_complaints(&mut self, answer: &Answer, now: &str) {
        match answer {
            Answer::Back => self.sheet = Sheet::Values,
            Answer::Chosen(id) => {
                let complaints = complaints(self.is_front_driven());
                let Some(complaint) = id.checked_sub(COMPLAINT).and_then(|at| complaints.get(at as usize)) else { return };
                let before = self.now();
                for remedy in &complaint.remedies {
                    if let Some(next) = self.cured(&before, remedy) {
                        self.message = String::new();
                        self.change(&next, now);
                        if self.message.is_empty() {
                            let (value, _) = remedy.steps[0];
                            let look = look(value);
                            let (old, new) = (self.garage.value(&before, value), self.garage.value(&next, value));
                            self.message = format!("{}: {} instead of {}.", look.alone, written(value, new), written(value, old));
                            if remedy.steps.len() > 1 {
                                self.message = format!("Changed: {}.", remedy.name);
                            }
                        }
                        self.sheet = Sheet::Values;
                        return;
                    }
                }
            }
            _ => {}
        }
    }
}

fn page(title: &str, items: Vec<Item>) -> Page {
    Page {
        title: String::from(title),
        subtitle: String::new(),
        text: String::new(),
        tabs: Vec::new(),
        tab: 0,
        items,
        place: Place::Side,
        darkness: 0.5,
        is_sudden: false,
        back: Some(String::from("Back")),
        card: Vec::new(),
        has_sign: false,
    }
}

fn value_of(id: Id) -> Option<Value> {
    id.checked_sub(VALUE).and_then(|at| Value::ALL.get(at as usize).copied())
}

/// With its unit, as the slider writes it.
fn written(value: Value, number: f64) -> String {
    let look = look(value);
    let number = (number * look.factor * 100.0).round() / 100.0;
    let gap = if look.unit.is_empty() || look.unit == "%" { "" } else { " " };
    format!("{number}{gap}{}", look.unit)
}
