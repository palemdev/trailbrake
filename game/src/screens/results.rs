//! How the race went. It opens by itself some seconds after the player's finish, and the race goes on behind it.

use super::{plain, side, Screen, Step};
use crate::game::Game;
use crate::results::{is_own, rows, title_of};
use menu::{Answer, Id, Item, Page};

const AGAIN: Id = 1;
const START_SCREEN: Id = 2;
const QUIT: Id = 3;
const WEEKEND: Id = 4;

pub(super) fn page(game: &Game) -> Page {
    let mut items = vec![
        Item::button(AGAIN, if game.is_show() { "Watch another race" } else { "Race again" }).large(),
        Item::button(START_SCREEN, "Start screen").quiet(),
        Item::button(QUIT, "Quit").quiet(),
    ];
    if game.weekend.is_some() {
        items.insert(1, Item::button(WEEKEND, "Back to the weekend"));
    }
    let mut title = String::from("The race is over");
    if let Some(race) = &game.race {
        title = title_of(race);
        items.push(Item::heading("Results"));
        if race.can_be_passed {
            items.push(Item::text("Your place can still change."));
        }
        items.extend(rows(race).iter().map(|(name, result)| Item::fact(name, result).own(is_own(name))));
    }
    Page { subtitle: game.title(), back: None, ..side(&title, items) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(AGAIN) => super::race_again(game),
        Answer::Chosen(WEEKEND) => Step::Weekend,
        Answer::Chosen(START_SCREEN) => Step::StartScreen,
        Answer::Chosen(QUIT) => Step::Open(Screen::Quit),
        // Nobody drives on from here.
        Answer::Back | Answer::Go => Step::Stay,
        _ => plain(answer),
    }
}
