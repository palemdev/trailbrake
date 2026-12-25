//! The page from which a race begins, where one sets what it is like.

use super::{plain, race_again, side, Step};
use crate::game::Game;
use ::settings::{change, race_items};
use menu::{Answer, Id, Item, Page};

/// The settings have the ids up to 99.
const START: Id = 100;

pub(super) fn page(game: &Game) -> Page {
    let mut items = vec![Item::button(START, "Start the race")];
    items.extend(race_items(&game.settings));
    items.push(Item::text("Laps in a race count neither as best laps nor for the ghost, since others may tow you."));
    Page { subtitle: game.title(), darkness: 0.0, back: Some(String::from("Back")), ..side("Race", items) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(START) => race_again(game),
        answer if change(answer, &mut game.settings) => Step::Stay,
        _ => plain(answer),
    }
}
