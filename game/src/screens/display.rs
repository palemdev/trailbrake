//! What lies over the picture while one drives. It stays in sight around the page, and each change counts at once.

use super::{plain, side, Screen, Step};
use crate::game::Game;
use ::settings::{change, screen_items};
use menu::{Answer, Id, Item, Page, Place};
use pages::arrange::Arrange;

/// The settings have the numbers below it.
const ARRANGE: Id = 100;

pub(super) fn page(game: &Game) -> Page {
    let mut items = screen_items(&game.settings, game.options.demo);
    let help = "Puts times, map, gauges, radar and mirror where you want them, each as large as you want.";
    // Below the size of all of it.
    items.insert(items.len().min(1), Item::button(ARRANGE, "Arrange the display").with_help(help));
    Page { subtitle: game.title(), place: Place::Low, darkness: 0.0, ..side("On the screen", items) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(ARRANGE) => Step::Open(Screen::Arrange(Arrange::new(game.options.demo))),
        _ if change(answer, &mut game.settings) => Step::Stay,
        _ => plain(answer),
    }
}
