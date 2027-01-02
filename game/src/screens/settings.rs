//! What the player can set. The page itself is in the package `settings`, and what follows from a change in `Game::apply`.

use super::first::First;
use super::{plain, Screen, Step};
use crate::game::Game;
use ::settings::{leave_out_photo, Sheet, COCKPIT, FIRST_DRIVE, GRAPHICS_TEST, HEADSET, MONITORS, PAD, SCREEN, WHEEL};
use menu::{Answer, Page};

pub(super) fn page(sheet: &Sheet, game: &Game) -> Page {
    let mut page = sheet.page(&game.settings, &game.names);
    if let Some(item) = page.items.iter_mut().find(|item| item.id == GRAPHICS_TEST) {
        item.why_not = game.why_no_graphics_test().map(String::from);
    }
    if !game.painter.has_photo {
        leave_out_photo(&mut page.items);
    }
    Page { subtitle: game.title(), ..page }
}

pub(super) fn answer(sheet: &mut Sheet, answer: &Answer, game: &mut Game) -> Step {
    if *answer == Answer::Chosen(WHEEL) {
        return Step::Open(Screen::Wheel);
    }
    if *answer == Answer::Chosen(FIRST_DRIVE) {
        return Step::Open(Screen::First(First::new()));
    }
    if *answer == Answer::Chosen(MONITORS) {
        return Step::Open(Screen::Monitors);
    }
    if *answer == Answer::Chosen(COCKPIT) {
        return Step::Open(Screen::Cockpit);
    }
    if *answer == Answer::Chosen(HEADSET) {
        return Step::Open(Screen::Headset);
    }
    if *answer == Answer::Chosen(PAD) {
        return Step::Open(Screen::Pad);
    }
    if *answer == Answer::Chosen(SCREEN) {
        return Step::Open(Screen::Display);
    }
    if *answer == Answer::Chosen(GRAPHICS_TEST) {
        return if game.why_no_graphics_test().is_none() { Step::Open(Screen::GraphicsTest) } else { Step::Stay };
    }
    let has_pad = game.has_pad();
    if sheet.answer(answer, &mut game.settings, has_pad) { Step::Stay } else { plain(answer) }
}
