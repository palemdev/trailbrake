//! The attempts of the exercise that is on.

use super::side;
use crate::game::Game;
use hud::{clock, difference, Attempt, Braked};
use menu::{Id, Item, Kind, Page, Place};
use settings::Setting;
use tb_types::KMH_PER_M_S;

/// Of the first attempt in the list.
const FIRST: Id = 100;

/// The entry on other pages.
pub(super) fn entry(id: Id) -> Item {
    Item::button(id, "Attempts").with_help("The last 200, with your best time and the median.")
}

pub(super) fn page(game: &Game) -> Page {
    let is_mph = game.settings.present().choice(Setting::SpeedUnit) == 1;
    let sum = game.diary.sum();
    let mut items = Vec::new();
    for (name, ticks) in [("Best", sum.best), ("Median", sum.median)] {
        items.push(Item::fact(name, &ticks.map_or(String::from("-"), clock)));
    }
    items.push(Item::fact("Done, failed, restarted", &format!("{}, {}, {}", sum.done, sum.failed, sum.restarted)));
    let columns = ["Difference", "Braked after", "Lowest", "At the end"].map(String::from).into();
    items.push(Item::new(0, "Attempt", Kind::Heading(columns)));
    for (at, attempt) in game.diary.attempts().chain(game.diary.first()).enumerate() {
        items.push(row(FIRST + at as Id, &attempt, is_mph));
    }
    Page { subtitle: game.title(), place: Place::Wide, ..side("Attempts", items) }
}

fn row(id: Id, attempt: &Attempt, is_mph: bool) -> Item {
    let name = if attempt.number == 0 { String::from("First drive") } else { format!("{}", attempt.number) };
    let result = attempt.failure.map_or_else(|| clock(attempt.passage.ticks), String::from);
    let change = match (attempt.failure, &attempt.against) {
        (None, Some(against)) => difference(attempt.passage.ticks, against.ticks),
        _ => String::from("-"),
    };
    let braked = match attempt.passage.braked {
        Braked::Never => String::from("-"),
        Braked::AtTheStart => String::from("At the start"),
        Braked::After(metres) => format!("{metres:.0} m"),
    };
    let speed = |speed: f64| match is_mph {
        true => format!("{:.0} mph", speed * KMH_PER_M_S / 1.609344),
        false => format!("{:.0} km/h", speed * KMH_PER_M_S),
    };
    let cells = vec![change, braked, speed(attempt.passage.lowest_speed), speed(attempt.passage.last_speed)];
    Item::new(id, &format!("{name}   {result}"), Kind::Row(cells)).with_help("The difference is to the best one before it.")
}
