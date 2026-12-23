//! What is left after three faults in ten seconds.

use super::{side, Step};
use crate::game::Game;
use menu::{Answer, Id, Item, Page, Place};
use tb_types::Command;

const AGAIN: Id = 1;
const START_SCREEN: Id = 2;
const QUIT: Id = 3;

pub(super) fn page(game: &Game) -> Page {
    let items = vec![
        Item::button(AGAIN, "Start again"),
        Item::button(START_SCREEN, "Start screen"),
        Item::button(QUIT, "Quit"),
    ];
    Page {
        subtitle: game.title(),
        text: String::from("The simulation failed three times in ten seconds. It goes on from the start of the track."),
        place: Place::Centre,
        is_sudden: true,
        back: None,
        ..side("Simulation stopped", items)
    }
}

pub(super) fn answer(answer: &Answer) -> Step {
    match answer {
        Answer::Chosen(AGAIN) => Step::Drive(Some(Command::Reset)),
        Answer::Chosen(START_SCREEN) => Step::StartScreen,
        Answer::Chosen(QUIT) => Step::Quit,
        _ => Step::Stay,
    }
}
