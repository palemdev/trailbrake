//! The pages that the player's AI agent has made. `pages::coach` has all that doesn't need the game.

use super::{Screen, Step};
use crate::game::Game;
use canvas::Area;
use menu::{Answer, Page};
use pages::coach::{self, Reader};
use tb_types::Quad;

pub(super) fn open(game: &Game) -> Screen {
    Screen::Coached(Reader::new(game.shelf()))
}

/// Once per frame. The agent hears which pages the player has seen.
pub(super) fn pass(reader: &mut Reader, game: &mut Game) -> Step {
    if let Some(number) = reader.follow(game.shelf()) {
        game.read_page(number);
    }
    Step::Stay
}

pub(super) fn page(reader: &Reader, game: &Game) -> Page {
    coach::page(reader, game.shelf(), game.title())
}

pub(super) fn answer(answer: &Answer, reader: &mut Reader, game: &Game) -> Step {
    coach::answer(reader, answer, game.shelf()).into()
}

/// The page that the player looks at, in what the menu leaves free of the window.
pub(super) fn beside(reader: &mut Reader, game: &Game, page: Area, size: (u32, u32), top: f64) -> Vec<Quad> {
    let place = coach::beside(page, size, top);
    let mut canvas = game.painter.canvas(size);
    reader.set_room(chart::has_room(&canvas, place));
    if let Some(kept) = reader.present(game.shelf()) {
        chart::draw(&mut canvas, &coach::board(&kept.page), place, reader.sheet());
    }
    canvas.into_quads()
}
