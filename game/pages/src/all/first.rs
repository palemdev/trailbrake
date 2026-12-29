//! The three pages of a new player's first drive: before it, in its pause, and at its end.

use super::side;
use menu::{Id, Item, Page};

pub const GO: Id = 1;
pub const KNOW: Id = 2;
pub const CONTINUE: Id = 3;
pub const AGAIN: Id = 4;
pub const SKIP: Id = 5;
pub const END: Id = 6;
pub const SETTINGS: Id = 7;
pub const START_SCREEN: Id = 8;
pub const LAP: Id = 9;
pub const GHOSTS: Id = 10;
pub const NEXT: Id = 11;

/// How far the player is with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// The game has opened the page by itself.
    New,
    /// They stopped halfway.
    Begun,
    /// They, or somebody else here, know it already.
    Known,
}

/// `controls` are for the card, and `is_coming` as long as the player waits for the start.
pub fn before(standing: Standing, is_coming: bool, controls: Vec<Item>) -> Page {
    let go = match (is_coming, standing) {
        (true, _) => "In a moment",
        (false, Standing::Begun) => "Go on",
        (false, _) => "Let's go",
    };
    let mut items = vec![Item::button(GO, go).large().with_help("In the roadster on the Falkenbruchring, in the dry. About six minutes.")];
    if standing != Standing::Known {
        items.push(Item::button(KNOW, "I know my way").with_help("Straight to the start screen. You find this again in the settings, under Driving."));
    }
    let text = "One lap to get to know the car, then one corner to get quicker. It explains everything on the way.";
    items.insert(0, Item::text(text));
    let back = if standing == Standing::New { "I know my way" } else { "Back" };
    Page { darkness: 0.0, back: Some(String::from(back)), card: controls, has_sign: standing == Standing::New, ..side("Your first drive", items) }
}

/// One thing, explained before it happens, with the picture that it is about.
pub fn card(title: &str, text: &str, facts: Vec<(&str, String)>, (button, help): (&str, &str)) -> Page {
    let mut items = vec![Item::text(text)];
    items.extend(facts.iter().map(|(label, value)| Item::fact(label, value)));
    items.push(Item::button(NEXT, button).large().with_help(help));
    Page { darkness: 0.0, back: None, ..side(title, items) }
}

/// `again` is what the second button does, with its help, and `next` what comes after the present part.
pub fn paused(is_sudden: bool, (again, help): (&str, &str), next: &str, controls: Vec<Item>) -> Page {
    let items = vec![
        Item::button(CONTINUE, "Continue").large(),
        Item::button(AGAIN, again).with_help(help),
        Item::button(SKIP, "Skip this part").with_help(next),
        Item::button(END, "End the first drive").with_help("You drive on alone, for as long as you like."),
        Item::button(SETTINGS, "Settings"),
        Item::button(START_SCREEN, "Start screen").with_help("You can go on with your first drive from there.").quiet(),
    ];
    Page { is_sudden, back: Some(String::from("Continue")), card: controls, ..side("Paused", items) }
}

/// `summary` says what the player has reached.
pub fn over(summary: &str) -> Page {
    let items = vec![
        Item::text(summary),
        Item::button(LAP, "Drive a whole lap").large().with_help("Alone on the track, for as long as you like."),
        Item::button(GHOSTS, "Once more against the ghost").with_help("The same corner, for as long as you like."),
        Item::button(START_SCREEN, "Start screen").with_help("For a race, other cars and tracks, and the settings.").quiet(),
    ];
    Page { back: Some(String::from("Once more")), ..side("That was your first drive", items) }
}
