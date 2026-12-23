//! The pause.

use super::{controls, plain, side, Screen, Step};
use crate::game::Game;
use menu::{Answer, Id, Item, Page};
use settings::Sheet;
use tb_types::Command;

const CONTINUE: Id = 1;
const AGAIN: Id = 2;
const RECOVER: Id = 3;
const SETTINGS: Id = 4;
const START_SCREEN: Id = 5;
const QUIT: Id = 6;

pub struct Pause {
    /// The focus or the gamepad was lost, and nobody asked for a pause.
    pub is_sudden: bool,
}

impl Pause {
    pub(super) fn page(&self, game: &Game) -> Page {
        let mut items = vec![
            Item::button(CONTINUE, "Continue"),
            Item::button(AGAIN, "Start again").with_help("Back to the start, in the same drive."),
            Item::button(RECOVER, "Back on the track").with_help("Where the car was last on the road. This lap won't count."),
            Item::button(SETTINGS, "Settings"),
            Item::button(START_SCREEN, "Start screen").with_help("Ends this drive."),
            Item::button(QUIT, "Quit"),
        ];
        items.extend(controls::in_brief(game.device, &game.names));
        Page {
            subtitle: game.title(),
            is_sudden: self.is_sudden,
            back: Some(String::from("Continue")),
            ..side("Paused", items)
        }
    }
}

pub(super) fn answer(answer: &Answer) -> Step {
    match answer {
        Answer::Chosen(CONTINUE) => Step::Drive(None),
        Answer::Chosen(AGAIN) => Step::Drive(Some(Command::Reset)),
        Answer::Chosen(RECOVER) => Step::Drive(Some(Command::Recover)),
        Answer::Chosen(SETTINGS) => Step::Open(Screen::Settings(Sheet::new())),
        Answer::Chosen(START_SCREEN) => Step::StartScreen,
        Answer::Chosen(QUIT) => Step::Open(Screen::Quit),
        _ => plain(answer),
    }
}
