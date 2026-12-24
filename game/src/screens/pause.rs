//! The pause.

use super::{controls, laps, plain, setups, side, Screen, Step};
use super::player::Player;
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
const SETUP: Id = 7;
const LAPS: Id = 8;
const WATCH: Id = 9;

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
        items.extend(controls::in_brief(game.device, &game.names));
        Page {
            subtitle: game.title(),
            is_sudden: self.is_sudden,
            back: Some(String::from("Continue")),
            ..side("Paused", items)
        }
    }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(CONTINUE) => Step::Drive(None),
        Answer::Chosen(AGAIN) => Step::Drive(Some(Command::Reset)),
        Answer::Chosen(RECOVER) => Step::Drive(Some(Command::Recover)),
        Answer::Chosen(SETUP) => {
            game.open_setups();
            Step::Open(Screen::Setups { is_driving: true })
        }
        Answer::Chosen(LAPS) => Step::Open(Screen::Laps),
        Answer::Chosen(WATCH) => match game.laps.this_drive() {
            Some(film) => Step::Open(Screen::Player(Box::new(Player::new("This drive", film, game.painter.body())))),
            None => Step::Stay,
        },
        Answer::Chosen(SETTINGS) => Step::Open(Screen::Settings(Sheet::new())),
        Answer::Chosen(START_SCREEN) => Step::StartScreen,
        Answer::Chosen(QUIT) => Step::Open(Screen::Quit),
        _ => plain(answer),
    }
}
