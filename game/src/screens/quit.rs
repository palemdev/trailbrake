//! The question before the game ends.

use super::{side, Step};
use crate::game::Game;
use menu::{Answer, Id, Item, Page, Place};

const STAY: Id = 1;
const QUIT: Id = 2;

pub(super) fn page(game: &Game) -> Page {
    let items = vec![Item::button(STAY, "Stay").large(), Item::button(QUIT, "Quit")];
    let text = if game.is_weekend_on() {
        "The race weekend ends without a result."
    } else if game.is_race_on() {
        "The race ends without a result."
    } else {
        ""
    };
    Page {
        text: String::from(text),
        place: Place::Centre,
        is_sudden: true,
        back: Some(String::from("Stay")),
        ..side("Quit Trailbrake?", items)
    }
}

pub(super) fn answer(answer: &Answer) -> Step {
    match answer {
        Answer::Chosen(STAY) | Answer::Back => Step::Back,
        Answer::Chosen(QUIT) => Step::Quit,
        _ => Step::Stay,
    }
}
