//! What lies over the picture while one drives. It stays in sight around the page, and each change counts at once.

use super::{plain, side, Step};
use crate::game::Game;
use ::settings::{change, screen_items};
use menu::{Answer, Page, Place};

pub(super) fn page(game: &Game) -> Page {
    let items = screen_items(&game.settings, game.options.demo);
    Page { subtitle: game.title(), place: Place::Low, darkness: 0.0, ..side("On the screen", items) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    if change(answer, &mut game.settings) { Step::Stay } else { plain(answer) }
}
