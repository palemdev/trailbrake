//! The start screen, with the car on the track behind it.

use super::sample::Sample;
use super::{controls, laps, plain, race_again, setups, side, Screen, Step};
use crate::game::Game;
use menu::{Answer, Id, Item, Page};
use settings::Sheet;

const DRIVE: Id = 1;
const SAMPLE: Id = 2;
const SETTINGS: Id = 3;
const QUIT: Id = 4;
const SETUP: Id = 5;
const LAPS: Id = 6;
const RACE: Id = 7;

pub(super) fn page(game: &Game) -> Page {
    let mut items = vec![Item::button(DRIVE, "Drive")];
    if let Some(race) = &game.options.race {
        let count = |number: usize, what: &str| format!("{number} {what}{}", if number == 1 { "" } else { "s" });
        let help = format!("{} against {}.", count(race.laps as usize, "lap"), count(race.opponents, "opponent"));
        items.insert(0, Item::button(RACE, "Race").with_help(&help));
    }
    if game.options.has_sample_page {
        items.push(Item::button(SAMPLE, "Another drive"));
    }
    if game.laps.has_track() {
        items.push(laps::entry(LAPS));
    }
    items.push(setups::entry(SETUP, game));
    items.push(Item::button(SETTINGS, "Settings"));
    items.push(Item::button(QUIT, "Quit"));
    items.extend(controls::in_brief(game.device, &game.names));
    Page {
        subtitle: game.title(),
        darkness: 0.0,
        back: Some(String::from("Quit")),
        ..side("Trailbrake", items)
    }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(DRIVE) => Step::Drive(None),
        Answer::Chosen(RACE) => race_again(game),
        Answer::Chosen(SAMPLE) => Step::Open(Screen::Sample(Sample::new(game))),
        Answer::Chosen(SETUP) => {
            game.open_setups();
            Step::Open(Screen::Setups { is_driving: false })
        }
        Answer::Chosen(LAPS) => Step::Open(Screen::Laps),
        Answer::Chosen(SETTINGS) => Step::Open(Screen::Settings(Sheet::new())),
        Answer::Chosen(QUIT) => Step::Quit,
        Answer::Back => Step::Open(Screen::Quit),
        _ => plain(answer),
    }
}
