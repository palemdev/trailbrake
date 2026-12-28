//! The test of the graphics card, and what came of it.

use super::{plain, side, Step};
use crate::game::Game;
use menu::{Answer, Id, Item, Page, Place};

const COPY: Id = 1;

pub(super) fn page(game: &Game) -> Page {
    let mut items = Vec::new();
    let mut text = String::new();
    let mut back = "Back";
    match &game.graphics_test {
        // It begins with the next frame.
        None => {}
        Some(Err(message)) => text = format!("The test isn't possible: {message}"),
        Some(Ok(test)) if !test.is_done() => {
            let (level, share) = test.progress();
            text = String::from("Please leave the computer alone until it is done.");
            items.push(Item::fact("Quality", level));
            items.push(Item::fact("Done", &format!("{:.0}%", 100.0 * share)));
            back = "Stop";
        }
        Some(Ok(test)) => {
            let report = &test.report;
            text = report.advice();
            if !report.machine.card.is_empty() {
                items.push(Item::fact("Graphics card", &report.machine.card));
            }
            for level in &report.levels {
                items.push(Item::fact(&level.name(), &level.result()));
            }
            items.push(Item::text(
                "At 1920x1080: alone on the track, and with twelve cars close together. This is the graphics card alone. The \
                 processor or the monitor can hold the game to less.",
            ));
            let label = match test.copied {
                None => "Copy the results",
                Some(true) => "Copied",
                Some(false) => "The system doesn't take the text",
            };
            let help = "For Discord. Nothing is sent by itself. It names your graphics card, driver, processor, memory, system and \
                        window size, the car, the track and the game's version.";
            items.push(Item::button(COPY, label).with_help(help));
        }
    }
    Page { subtitle: game.title(), text, place: Place::Wide, back: Some(String::from(back)), ..side("Graphics card", items) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    if let (Answer::Chosen(COPY), Some(Ok(test))) = (answer, &mut game.graphics_test) {
        test.wants_copy = true;
        return Step::Stay;
    }
    plain(answer)
}
