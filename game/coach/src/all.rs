//! What the game and the player's AI agent write for each other, in the folder `practice` of the player's files.
//!
//! The agent's program writes plans with exercises or a page, and the game writes what became of each, and what it is doing now.
//! Both use this package, so they can't disagree about the form. It drives no car: whether a car can do
//! what a plan says is for the game to find out. `Folder` is the game's side of the files, and asks the store for them.
//!
//! A plan may come from any program, so any text is taken without panicking, and refused with a reason that an agent can
//! work with. `docs/PRACTICE-AGENT.md` has the reasons.

mod corners;
mod course;
mod folder;
mod now;
pub mod page;
mod plan;
mod shelf;
mod report;
#[cfg(test)]
mod tests;

pub use corners::{corners_of, corners_within, Corner, Within};
pub use course::{Course, Miss, Standing, Step};
pub use folder::Folder;
pub use now::Now;
pub use plan::{Exercise, Goal, Plan, Range, Start, Then, Tyres, MOST_EXERCISES, MOST_STARTS};
pub use page::Page;
pub use shelf::{Kept, Shelf, MOST_PAGES};
pub use report::{Attempt, First, Part, Report, Review, State, Verdict, MOST_ATTEMPTS, MOST_FIRSTS};

use store::Kind;
use tb_text::TextError;

pub const FOLDER: &str = "practice";
/// Written by the agent's program, under a name of its own.
pub const PLAN: Kind = Kind { ending: ".exercise", most_bytes: 131_072 };
/// Written by the game, under the name of the plan.
pub const REPORT: Kind = Kind { ending: ".result", most_bytes: 1_048_576 };
/// How one attempt was driven, as `trace` writes it. Written by the game, under a name from `name_of_path` or
/// `name_of_first`.
pub const PATH: Kind = Kind { ending: ".attempt", most_bytes: 4_194_304 };
/// So many of the last attempts have one, and so many first drives, and only of the newest plans.
pub const MOST_PATHS: u32 = 20;
pub const MOST_PLANS_WITH_PATHS: usize = 10;
/// Written by the game, as `NOW_NAME`.
pub const NOW: Kind = Kind { ending: ".txt", most_bytes: 4096 };
pub const NOW_NAME: &str = "practice/game";
/// What has more lines isn't read. A set of 20 exercises with all that they may have needs 900, and a result with all its
/// attempts and starts 4800.
const MOST_LINES: usize = 5000;
/// Of plans, and of what the game is doing. A plan for a later one is refused.
pub const VERSION: f64 = 1.0;

pub fn name_of_path(plan: &str, attempt: u32) -> String {
    format!("{plan}-{attempt}")
}

/// Of the first drive from the start of this number.
pub fn name_of_first(plan: &str, first: u32) -> String {
    format!("{plan}-s{first}")
}

/// The game reads these files between two frames, and the parser compares each section with all others. So a file that
/// somebody has filled with thousands of them would hold the game up.
fn checked(text: &str) -> Result<&str, TextError> {
    if text.lines().nth(MOST_LINES).is_some() {
        return Err(TextError { line: 0, message: format!("the file has more than {MOST_LINES} lines") });
    }
    Ok(text)
}
