//! What is explained before it happens, one thing at a time, while the car waits. The game shows each as a page.

use super::{Controls, CORNER};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    /// Before the lap, with the car at its start and the line before it.
    Hands,
    Line,
    Colours,
    /// After it, where the car is.
    Round,
    OneCorner,
    /// With the ghost in the picture.
    Ghost,
    Catch,
}

/// What is on it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CardWords {
    pub title: String,
    pub text: String,
    /// Names with what belongs to them.
    pub facts: Vec<(&'static str, String)>,
    /// Of the button that goes on, and what happens then.
    pub button: &'static str,
    pub help: &'static str,
}

impl Card {
    /// The picture behind it is that of the start that it is about, so the car has to be there first. The others come before
    /// the car is put anywhere.
    pub fn needs_start(self) -> bool {
        !matches!(self, Card::Round | Card::OneCorner)
    }

    /// The picture has to have the ghost in it, so the car rolls up to it first.
    pub fn is_about_ghost(self) -> bool {
        matches!(self, Card::Ghost | Card::Catch)
    }

    /// `time` is that of the first lap in s, if there was one. `is_endless`: the ghosts come for as long as the player likes.
    pub fn words(self, controls: &Controls, time: Option<f64>, is_endless: bool) -> CardWords {
        let card = |title: &str, text: &str, button: &'static str, help: &'static str| CardWords {
            title: String::from(title),
            text: String::from(text),
            facts: Vec::new(),
            button,
            help,
        };
        match self {
            Card::Hands => CardWords {
                facts: vec![("Steer", controls.steer.clone()), ("Throttle", controls.throttle.clone()), ("Brake", controls.brake.clone())],
                ..card("This is how you drive", "The car shifts by itself.", "Next", "")
            },
            Card::Line => card("The line on the road", "The green dashes ahead of you show the best way round the track. Just follow them.", "Next", ""),
            Card::Colours => CardWords {
                facts: vec![
                    ("Pale green", String::from("You're fine")),
                    ("Orange", String::from("Brake now")),
                    ("Dark red", String::from("Much too fast")),
                ],
                ..card(
                    "Its colours are about your speed",
                    "Slow down, and they change.",
                    "Drive one lap",
                    "The car stands still until you press the throttle. Take your time.",
                )
            },
            Card::Round => {
                let time = time.map_or(0, |time| time.max(0.0) as u64);
                let text = format!("It took {}:{:02}. How fast doesn't matter yet: you know the way now.", time / 60, time % 60);
                card("That was your first lap", &text, "Next", "")
            }
            Card::OneCorner => card(
                "Now one corner alone",
                &format!("The {CORNER}, the slowest one here. After each try, the car goes back to before it, so you can try again."),
                "Practise it",
                "The car drives up to it by itself. It's yours when the lamps turn green.",
            ),
            Card::Ghost => card("This is a ghost", "The see-through car ahead of you. The computer drives it, and you can't hit it.", "Next", ""),
            Card::Catch => card(
                "Try to catch it",
                "It sets off just before you. Be in front at the end of the corner, and a quicker one comes.",
                "Go",
                if is_endless { "" } else { "Five tries, then you're through." },
            ),
        }
    }
}
