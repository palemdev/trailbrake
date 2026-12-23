//! What the player can set. The page itself is in the package `settings`, and what follows from a change in `Game::apply`.

use super::{plain, Step};
use crate::game::Game;
use ::settings::Sheet;
use menu::{Answer, Page};

pub(super) fn page(sheet: &Sheet, game: &Game) -> Page {
    Page { subtitle: game.title(), ..sheet.page(&game.settings, &game.names) }
}

pub(super) fn answer(sheet: &mut Sheet, answer: &Answer, game: &mut Game) -> Step {
    let has_pad = game.has_pad();
    if sheet.answer(answer, &mut game.settings, has_pad) { Step::Stay } else { plain(answer) }
}
