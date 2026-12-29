//! The page from which a race begins, where one sets what it is like.

use super::{plain, side, Step};
use crate::game::Game;
use ::settings::{change, race_items};
use menu::{Answer, Id, Item, Page};

/// The settings have the ids up to 99.
const START: Id = 100;
const WATCH: Id = 101;
const WEEKEND: Id = 102;

pub(super) fn page(game: &Game) -> Page {
    let weekend = "Practice for as long as you like, then two laps of qualifying, which decide where you start in the race.";
    let mut items = vec![Item::button(START, "Start the race").large(), Item::button(WEEKEND, "Start a race weekend").large().with_help(weekend)];
    items.extend(race_items(&game.settings));
    let help = "The computer's drivers alone, with one more in your place. You choose the car and the camera.";
    let why_not = if game.has_rivals_car() { None } else { Some(String::from("The computer's drivers haven't practised with this car.")) };
    items.push(Item { why_not, ..Item::button(WATCH, "Watch a race").quiet().with_help(help) });
    items.push(Item::text("Laps in a race count neither as best laps nor for the ghost, since others may tow you."));
    Page { subtitle: game.title(), darkness: 0.0, back: Some(String::from("Back")), ..side("Race", items) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(START) => if game.prepare_race() { Step::Drive(None) } else { Step::Stay },
        Answer::Chosen(WEEKEND) => if game.begin_weekend() { Step::Weekend } else { Step::Stay },
        Answer::Chosen(WATCH) => if game.prepare_show() { Step::Drive(None) } else { Step::Stay },
        answer if change(answer, &mut game.settings) => Step::Stay,
        _ => plain(answer),
    }
}
