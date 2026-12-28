//! The measures of three monitors. The world stays in sight beside the page, from the cockpit, so one sees what each does.

use super::{plain, side, Step};
use crate::game::Game;
use crate::monitors::measured;
use ::settings::{change, monitor_items};
use menu::{Answer, Item, Page};

pub(super) fn page(game: &Game) -> Page {
    let mut items = monitor_items(&game.settings);
    items.push(Item::text(
        "This is for three equal, flat monitors at the same height, whose frames touch, with you in front of the middle one.",
    ));
    items.push(Item::text("Switch off the frame correction of Surround or Eyefinity, or else the frames count twice."));
    let monitors = measured(game.settings.present());
    let (wanted, shown) = (monitors.angle.to_degrees(), monitors.shown_angle().to_degrees());
    let mut texts = Vec::new();
    if shown < wanted - 0.5 {
        texts.push(format!("The outer pictures are only turned by {shown:.0} degrees, since no car is made to be seen from further round."));
    }
    if monitors.is_too_near() {
        texts.push(String::from("Closer than 0.4 times the width, or with less view, the picture stays the same."));
    }
    Page { subtitle: game.title(), text: texts.join(" "), darkness: 0.0, ..side("Monitors", items) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    if change(answer, &mut game.settings) { Step::Stay } else { plain(answer) }
}
