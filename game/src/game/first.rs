//! A new player's first drive beside the session. The package `firstdrive` has the rules, and the computer's driver makes the
//! starts on a thread of its own, one ahead if it can.

use super::*;
use crate::starts::{Ground, Unmade};
use content::{cars, tracks};
use exercise::Stage;
use firstdrive::{Controls, FirstDrive, Hands, Moment, Part, Step, Wanted, Words, PACES};
use pages::first::Standing;
use session::{ExerciseNow, Lesson, PracticeNote};

/// The setting's values.
const ROLLING: usize = 1;
const CORNER: usize = 2;
const DONE: usize = 3;

/// The names of the mouse's buttons and of the pedals are nowhere else.
const PEDALS: [&str; 2] = ["Right pedal", "Brake pedal"];

pub struct First {
    drive: FirstDrive,
    /// The starts that the session was given, whose numbers are their places from 1 on.
    given: Vec<Wanted>,
    /// The one that drives now.
    present: Option<Wanted>,
    making: Vec<(Wanted, Making<Result<Lesson, Unmade>>)>,
    /// The player has pressed the button.
    is_begun: bool,
    /// The next start doesn't wait for the end of an attempt.
    is_at_once: bool,
    /// In the present attempt.
    has_braked: bool,
    /// The part that the log has.
    told: String,
    /// The page at the end has been open.
    has_told: bool,
}

