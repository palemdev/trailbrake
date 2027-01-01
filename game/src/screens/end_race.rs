//! The question before something ends that is still being driven: a race, a lap of qualifying, or a race weekend.

use super::{side, Step};
use crate::game::Game;
use menu::{Answer, Id, Item, Page, Place};
use tb_types::Command;

const STAY: Id = 1;
const END: Id = 2;

/// What comes after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Another race, from the grid.
    Race,
    StartScreen,
    /// The page of the weekend, from a race.
    Weekend,
    /// The same, from qualifying.
    Qualifying,
    /// The start of the track, in qualifying.
    Lap,
}

pub(super) fn page(next: Next, game: &Game) -> Page {
    let (laps_left, is_on_a_lap) = game.weekend.as_ref().map_or((0, false), |weekend| (weekend.laps_left(), weekend.is_on_a_lap()));
    let (title, text, end) = match next {
        Next::Race => ("Start another race?", "This one ends without a result.", "Start again"),
        Next::StartScreen if game.is_weekend_on() => {
            ("End the race weekend?", "Only its recordings and your best laps are kept.", "End the weekend")
        }
        Next::StartScreen => ("Leave the race?", "This one ends without a result.", "Leave"),
        Next::Weekend => ("End the race?", "It ends without a result.", "End the race"),
        Next::Lap if laps_left == 0 => ("Start again?", "This lap is used up then, and it was your last one.", "Start again"),
        Next::Lap => ("Start again?", "This lap is used up then. You have one more after it.", "Start again"),
        Next::Qualifying => {
            let text = match (laps_left, is_on_a_lap) {
                (0, _) => "The lap that you are on won't count.",
                (_, true) => "The lap that you are on won't count, and nobody comes back for the other one.",
                (1, false) => "You still have one lap. Nobody comes back into qualifying.",
                (_, false) => "You still have both laps. Nobody comes back into qualifying.",
            };
            ("End qualifying?", text, "End qualifying")
        }
    };
    Page {
        text: String::from(text),
        place: Place::Centre,
        is_sudden: true,
        back: Some(String::from("Stay")),
        ..side(title, vec![Item::button(STAY, "Stay").large(), Item::button(END, end)])
    }
}

pub(super) fn answer(next: Next, answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(END) => match next {
            Next::Race => super::race_again(game),
            Next::StartScreen => Step::StartScreen,
            Next::Weekend | Next::Qualifying => Step::Weekend,
            Next::Lap => Step::Drive(Some(Command::Reset)),
        },
        Answer::Chosen(STAY) | Answer::Back => Step::Back,
        _ => Step::Stay,
    }
}
