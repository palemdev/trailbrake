//! The seat and the display of whoever wears a headset. The world stays in sight around the page, and each change counts at once.

use super::{plain, side, Step};
use crate::game::Game;
use ::settings::{change, headset_items};
use menu::{Answer, Id, Item, Page};
use tb_types::Command;

/// Apart from those of the settings.
const CENTRE: Id = 100;

pub(super) fn page(game: &Game) -> Page {
    let help = "Sit as you want to drive, look ahead, and press it. It puts your eyes where the driver's are.";
    let mut items = vec![Item::button(CENTRE, "Centre the view").with_help(help)];
    items.extend(headset_items(&game.settings));
    Page { subtitle: game.title(), darkness: 0.0, ..side("Seat and display in VR", items) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    if *answer == Answer::Chosen(CENTRE) {
        return Step::Do(Command::Centre);
    }
    if change(answer, &mut game.settings) { Step::Stay } else { plain(answer) }
}