impl Game<'_> {
    /// Whether there can be a first drive here at all.
    pub fn may_drive_first(&self) -> bool {
        let options = self.options;
        !options.demo && options.track_number().is_some() && stem(options.tracks.path(tracks::COMMON)) == firstdrive::TRACK && options.garage.stem(cars::COMMON) == firstdrive::CAR
    }

    pub fn first_standing(&self) -> Standing {
        match self.settings.present().choice(Setting::FirstDrive) {
            0 => Standing::New,
            ROLLING | CORNER => Standing::Begun,
            _ => Standing::Known,
        }
    }

    /// It is on: the display and the pause are its own.
    pub fn is_first_drive(&self) -> bool {
        self.first.as_ref().is_some_and(|first| first.is_begun)
    }

    /// The computer's driver sets out for the first start, if the car and the track are the right ones. With `chooses`, they
    /// become that. True once the start is there.
    pub fn prepare_first(&mut self, chooses: bool) -> bool {
        if self.is_changing() {
            return false;
        }
        let is_right = (self.options.track_number(), self.car, self.options.weather) == (Some(tracks::COMMON), cars::COMMON, Weather::Dry);
        if !is_right {
            if chooses {
                self.choose_weather(Weather::Dry);
                self.choose_car(cars::COMMON);
                self.choose_track(tracks::COMMON);
            }
            return false;
        }
        if self.first.is_none() {
            let part = if self.settings.present().choice(Setting::FirstDrive) == CORNER { Part::Corner } else { Part::Rolling };
            let drive = FirstDrive::new(part);
            self.first = Some(First { drive, given: Vec::new(), present: None, making: Vec::new(), is_begun: false, is_at_once: true, has_braked: false, told: String::new(), has_told: false });
        }
        let Some(wanted) = self.first.as_ref().map(|first| first.drive.wanted()) else { return false };
        self.make_start(wanted);
        self.first.as_ref().is_some_and(|first| first.making.iter().any(|(_, making)| making.is_done()))
    }

    /// The player's button, once the first start is there. The car waits in it until no page is open.
    pub fn begin_first(&mut self) {
        // Of whoever only tries it again, no setting changes.
        if self.first_standing() == Standing::New {
            self.settings.choose(Setting::RacingLine, 1.0);
        }
        if let Some(first) = &mut self.first {
            first.is_begun = true;
        }
        self.send_start();
    }

    /// The player doesn't want it, or no more of it.
    pub fn dismiss_first(&mut self) {
        self.first = None;
        self.settings.choose(Setting::FirstDrive, DONE as f64);
    }

    pub fn end_first(&mut self) {
        self.dismiss_first();
        self.session.end_practice();
    }

    pub fn skip_part(&mut self) {
        self.go_on_first(|drive| drive.skip());
    }

    /// Against ghosts, after the end.
    pub fn go_on_with_ghosts(&mut self) {
        self.go_on_first(|drive| drive.go_on());
    }

    fn go_on_first(&mut self, how: impl FnOnce(&mut FirstDrive) -> Step) {
        if let Some(first) = &mut self.first {
            first.is_at_once = how(&mut first.drive) == Step::Other;
        }
        self.keep_part();
        self.send_start();
    }

    /// What comes after the part, for the pause.
    pub fn next_part(&self) -> &'static str {
        match self.first.as_ref().map(|first| first.drive.part()) {
            Some(Part::Rolling) => "On to one corner, again and again.",
            Some(Part::Corner) => "On to the same corner against a ghost.",
            _ => "On to the end of the first drive.",
        }
    }

    pub fn is_first_over(&self) -> bool {
        self.first.as_ref().is_some_and(|first| first.drive.is_over())
    }

    /// The player left the page before it, and may come back.
    pub fn forget_first(&mut self) {
        self.first = None;
    }

    /// What the player has reached, once the page for it is to open: as the car drives by itself again.
    pub fn takes_first_end(&mut self) -> bool {
        let is_leading_in = matches!(self.practice, PracticeNow::On(now) if matches!(now.stage, Stage::LeadIn { .. }));
        let Some(first) = self.first.as_mut().filter(|first| first.drive.is_over() && !first.has_told && is_leading_in) else { return false };
        first.has_told = true;
        true
    }

    pub fn first_summary(&self) -> String {
        self.first.as_ref().map_or(String::new(), |first| first.drive.summary())
    }

    fn keep_part(&mut self) {
        let Some(first) = &self.first else { return };
        let now = match first.drive.part() {
            _ if first.drive.is_over() => DONE,
            Part::Rolling => ROLLING,
            Part::Corner | Part::Ghosts => CORNER,
        };
        let part = if first.drive.is_over() { String::from("over") } else { format!("{:?}", first.drive.part()) };
        if first.told != part {
            say(&format!("First drive: {part}"));
        }
        if let Some(first) = &mut self.first {
            first.told = part;
        }
        // Whoever has done it before has nothing to go on with.
        if self.first_standing() != Standing::Known {
            self.settings.choose(Setting::FirstDrive, now as f64);
        }
    }

    fn hands(&self) -> Hands {
        match self.raw.source {
            Source::Gamepad => Hands::Pad,
            Source::Wheel => Hands::Wheel,
            Source::Keyboard | Source::Mouse => Hands::Keys,
        }
    }

    /// Once per frame, with what the session's notes say of exercises.
    pub(super) fn follow_first(&mut self, notes: &[PracticeNote], latest: &Snapshot) {
        if !self.is_first_drive() {
            return;
        }
        let hands = self.hands();
        let now = self.practice;
        let Some(first) = &mut self.first else { return };
        for note in notes {
            match note {
                PracticeNote::Made(_, beginning) => {
                    first.present = (beginning.lesson as usize).checked_sub(1).and_then(|at| first.given.get(at)).copied();
                }
                PracticeNote::Attempt(outcome) => {
                    if let Some(from) = first.present {
                        first.drive.hear(from, outcome, hands);
                    }
                }
                _ => {}
            }
        }
        match now {
            PracticeNow::On(now) if matches!(now.stage, Stage::Driving { .. }) => first.has_braked = first.has_braked || latest.control.brake > 0.1,
            PracticeNow::On(_) => first.has_braked = false,
            // It has ended with the drive, or since the simulation failed.
            _ if first.present.is_some() => {
                self.first = None;
                return;
            }
            _ => {}
        }
        self.keep_part();
        self.send_start();
    }

    /// Gives the session the start that is wanted, once it is there, and then has the next one made.
    fn send_start(&mut self) {
        let Some(first) = self.first.as_mut().filter(|first| first.is_begun) else { return };
        let wanted = first.drive.wanted();
        if first.drive.is_over() || first.given.last() == Some(&wanted) {
            if let Some(likely) = first.drive.likely() {
                self.make_start(likely);
            }
            return;
        }
        self.make_start(wanted);
        let Some(first) = &mut self.first else { return };
        let Some(at) = first.making.iter().position(|(of, making)| *of == wanted && making.is_done()) else { return };
        let (_, making) = first.making.swap_remove(at);
        match making.take() {
            Ok(Ok(lesson)) => {
                first.given.push(wanted);
                let lesson = lesson.numbered(first.given.len() as u32);
                if std::mem::replace(&mut first.is_at_once, false) { self.session.practise_lesson(lesson) } else { self.session.practise_next(lesson) }
            }
            failed => {
                complain(&format!("the first drive ends, since its start {wanted:?} can't be made: {:?}", failed.map(|made| made.err())));
                let text = String::from("The first drive can't go on. This is the whole track");
                self.notice.show(self.painter.hud(), text, LONG);
                self.end_first();
            }
        }
    }

    /// On a thread, unless it is made already.
    fn make_start(&mut self, wanted: Wanted) {
        let (Some(track), Some(track_path)) = (self.painter.track().clone(), self.options.track.clone()) else { return };
        let car_path = String::from(self.options.garage.path(cars::COMMON));
        let Some(first) = self.first.as_mut().filter(|first| first.making.iter().all(|(of, _)| *of != wanted)) else { return };
        // Whatever was likely before isn't any more.
        first.making.retain(|(of, _)| *of == first.drive.wanted());
        // The standard setup, whatever the player's car has on.
        let ground = Ground { track, track_path, car_path, car: self.setups.dressed().own };
        let Wanted { place, end, speed, pace } = wanted;
        let aids = Aids { has_abs: true, has_traction_control: true };
        first.making.push((wanted, making(move || ground.at_pace((place, end), speed, PACES[pace].share, aids, true))));
    }

    /// Whether its ghost and the gap to it are to be seen. Both are, unless the first drive is on.
    pub(super) fn first_shows(&self) -> (bool, bool) {
        self.first.as_ref().filter(|first| first.is_begun).map_or((true, true), |first| (first.drive.shows_ghost(), first.drive.shows_gap()))
    }

    /// The pace of the braking zones.
    pub(super) fn first_pace(&self) -> Option<usize> {
        self.first.as_ref().filter(|first| first.is_begun)?.present.map(|present| present.pace)
    }

    /// For the display.
    pub(super) fn first_words(&self, now: &ExerciseNow) -> Option<hud::Quiet> {
        let first = self.first.as_ref().filter(|first| first.is_begun)?;
        let moment = match now.stage {
            Stage::LeadIn { .. } => Moment::LeadIn,
            Stage::Driving { .. } => Moment::Driving { progress: now.progress, has_braked: first.has_braked },
            Stage::Over { .. } => Moment::Over,
        };
        let Words { label, title, text } = first.drive.words(moment, first.present == Some(first.drive.wanted()), &self.controls());
        Some(hud::Quiet { label, title, text })
    }

    fn controls(&self) -> Controls {
        let (names, key) = (&self.names, |control: Control| self.names.keys(control));
        let hands = self.hands();
        let [throttle, brake] = match hands {
            Hands::Pad => ["Right trigger", "Left trigger"].map(String::from),
            Hands::Wheel => PEDALS.map(String::from),
            Hands::Keys => [Control::Throttle, Control::Brake].map(key),
        };
        let steer = match self.raw.source {
            Source::Gamepad => String::from("Left stick"),
            Source::Wheel => String::from("The wheel"),
            Source::Mouse => String::from("Mouse"),
            Source::Keyboard => format!("{} and {}", names.key(Control::Left), names.key(Control::Right)),
        };
        let pause = if hands == Hands::Pad { String::from(names.start()) } else { String::from("Escape") };
        Controls { hands, steer, throttle, brake, pause }
    }
}

/// Whether nobody has driven here yet: no settings that say so, no laps and no recordings. Whoever chose a car or a track by
/// an option knows what they want.
pub fn is_new_player(options: &Options, settings: &Settings) -> bool {
    let has_none = |folder: String| std::fs::read_dir(folder).map_or(true, |mut files| files.next().is_none());
    let Some(data) = &options.data else { return false };
    let is_asked = options.tracks.given().is_none() && options.garage.given().is_none() && options.join.is_none();
    let present = settings.present();
    is_asked && !present.is_on(Setting::HasDriven) && present.choice(Setting::FirstDrive) == 0 && has_none(format!("{data}/laps")) && has_none(format!("{data}/recordings"))
}
