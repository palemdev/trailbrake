//! The setups of the car. The package `setups` has the page itself.

use super::Step;
use crate::game::Game;
use menu::{Answer, Item, Page};
use setups::Outcome;

/// The entry on other pages.
pub(super) fn entry(id: menu::Id, game: &Game) -> Item {
    Item::button(id, "Car setup").with_help(&format!("The car has {}.", game.setups.name()))
}

pub(super) fn page(is_driving: bool, game: &Game) -> Page {
    let folder = game.options.data.as_deref().unwrap_or("the player's folder");
    Page { subtitle: game.title(), ..game.setups.page(folder, is_driving) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    match game.answer_setups(answer) {
        Outcome::Stay => Step::Stay,
        Outcome::Back => {
            game.close_setups();
            Step::Back
        }
        Outcome::Drive => {
            game.close_setups();
            Step::Drive(None)
        }
    }
}
