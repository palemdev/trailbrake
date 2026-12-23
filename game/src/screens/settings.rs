//! What the player can set.

use super::{plain, side, Screen, Step};
use crate::game::Game;
use menu::{Answer, Id, Item, Kind, Page};

const ABS: Id = 1;
const TRACTION_CONTROL: Id = 2;
const AUTOMATIC: Id = 3;
const VOLUME: Id = 4;
const CONTROLS: Id = 5;

pub(super) fn page(game: &Game) -> Page {
    let volume = Kind::Slider { value: 100.0 * game.volume(), least: 0.0, most: 100.0, step: 5.0, unit: String::from("%") };
    let items = vec![
        Item::new(ABS, "ABS", Kind::Switch(game.aids.has_abs)).with_help("Keeps braked wheels from locking."),
        Item::new(TRACTION_CONTROL, "Traction control", Kind::Switch(game.aids.has_traction_control))
            .with_help("Keeps driven wheels from spinning."),
        Item::new(AUTOMATIC, "Automatic shifting", Kind::Switch(game.is_automatic))
            .with_help("You can still shift yourself at any time."),
        Item::new(VOLUME, "Volume", volume),
        Item::button(CONTROLS, "Controls"),
    ];
    side("Settings", items)
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Switched(ABS, is_on) => game.aids.has_abs = *is_on,
        Answer::Switched(TRACTION_CONTROL, is_on) => game.aids.has_traction_control = *is_on,
        Answer::Switched(AUTOMATIC, is_on) => game.is_automatic = *is_on,
        Answer::Moved(VOLUME, percent) => game.set_volume(0.01 * percent),
        Answer::Chosen(CONTROLS) => return Step::Open(Screen::Controls),
        _ => return plain(answer),
    }
    Step::Stay
}
