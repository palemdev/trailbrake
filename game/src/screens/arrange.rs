//! Where the parts of the display are, and how large each is. `pages::arrange` has the page.

use super::{plain, Step};
use crate::game::Game;
use menu::{Answer, Page, Pointing};
use pages::arrange::Arrange;
use tb_types::Event;

pub(super) fn page(arrange: &Arrange, game: &Game) -> Page {
    Page { subtitle: game.title(), ..arrange.page(&game.settings, game.painter.desk()) }
}

pub(super) fn answer(arrange: &mut Arrange, answer: &Answer, game: &mut Game) -> Step {
    if arrange.answer(answer, &mut game.settings, game.painter.desk()) { Step::Stay } else { plain(answer) }
}

pub(super) fn grabs(arrange: &mut Arrange, event: &Event, pointing: Option<Pointing>, game: &mut Game) -> bool {
    arrange.handle(event, pointing, &mut game.settings, game.painter.desk())
}
