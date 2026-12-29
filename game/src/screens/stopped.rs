//! What is left after three faults in ten seconds.

use super::{side, to_start_screen, Screen, Step};
use crate::game::Game;
use menu::{Answer, Id, Item, Page, Place};
use tb_types::Command;

const AGAIN: Id = 1;
const START_SCREEN: Id = 2;
const QUIT: Id = 3;

pub(super) fn page(game: &Game) -> Page {
    let mut items = vec![Item::button(AGAIN, "Start again").large()];
    if !game.options.demo {
        items.extend([Item::button(START_SCREEN, "Start screen"), Item::button(QUIT, "Quit")]);
    }
    Page {
        subtitle: game.title(),
        text: String::from("The simulation failed three times in ten seconds. It goes on from the start of the track."),
        place: Place::Centre,
        is_sudden: true,
        back: None,
        ..side("Simulation stopped", items)
    }
}

pub(super) fn answer(answer: &Answer, game: &Game) -> Step {
    match answer {
        Answer::Chosen(AGAIN) => Step::Drive(Some(Command::Reset)),
        Answer::Chosen(START_SCREEN) => if game.is_weekend_on() { to_start_screen(game) } else { Step::StartScreen },
        Answer::Chosen(QUIT) if game.is_weekend_on() => Step::Open(Screen::Quit),
        Answer::Chosen(QUIT) => Step::Quit,
        _ => Step::Stay,
    }
}
