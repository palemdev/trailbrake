//! The pages that the player's AI agent has made. `pages::coach` has all that doesn't need the game.

use super::{plain, Screen, Step};
use crate::game::Game;
use canvas::Area;
use menu::{Answer, Page};
use pages::coach::{self, Reader};
use tb_types::Quad;

pub(super) fn open(game: &mut Game) -> Screen {
    // What a notice says of them is here.
    game.clear_notice(false);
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
    // While an exercise runs, a new one follows by itself.
    let start = if game.is_practising() { None } else { coach::start(coach::START, game.trainer()) };
    coach::page(reader, game.shelf(), start, game.title())
}

pub(super) fn answer(answer: &Answer, reader: &mut Reader, game: &mut Game) -> Step {
    if *answer == Answer::Chosen(coach::START) {
        return begin(game);
    }
    // As on other pages, the control of the pause leads on to the car.
    if *answer == Answer::Go { plain(answer) } else { coach::answer(reader, answer, game.shelf()).into() }
}

/// To the exercise that waits, whose briefing opens there.
pub(super) fn begin(game: &mut Game) -> Step {
    if game.begin_agents_exercise() { Step::Drive(None) } else { Step::Stay }
}

/// The page that the player looks at, in what the menu leaves free of the window.
pub(super) fn beside(reader: &mut Reader, game: &Game, page: Area, size: (u32, u32), top: f64) -> Vec<Quad> {
    let place = coach::beside(page, size, top);
    let mut canvas = game.painter.canvas(size);
    // The agent hears that the player sees a page, so what counts is whether something is there.
    let has_room = match reader.present(game.shelf()) {
        Some(kept) => chart::draw(&mut canvas, &coach::board(&kept.page), place, reader.sheet()),
        None => chart::has_room(&canvas, place),
    };
    reader.set_room(has_room);
    canvas.into_quads()
}
