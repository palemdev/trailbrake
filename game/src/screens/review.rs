//! The review of an exercise. `pages::review` makes the page.

use super::{attempts, coached, Screen, Step};
use crate::game::Game;
use canvas::Area;
use hud::Sketch;
use math::Vec3;
use menu::{Answer, Page};
use pages::coach::Reader;
use pages::review::{ATTEMPTS, COACH, CONTINUE, END_PRACTICE, SHEET};
use tb_types::{Command, Quad};

/// The picture's line has this many points.
const POINTS: usize = 80;

pub(super) fn page(is_sudden: bool, reader: &Reader, game: &Game) -> Page {
    let page = pages::review::page(game.trainer(), reader, attempts::entry(ATTEMPTS), game.is_mph());
    Page { subtitle: game.title(), is_sudden, ..page }
}

pub(super) fn answer(answer: &Answer, reader: &mut Reader, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(ATTEMPTS) => return Step::Open(Screen::Attempts),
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
        Answer::Chosen(END_PRACTICE) => game.session.end_practice(),
        // The button that asks for a review closes it too.
        Answer::Chosen(CONTINUE) | Answer::Back | Answer::Go | Answer::Asked(Command::Practise) => game.close_review(),
        _ => return Step::Stay,
    }
    Step::Drive(None)
}

/// What is beside the page: the coach's, or the picture of where the time went.
pub(super) fn beside(reader: &mut Reader, game: &Game, page: Area, size: (u32, u32), top: f64) -> Vec<Quad> {
    let quads = coached::beside(reader, game, page, size, top);
    if !quads.is_empty() {
        return quads;
    }
    sketch(game).map_or(Vec::new(), |sketch| game.painter.sketch(&sketch, pages::coach::beside(page, size, top), size))
}

fn sketch(game: &Game) -> Option<Sketch> {
    let review = game.trainer()?.review()?;
    let track = game.painter.track().as_ref()?;
    let step = review.length / (POINTS - 1) as f64;
    let line: Vec<Vec3> = (0..POINTS).map(|i| track.centre(review.start + i as f64 * step).position).collect();
    Some(pages::review::sketch(review, line, game.is_mph()))
}
