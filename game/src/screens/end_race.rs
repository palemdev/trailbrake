//! The question before a race ends that is still being driven.

use super::{side, Step};
use crate::game::Game;
use menu::{Answer, Id, Item, Page, Place};

const STAY: Id = 1;
const END: Id = 2;

/// What comes after the race.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Race,
    StartScreen,
}

pub(super) fn page(next: Next) -> Page {
    let (title, end) = match next {
        Next::Race => ("Start another race?", "Start again"),
        Next::StartScreen => ("Leave the race?", "Leave"),
    };
    Page {
        text: String::from("This one ends without a result."),
        place: Place::Centre,
        is_sudden: true,
        back: Some(String::from("Stay")),
        ..side(title, vec![Item::button(STAY, "Stay"), Item::button(END, end)])
    }
}

pub(super) fn answer(next: Next, answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(END) => match next {
            Next::Race => super::race_again(game),
            Next::StartScreen => Step::StartScreen,
        },
        Answer::Chosen(STAY) | Answer::Back => Step::Back,
        _ => Step::Stay,
    }
}
