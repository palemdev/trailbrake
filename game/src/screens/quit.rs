//! The question before the game ends.

use super::{side, Step};
use menu::{Answer, Id, Item, Page, Place};

const STAY: Id = 1;
const QUIT: Id = 2;

pub(super) fn page() -> Page {
    let items = vec![Item::button(STAY, "Stay"), Item::button(QUIT, "Quit")];
    Page {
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
