//! The steering wheel. The page itself is in the package `game/wheel/desk`, and what follows from it in `game::wheel`.

use super::Step;
use crate::game::Game;
use menu::Answer;
use wheel_desk::Next;

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    match game.wheel.desk.answer(answer) {
        Next::Stay => Step::Stay,
        Next::Back => Step::Back,
        Next::Drive => Step::Drive(None),
        Next::Unlock => {
            game.wheel.unlock(&game.session);
            Step::Stay
        }
    }
}
