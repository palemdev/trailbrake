//! What to do in an exercise of the coach's, before it begins. The car waits at its start.

use exercise::Braking;
use hud::{Sketch, SketchStretch};
use math::Vec3;
use menu::{Id, Item, Page, Place};
use telling::practice::goal_text;
use training::{Briefing, Part, Trainer};

use super::coach::Reader;
use super::review::name_of;
use super::side;

pub const START: Id = 1;
/// To the coach's page and back.
pub const COACH: Id = 2;
pub const LEAVE: Id = 3;
pub const SHEET: Id = 4;

const HOW: &str = "The car drives up by itself. Three lamps count down, and then it is yours. After each attempt it waits for you again.";

pub fn page(briefing: &Briefing, reader: &Reader, trainer: Option<&Trainer>, is_mph: bool) -> Page {
    let shelf = trainer.and_then(|trainer| trainer.shelf());
    let present = reader.present(shelf).filter(|_| reader.has_room());
    // A newer one that came meanwhile begins instead.
    let start = if trainer.is_some_and(|trainer| trainer.is_replaced()) { "Go to your coach's new exercise" } else { "Start" };
    let mut items = vec![Item::button(START, start).large().with_help("Nothing begins before you press this.")];
    if present.is_some() {
        items.push(Item::button(COACH, "This piece of the track").with_help("The picture of it."));
    } else {
        items.extend(super::coach::entry(COACH, shelf));
    }
    items.push(Item::button(LEAVE, "Leave the exercise").with_help("The car goes back to the start of the track, with new tyres."));
    items.extend(present.and_then(|_| reader.turning(SHEET, shelf)));
    items.push(Item::heading("What to do"));
    items.push(Item::text(briefing.note.as_deref().unwrap_or("Drive this piece of the track, again and again.")));
    items.extend(briefing.words.as_ref().map(|words| Item::text(&format!("Your coach: {words}"))));
    if let Some(goal) = &briefing.goal {
        items.push(Item::heading("Your goal"));
        items.push(Item::text(&format!("{}.", goal_text(goal, is_mph))));
    }
    items.push(Item::heading("How it goes"));
    items.push(Item::text(HOW));
    let (at, count) = briefing.place;
    let title = if count > 1 { format!("Exercise {at} of {count}") } else { String::from("Your exercise") };
    Page { text: briefing.title.clone(), place: Place::Wide, is_sudden: true, back: None, ..side(&title, items) }
}

/// The piece from above, with its corners and where the first drive braked. `line` is along its middle.
pub fn sketch(briefing: &Briefing, line: Vec<Vec3>) -> Sketch {
    let stretch = |part: &Part| SketchStretch { name: part.name.clone(), to: part.to / briefing.length, lost: None, detail: String::new() };
    let braked = briefing.first.and_then(|first| match first.mark.keys.braking {
        Braking::At(metres) if briefing.length > 0.0 => Some(metres / briefing.length),
        _ => None,
    });
    Sketch {
        line,
        stretches: briefing.parts.iter().map(stretch).collect(),
        own: None,
        other: braked,
        own_text: String::new(),
        other_text: format!("{} braked here", name_of(briefing.them)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use telling::practice::Them;

    #[test]
    fn it_says_what_to_do_before_anything_begins() {
        let part = Part { name: String::from("Kanzel"), to: 100.0, drives: None };
        let one = Briefing {
            title: String::from("Kanzel: brake later"),
            note: Some(String::from("One hard push.")),
            goal: None,
            place: (2, 3),
            parts: vec![part],
            start: 5.0,
            length: 100.0,
            first: None,
            them: Them::Computer,
            words: None,
            has_page: false,
        };
        let shown = page(&one, &Reader::beside_briefing(None, false), None, false);
        assert!(shown.title == "Exercise 2 of 3" && shown.text == one.title && shown.items[0].id == START && shown.is_sudden && shown.back.is_none());
        assert!(shown.items.iter().any(|item| item.label == "One hard push."));
        assert!(!shown.items.iter().any(|item| item.label == "Your goal"));
        let bare = page(&Briefing { note: None, place: (1, 1), ..one.clone() }, &Reader::beside_briefing(None, false), None, false);
        assert!(bare.title == "Your exercise" && bare.items.iter().any(|item| item.label.starts_with("Drive this piece")));
        assert!(sketch(&one, Vec::new()).stretches[0].to == 1.0);
    }
}
