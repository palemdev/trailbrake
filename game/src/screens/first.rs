//! The pages of a new player's first drive. `pages::first` has what they say.

use super::{plain, to_start_screen, Screen, Step};
use crate::game::Game;
use menu::{Answer, Item, Page};
use pages::first::{self, Standing};
use settings::Sheet;
use tb_types::Command;

/// The page before it.
pub struct First {
    /// The player has chosen it, and gets there once the start is made.
    is_coming: bool,
}

impl First {
    pub(super) fn new() -> First {
        First { is_coming: false }
    }

    /// The first start is made while the player reads.
    pub(super) fn pass(&mut self, game: &mut Game) -> Step {
        if game.prepare_first(self.is_coming) && self.is_coming {
            game.begin_first();
            return Step::Drive(None);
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
    let is_needed = |item: &Item| matches!(item.label.as_str(), "Controls" | "Steer" | "Throttle" | "Brake" | "Pause");
    super::pause::controls(game).into_iter().filter(is_needed).collect()
}

pub(super) fn pause(is_sudden: bool, game: &Game) -> Page {
    Page { subtitle: game.title(), ..first::paused(is_sudden, game.next_part(), controls(game)) }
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
        Answer::Chosen(first::SETTINGS) => Step::Open(Screen::Settings(Sheet::new())),
        Answer::Chosen(first::START_SCREEN) => to_start_screen(game),
        _ => plain(answer),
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
