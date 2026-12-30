//! The last pages of the agent's, which the player may look at again.

use super::Page;

pub const MOST_PAGES: usize = 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    /// From 1 on, and never the same twice.
    pub number: u32,
    /// The name of its plan, for the report.
    pub plan: String,
    pub page: Page,
    /// How many it takes.
    pub sheets: usize,
    pub is_read: bool,
}

/// They stay until the game closes, also on another track.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shelf {
    /// The oldest first.
    pages: Vec<Kept>,
    count: u32,
}

impl Shelf {
    /// The oldest page goes if there are too many. Gives those that go.
    pub fn put(&mut self, plan: &str, page: Page, sheets: usize) -> Vec<Kept> {
        self.count = self.count.saturating_add(1);
        self.pages.push(Kept { number: self.count, plan: String::from(plan), page, sheets, is_read: false });
        self.pages.drain(..self.pages.len().saturating_sub(MOST_PAGES)).collect()
    }

    /// The newest first.
    pub fn pages(&self) -> impl Iterator<Item = &Kept> + '_ {
        self.pages.iter().rev()
    }

    pub fn page(&self, number: u32) -> Option<&Kept> {
        self.pages.iter().find(|kept| kept.number == number)
    }

    /// The player sees this one. Gives it if that is the first time.
    pub fn read(&mut self, number: u32) -> Option<&Kept> {
        let kept = self.pages.iter_mut().find(|kept| kept.number == number && !kept.is_read)?;
        kept.is_read = true;
        Some(kept)
    }
}
