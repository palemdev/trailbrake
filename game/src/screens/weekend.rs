//! The page between the parts of a race weekend: what comes next, and how the last part went.

use super::{plain, setups, side, to_start_screen, Screen, Step};
use crate::game::Game;
use crate::results::ordinal;
use ::weekend::{Part, Start};
use menu::{Answer, Id, Item, Page};
use settings::Sheet;

const QUALIFYING: Id = 1;
const RACE: Id = 2;
const SETUP: Id = 3;
const SETTINGS: Id = 4;
const END: Id = 5;
const PRACTICE: Id = 6;

/// What comes next.
pub(super) fn focus(game: &Game) -> Option<Id> {
    let weekend = game.weekend.as_ref()?;
    Some(match weekend.next() {
        Part::Practice => PRACTICE,
        Part::Qualifying => QUALIFYING,
        Part::Race => RACE,
    })
}

pub(super) fn page(is_sudden: bool, game: &Game) -> Page {
    let mut items = Vec::new();
    if let Some(weekend) = &game.weekend {
        let why_not = weekend.why_no_practice().map(String::from);
        let help = "Alone on the track, for as long as you like. You can come back until qualifying begins.";
        items.push(Item { why_not, ..Item::button(PRACTICE, "Practice").with_help(help) });
        let why_not = weekend.why_no_qualifying().map(String::from);
        let help = "Two laps, alone on the track. The better one counts, and one that you give up is gone.";
        items.push(Item { why_not, ..Item::button(QUALIFYING, "Qualifying").with_help(help) });
        let help = match weekend.start() {
            Start::AsBefore => String::from("Another race from the same grid."),
            Start::Last => String::from("You start last, without a lap in qualifying."),
            Start::Place(place) => format!("You start {}.", ordinal(place)),
        };
        let why_not = weekend.why_no_race().map(String::from);
        items.push(Item { why_not, ..Item::button(RACE, "Race").with_help(&help) });
    }
    items.push(setups::entry(SETUP, game));
    items.push(Item::button(SETTINGS, "Settings"));
    items.push(Item::button(END, "End the weekend").with_help("Back to the start screen."));
    if let Some((name, rows)) = game.weekend.as_ref().and_then(|weekend| weekend.last_part()) {
        items.push(Item::heading(name));
        items.extend(rows.iter().map(|(name, result)| Item::fact(name, result)));
    }
    if let Some(weekend) = &game.weekend {
        items.push(Item::heading("The race"));
        items.push(Item::fact("Opponents", &weekend.opponents().to_string()));
        items.push(Item::fact("Laps", &game.laps_of_weekend().to_string()));
    }
    Page { subtitle: game.title(), darkness: 0.0, is_sudden, back: Some(String::from("End the weekend")), ..side("Race weekend", items) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(PRACTICE) => {
            game.begin_practice();
            Step::Drive(None)
        }
        Answer::Chosen(QUALIFYING) => {
            game.begin_qualifying();
            Step::Drive(None)
        }
        Answer::Chosen(RACE) => if game.prepare_race() { Step::Drive(None) } else { Step::Stay },
        Answer::Chosen(SETUP) => {
            game.open_setups();
            Step::Open(Screen::Setups { is_driving: false })
        }
        Answer::Chosen(SETTINGS) => Step::Open(Screen::Settings(Sheet::new())),
        Answer::Chosen(END) | Answer::Back => to_start_screen(game),
        // There is nothing to drive on with.
        Answer::Go => Step::Stay,
        _ => plain(answer),
    }
}
