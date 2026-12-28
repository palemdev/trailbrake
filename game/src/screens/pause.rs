//! The pause.

use super::{attempts, controls, end_race, graphics, laps, online, plain, race_again, setups, side, to_start_screen, Screen, Step};
use pages::player::Player;
use crate::game::Game;
use crate::practice::how_to;
use input::Control;
use menu::{Answer, Id, Item, Page};
use settings::Sheet;
use tb_types::Command;

const CONTINUE: Id = 1;
const AGAIN: Id = 2;
const RECOVER: Id = 3;
const SETTINGS: Id = 4;
const START_SCREEN: Id = 5;
const QUIT: Id = 6;
const SETUP: Id = 7;
const LAPS: Id = 8;
const WATCH: Id = 9;
const FORCE: Id = 10;
const GRAPHICS: Id = 11;
const END_PRACTICE: Id = 12;
const ATTEMPTS: Id = 13;

pub struct Pause {
    /// The focus or the gamepad was lost, and nobody asked for a pause.
    pub is_sudden: bool,
}

impl Pause {
    pub(super) fn page(&self, game: &Game) -> Page {
        if game.is_online() {
            return online::pause(game, self.is_sudden);
        }
        if game.is_show() {
            return self.page_of_show(game);
        }
        if game.is_racing() {
            return self.page_of_race(game);
        }
        if game.is_practising() {
            return self.page_of_practice(game);
        }
        let mut items = vec![
            Item::button(CONTINUE, "Continue"),
            Item::button(AGAIN, "Start again").with_help("Back to the start, in the same drive."),
            Item::button(RECOVER, "Back on the track").with_help("Where the car was last on the road. This lap won't count."),
        ];
        if game.laps.has_track() {
            items.push(laps::entry(LAPS));
        }
        let why_not = if game.laps.has_drive() { None } else { Some(String::from("This drive has only just begun.")) };
        items.push(Item { why_not, ..Item::button(WATCH, "Watch this drive") });
        items.extend([
            setups::entry(SETUP, game),
            Item::button(SETTINGS, "Settings"),
            Item::button(START_SCREEN, "Start screen").with_help("Ends this drive."),
            Item::button(QUIT, "Quit"),
        ]);
        add_force(&mut items, game);
        items.extend(controls::in_brief(game.device, &game.names));
        if game.laps.has_track() {
            items.push(Item::text(&how_to(&controls::presses(game.device, &game.names, Control::Practise))));
        }
        Page {
            subtitle: game.title(),
            is_sudden: self.is_sudden,
            back: Some(String::from("Continue")),
            ..side("Paused", items)
        }
    }

    /// The car, its setup and its aids stay as they were at the start of the piece.
    fn page_of_practice(&self, game: &Game) -> Page {
        let why_not = Some(String::from("Not during an exercise."));
        let mut items = vec![
            Item::button(CONTINUE, "Continue"),
            Item::button(AGAIN, "Next attempt").with_help("The car goes back to the lead-in at once."),
            Item::button(END_PRACTICE, "End the exercise").with_help("The car goes to the start with new tyres. The attempts are gone then."),
            attempts::entry(ATTEMPTS),
            Item { why_not, ..setups::entry(SETUP, game) },
            Item::button(SETTINGS, "Settings").with_help("The driving aids count again after the exercise."),
            Item::button(START_SCREEN, "Start screen").with_help("Ends this drive."),
            Item::button(QUIT, "Quit"),
        ];
        add_force(&mut items, game);
        items.extend(controls::in_brief(game.device, &game.names));
        Page {
            subtitle: game.title(),
            is_sudden: self.is_sudden,
            back: Some(String::from("Continue")),
            ..side("Exercise paused", items)
        }
    }

    /// The hints for whoever watches are in the picture.
    fn page_of_show(&self, game: &Game) -> Page {
        let items = vec![
            Item::button(CONTINUE, "Continue"),
            Item::button(AGAIN, "Start again").with_help("Another race, from the grid."),
            graphics::entry(GRAPHICS),
            Item::button(SETTINGS, "Settings"),
            Item::button(START_SCREEN, "Start screen").with_help("Ends this race."),
            Item::button(QUIT, "Quit"),
        ];
        Page {
            subtitle: game.title(),
            is_sudden: self.is_sudden,
            back: Some(String::from("Continue")),
            ..side("Race paused", items)
        }
    }

    /// Laps don't count in a race, and nobody changes their car on the way.
    fn page_of_race(&self, game: &Game) -> Page {
        let why_not = Some(String::from("Not during a race."));
        let mut items = vec![
            Item::button(CONTINUE, "Continue"),
            Item::button(AGAIN, "Start again").with_help("Another race, from the grid."),
            Item::button(RECOVER, "Back on the track").with_help("You wait beside it until there is room for you."),
            Item { why_not, ..setups::entry(SETUP, game) },
            Item::button(SETTINGS, "Settings"),
            Item::button(START_SCREEN, "Start screen").with_help("Ends this race."),
            Item::button(QUIT, "Quit"),
        ];
        add_force(&mut items, game);
        items.extend(controls::in_brief(game.device, &game.names));
        Page {
            subtitle: game.title(),
            is_sudden: self.is_sudden,
            back: Some(String::from("Continue")),
            ..side("Race paused", items)
        }
    }
}

/// Below what continues, if the steering wheel ran away from its force.
fn add_force(items: &mut Vec<Item>, game: &Game) {
    if game.wheel.desk.is_locked() {
        let help = "It went off since the wheel turned fast against it. If it does so again, set the wheel up again.";
        items.insert(1, Item::button(FORCE, "Wheel's force on again").with_help(help));
    }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    if game.is_online() {
        return online::answer_pause(answer, game);
    }
    match answer {
        Answer::Chosen(CONTINUE) => Step::Drive(None),
        Answer::Chosen(AGAIN) if game.is_race_on() => Step::Open(Screen::EndRace(end_race::Next::Race)),
        Answer::Chosen(AGAIN) if game.is_racing() || game.is_show() => race_again(game),
        Answer::Chosen(AGAIN) => Step::Drive(Some(Command::Reset)),
        Answer::Chosen(FORCE) => {
            game.wheel.unlock(&game.session);
            Step::Stay
        }
        Answer::Chosen(RECOVER) => Step::Drive(Some(Command::Recover)),
        Answer::Chosen(SETUP) => {
            game.open_setups();
            Step::Open(Screen::Setups { is_driving: true })
        }
        Answer::Chosen(END_PRACTICE) => {
            game.session.end_practice();
            Step::Drive(None)
        }
        Answer::Chosen(ATTEMPTS) => Step::Open(Screen::Attempts),
        Answer::Chosen(GRAPHICS) => Step::Open(Screen::Graphics),
        Answer::Chosen(LAPS) => Step::Open(Screen::Laps),
        Answer::Chosen(WATCH) => match game.laps.this_drive() {
            Some(film) => Step::Open(Screen::Player(Box::new(Player::new("This drive", film, game.painter.body())))),
            None => Step::Stay,
        },
        Answer::Chosen(SETTINGS) => Step::Open(Screen::Settings(Sheet::new())),
        Answer::Chosen(START_SCREEN) => to_start_screen(game),
        Answer::Chosen(QUIT) => Step::Open(Screen::Quit),
        _ => plain(answer),
    }
}
