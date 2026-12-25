//! The start screen, with the car on the track behind it.

use super::sample::Sample;
use super::{controls, laps, plain, setups, side, Screen, Step};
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
const MULTIPLAYER: Id = 8;

pub(super) fn page(game: &Game) -> Page {
    let mut items = vec![Item::button(DRIVE, "Drive")];
    if game.options.track.is_some() {
        items.push(Item::button(RACE, "Race").with_help("Against up to 11 opponents."));
        items.push(Item::button(MULTIPLAYER, "Multiplayer").with_help("With others, on a server that anybody can run."));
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
        Answer::Chosen(RACE) => Step::Open(Screen::Race),
        Answer::Chosen(MULTIPLAYER) => Step::Open(Screen::Multiplayer),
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
