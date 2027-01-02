//! How a gamepad steers and brakes. `Game::apply` tells the devices of each change at once.

use super::{plain, side, Step};
use crate::game::Game;
use ::settings::{change, pad_items};
use menu::{Answer, Page};

pub(super) fn page(game: &Game) -> Page {
    Page { subtitle: game.title(), ..side("Gamepad", pad_items(&game.settings)) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    if change(answer, &mut game.settings) { Step::Stay } else { plain(answer) }
}
