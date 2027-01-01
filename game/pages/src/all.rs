//! What the pages of the program need that doesn't know the program.

pub mod arrange;
pub mod briefing;
pub mod coach;
pub mod first;
pub mod player;
pub mod review;
pub mod sketches;
pub mod stack;

use content::bodywork::CarShapes;
use menu::{Item, Page, Place};
use session::{Reading, Spot};
use tb_types::{Aids, CarInfo, Command};

/// Where to go from a page of this package.
pub enum Step {
    Stay,
    /// To the page before.
    Back,
    /// Stays on the page and does this.
    Do(Command),
    /// Stays there too, until this exercise is found.
    Practise(Wanted),
}

/// A piece of what a page shows, to be practised.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    /// The name of the lap, or `None` for this drive.
    pub lap: Option<String>,
    pub from: Spot,
    pub to: Spot,
}

/// Another drive, which a page shows in place of the session's. Its picture and its sound go by this, but laps, notices,
/// statistics and rumble only by the session.
pub struct Shown {
    /// Its phase says whether it moves.
    pub reading: Reading,
    /// How fast its time goes. It has a sound only at 1.
    pub speed: f64,
    pub aids: Aids,
    pub is_automatic: bool,
    /// Its car, with the first one and whenever it changes. Nothing is shown before that.
    pub car: Option<(CarInfo, CarShapes)>,
}

/// A page on the left with these items, which the others change to what they need.
pub fn side(title: &str, items: Vec<Item>) -> Page {
    Page {
        title: String::from(title),
        subtitle: String::new(),
        text: String::new(),
        tabs: Vec::new(),
        tab: 0,
        items,
        place: Place::Side,
        darkness: 0.5,
        is_sudden: false,
        back: Some(String::from("Back")),
        card: Vec::new(),
        has_sign: false,
    }
}
