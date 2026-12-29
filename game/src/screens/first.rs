//! The pages of a new player's first drive. `pages::first` has what they say.

use super::{pause, plain, to_start_screen, Screen, Step};
use crate::game::{FirstStart, Game};
use firstdrive::CardWords;
use menu::{Answer, Item, Page};
use pages::first::{self, Standing};
use settings::Sheet;
use tb_types::Command;

/// The page before it.
pub struct First {
    /// The player has chosen it, and gets there once the start is made.
    is_coming: bool,
    /// The right car and track were chosen for it. If they don't come, that isn't tried without end.
    has_chosen: bool,
}

impl First {
    pub(super) fn new() -> First {
        First { is_coming: false, has_chosen: false }
    }

    /// The first start is made while the player reads.
    pub(super) fn pass(&mut self, game: &mut Game) -> Step {
        match game.prepare_first() {
            FirstStart::Ready if self.is_coming => {
                game.begin_first();
                return Step::Drive(None);
            }
            FirstStart::Elsewhere if self.has_chosen => *self = First::new(),
            FirstStart::Elsewhere if self.is_coming => {
                self.has_chosen = true;
                game.choose_first();
            }
            _ => {}
        }
        Step::Stay
    }

    pub(super) fn page(&self, game: &Game) -> Page {
        Page { subtitle: game.title(), ..first::before(game.first_standing(), self.is_coming, controls(game)) }
    }

    pub(super) fn answer(&mut self, answer: &Answer, game: &mut Game) -> Step {
        match answer {
            Answer::Chosen(first::GO) | Answer::Go => {
                self.is_coming = true;
                Step::Stay
            }
            Answer::Chosen(first::KNOW) => {
                game.dismiss_first();
                Step::Back
            }
            Answer::Back => {
                if game.first_standing() == Standing::New { game.dismiss_first() } else { game.forget_first() }
                Step::Back
            }
            _ => Step::Stay,
        }
    }
}

/// Only what these corners need. The car shifts by itself.
fn controls(game: &Game) -> Vec<Item> {
    let is_needed = |item: &Item| matches!(item.label.as_str(), "Controls" | "Steer" | "Throttle" | "Brake" | "Back on the track" | "Pause");
    pause::controls(game).into_iter().filter(is_needed).collect()
}

pub(super) fn paused(is_sudden: bool, game: &Game) -> Page {
    let again = if game.is_on_first_lap() {
        ("Begin the lap again", "The car goes back to where it began.")
    } else {
        ("Next attempt", "The car goes back to before the corner at once.")
    };
    let mut page = Page { subtitle: game.title(), ..first::paused(is_sudden, again, game.next_part(), controls(game)) };
    pause::add_force(&mut page.items, game);
    page
}

pub(super) fn answer_pause(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(first::CONTINUE) => Step::Drive(None),
        Answer::Chosen(first::AGAIN) => Step::Drive(Some(Command::Reset)),
        Answer::Chosen(first::SKIP) => {
            game.skip_part();
            if game.is_first_over() { Step::Open(Screen::FirstOver) } else { Step::Drive(None) }
        }
        Answer::Chosen(first::END) => {
            game.end_first();
            Step::Drive(None)
        }
        Answer::Chosen(pause::FORCE) => pause::answer(answer, game),
        Answer::Chosen(first::SETTINGS) => Step::Open(Screen::Settings(Sheet::new())),
        Answer::Chosen(first::START_SCREEN) => to_start_screen(game),
        _ => plain(answer),
    }
}

/// What is explained now. It has no way back, since what comes next needs it.
pub(super) fn card(game: &Game) -> Page {
    let CardWords { title, text, facts, button, help } = game.first_card().unwrap_or_default();
    Page { subtitle: game.title(), ..first::card(&title, &text, facts, (button, help)) }
}

pub(super) fn answer_card(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(first::NEXT) | Answer::Go if !game.read_first_card() => Step::Drive(None),
        _ => Step::Stay,
    }
}

pub(super) fn over(game: &Game) -> Page {
    Page { subtitle: game.title(), ..first::over(&game.first_summary()) }
}

pub(super) fn answer_over(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(first::LAP) => {
            game.end_first();
            Step::Drive(None)
        }
        Answer::Chosen(first::START_SCREEN) => to_start_screen(game),
        Answer::Chosen(first::GHOSTS) | Answer::Back | Answer::Go => {
            game.go_on_with_ghosts();
            Step::Drive(None)
        }
        _ => Step::Stay,
    }
}
