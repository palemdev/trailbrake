//! What to do in an exercise of the coach's, before it begins. `pages::briefing` makes the page.

use super::{coached, review, Screen, Step};
use crate::game::Game;
use canvas::Area;
use menu::{Answer, Page};
use pages::briefing::{self, COACH, LEAVE, SHEET, START};
use pages::coach::Reader;
use tb_types::Quad;
use training::Briefing;

/// The one that is to open now.
pub(super) fn next(game: &mut Game) -> Option<Screen> {
    let briefing = game.take_briefing()?;
    game.clear_notice(true);
    let reader = Reader::beside_briefing(game.shelf(), briefing.has_page);
    Some(Screen::Briefing { briefing: Box::new(briefing), reader })
}

pub(super) fn page(briefing: &Briefing, reader: &Reader, game: &Game) -> Page {
    Page { subtitle: game.title(), ..briefing::page(briefing, reader, game.trainer(), game.is_mph()) }
}

pub(super) fn answer(answer: &Answer, reader: &mut Reader, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(START) | Answer::Go => game.close_briefing(),
        // Not by Escape, which goes on from a review: pressed twice, it would end the exercise.
        Answer::Chosen(LEAVE) => game.session.end_practice(),
        // Without room beside this page, it gets one of its own.
        Answer::Chosen(COACH) if !reader.has_room() => return Step::Open(coached::open(game)),
        Answer::Chosen(COACH) => {
            reader.change(game.shelf());
            return Step::Stay;
        }
        Answer::Chosen(SHEET) => {
            reader.turn(game.shelf());
            return Step::Stay;
        }
        _ => return Step::Stay,
    }
    Step::Drive(None)
}

/// What is beside the page: the coach's, or the picture of the piece.
pub(super) fn beside(briefing: &Briefing, reader: &mut Reader, game: &Game, page: Area, size: (u32, u32), top: f64) -> Vec<Quad> {
    let quads = coached::beside(reader, game, page, size, top);
    if !quads.is_empty() {
        return quads;
    }
    let Some(line) = review::line(game, briefing.start, briefing.length) else { return quads };
    game.painter.sketch(&briefing::sketch(briefing, line), pages::coach::beside(page, size, top), size)
}
