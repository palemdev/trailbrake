//! How the race went. It opens by itself some seconds after the player's finish, and the race goes on behind it.

use super::{plain, side, Screen, Step};
use crate::game::Game;
use crate::racing::name_of;
use hud::clock;
use menu::{Answer, Id, Item, Page};
use race::{Fate, Finish};
use session::RaceNow;

const AGAIN: Id = 1;
const START_SCREEN: Id = 2;
const QUIT: Id = 3;

pub(super) fn page(game: &Game) -> Page {
    let mut items = vec![
        Item::button(AGAIN, "Race again"),
        Item::button(START_SCREEN, "Start screen"),
        Item::button(QUIT, "Quit"),
    ];
    let mut title = String::from("The race is over");
    if let Some(race) = &game.race {
        title = title_of(race);
        items.push(Item::heading("Results"));
        items.extend(rows(race).iter().map(|(name, result)| Item::fact(name, result)));
    }
    Page { subtitle: game.title(), back: None, ..side(&title, items) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(AGAIN) => super::race_again(game),
        Answer::Chosen(START_SCREEN) => Step::StartScreen,
        Answer::Chosen(QUIT) => Step::Open(Screen::Quit),
        // Nobody drives on from here.
        Answer::Back | Answer::Go => Step::Stay,
        _ => plain(answer),
    }
}

fn title_of(race: &RaceNow) -> String {
    match race.fate() {
        Fate::Finished(_) => format!("You came {}", ordinal(race.place())),
        _ => String::from("You didn't finish"),
    }
}

/// Who came where, and how much later than the winner.
fn rows(race: &RaceNow) -> Vec<(String, String)> {
    let mut winner: Option<Finish> = None;
    let mut rows = Vec::new();
    for (i, car) in race.standings().enumerate() {
        let result = match (car.fate, winner) {
            (Fate::Finished(finish), None) => {
                winner = Some(finish);
                clock(finish.ticks)
            }
            (Fate::Finished(finish), Some(first)) if finish.laps < first.laps => match first.laps - finish.laps {
                1 => String::from("1 lap behind"),
                laps => format!("{laps} laps behind"),
            },
            (Fate::Finished(finish), Some(first)) => {
                format!("+{:.3}", finish.ticks.saturating_sub(first.ticks) as f64 * tb_types::DT)
            }
            (Fate::Out, _) => String::from("Out"),
            _ => String::from("On the way"),
        };
        rows.push((format!("{}  {}", i + 1, name_of(car.number, race.player)), result));
    }
    rows
}

pub fn ordinal(place: usize) -> String {
    let ending = match (place % 10, place % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{place}{ending}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_have_the_right_endings() {
        let all: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 111].map(ordinal).into();
        assert!(all == ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "111th"]);
    }
}
