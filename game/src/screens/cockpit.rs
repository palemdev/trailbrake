//! The view from the cockpit on a monitor. The world stays in sight beside the page, and each change counts at once.

use super::{plain, side, Step};
use crate::game::Game;
use ::settings::{change, cockpit_items};
use menu::{Answer, Page};

pub(super) fn page(game: &Game) -> Page {
    Page { subtitle: game.title(), darkness: 0.0, ..side("View from the cockpit", cockpit_items(&game.settings)) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    if change(answer, &mut game.settings) { Step::Stay } else { plain(answer) }
}
