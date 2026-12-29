//! The pages that are open, each above the one that it was opened from, and whether the car waits for them.
//!
//! It is in one of these states:
//!
//! - No page is open, and the car drives.
//! - A page is open, and the car waits.
//! - The results of a race are open, and the race goes on behind them, so that the others can finish.
//! - The results are open, and the race waits, since the player paused it or can't see it. It goes on once they are back.
//!
//! Opening any page ends the waiting. Another track does too, and lets the results open again.

use menu::{Entrance, Id, Menu};
use race::Phase;
use session::RaceNow;
use tb_types::Event;

/// A page, as far as the stack has to know it.
pub trait Stacked {
    /// Whether it is the results of a race.
    fn is_results(&self) -> bool;
}

struct Open<S> {
    page: S,
    /// Where the focus was when another page opened above it.
    focus: Option<Id>,
}

pub struct Stack<S> {
    pub menu: Menu,
    open: Vec<Open<S>>,
    /// The results of the present race have been open.
    has_seen_results: bool,
    /// The race waits although the results are open.
    is_waiting: bool,
}

impl<S: Stacked> Stack<S> {
    pub fn new(menu: Menu) -> Stack<S> {
        Stack { menu, open: Vec::new(), has_seen_results: false, is_waiting: false }
    }

    pub fn is_open(&self) -> bool {
        !self.open.is_empty()
    }

    /// The page that the player sees.
    pub fn top(&self) -> Option<&S> {
        self.open.last().map(|open| &open.page)
    }

    pub fn top_mut(&mut self) -> Option<&mut S> {
        self.open.last_mut().map(|open| &mut open.page)
    }

    /// The one below all others.
    pub fn first(&self) -> Option<&S> {
        self.open.first().map(|open| &open.page)
    }

    pub fn first_mut(&mut self) -> Option<&mut S> {
        self.open.first_mut().map(|open| &mut open.page)
    }

    /// Whether any open page is one of these.
    pub fn has(&self, is_one: impl Fn(&S) -> bool) -> bool {
        self.open.iter().any(|open| is_one(&open.page))
    }

    /// The car waits then.
    pub fn holds_the_car(&self) -> bool {
        self.top().is_some_and(|page| self.is_waiting || !page.is_results())
    }

    pub fn has_results(&self) -> bool {
        self.top().is_some_and(|page| page.is_results())
    }

    pub fn open(&mut self, page: S) {
        let mut entrance = Entrance::First;
        if let Some(below) = self.open.last_mut() {
            below.focus = self.menu.focus();
            entrance = Entrance::Deeper;
        }
        self.open.push(Open { page, focus: None });
        self.is_waiting = false;
        self.menu.open(None);
        self.menu.enter(entrance);
    }

    /// Back to the page before, or to the car from the first one.
    pub fn close(&mut self) {
        self.open.pop();
        self.menu.open(self.open.last().and_then(|open| open.focus));
        self.menu.enter(Entrance::Back);
    }

    /// Closes all but the first one.
    pub fn close_to_first(&mut self) {
        self.open.truncate(1);
        self.menu.open(self.open.first().and_then(|open| open.focus));
        self.menu.enter(Entrance::Back);
    }

    pub fn clear(&mut self) {
        self.open.clear();
    }

    /// Opens the results of a race once, with `results` as their page.
    pub fn notice_results(&mut self, race: Option<&RaceNow>, results: S) {
        let are_open = race.is_some_and(|race| race.are_results_open || race.phase == Phase::Ended);
        if are_open && !self.has_seen_results {
            self.clear();
            self.open(results);
        }
        self.has_seen_results = are_open;
    }

    /// The race waits behind its results.
    pub fn wait(&mut self) {
        self.is_waiting = true;
    }

    pub fn is_waiting(&self) -> bool {
        self.is_waiting
    }

    /// Behind its results, a race that waited goes on once the player is back. That is also so if they press the key for
    /// a pause again, so `has_waited` is from before the event.
    pub fn wake(&mut self, event: &Event, has_waited: bool) {
        let is_back = matches!(
            event,
            Event::Focus(true)
                | Event::Minimised(false)
                | Event::Key { down: true, .. }
                | Event::MouseButton { down: true, .. }
                | Event::PadButton { down: true, .. }
                | Event::WheelButton { down: true, .. }
        );
        if has_waited && is_back {
            self.is_waiting = false;
        }
    }

    /// Another track takes the place of the present one, and with it goes its race. The pages stay.
    pub fn forget_race(&mut self) {
        (self.has_seen_results, self.is_waiting) = (false, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use menu::Device;
    use tb_types::PadId;

    enum Page {
        Start,
        Results,
    }

    impl Stacked for Page {
        fn is_results(&self) -> bool {
            matches!(self, Page::Results)
        }
    }

    fn pages() -> Stack<Page> {
        Stack::new(Menu::new(tb_types::WHITE, Device::Keyboard))
    }

    fn race(phase: Phase) -> RaceNow {
        RaceNow::new(phase, 0, 3, 0, &[])
    }

    /// Also those of the next race, but each only once, so that they stay closed.
    #[test]
    fn the_results_of_each_race_open_once() {
        let mut pages = pages();
        for _ in 0..2 {
            pages.notice_results(Some(&race(Phase::Racing)), Page::Results);
            assert!(!pages.is_open());
            pages.notice_results(Some(&race(Phase::Ended)), Page::Results);
            assert!(pages.has_results());
            pages.clear();
            pages.notice_results(Some(&race(Phase::Ended)), Page::Results);
            assert!(!pages.is_open());
        }
        pages.notice_results(None, Page::Results);
        assert!(!pages.is_open());
    }

    #[test]
    fn the_race_goes_on_behind_its_results_unless_the_player_pauses() {
        let mut pages = pages();
        pages.open(Page::Start);
        assert!(pages.holds_the_car());
        pages.clear();
        assert!(!pages.holds_the_car());
        pages.open(Page::Results);
        assert!(!pages.holds_the_car());
        pages.wait();
        assert!(pages.holds_the_car());
        // What made it wait doesn't wake it, nor does a key that is let go or a mouse that moves.
        pages.wake(&Event::Key { scancode: 19, down: true }, false);
        pages.wake(&Event::Focus(false), true);
        pages.wake(&Event::Key { scancode: 19, down: false }, true);
        pages.wake(&Event::MouseMove { x: 1.0, y: 0.0, at: [0, 0] }, true);
        assert!(pages.holds_the_car());
        pages.wake(&Event::Focus(true), true);
        assert!(!pages.holds_the_car());
        // Another page forgets it.
        pages.wait();
        pages.open(Page::Results);
        assert!(!pages.holds_the_car());
    }

    #[test]
    fn the_focus_is_where_it_was_when_a_page_closes() {
        let mut pages = pages();
        pages.open(Page::Start);
        for close in [Stack::close, Stack::close_to_first] {
            pages.menu.open(Some(7));
            pages.open(Page::Results);
            assert!(pages.menu.focus() != Some(7) && matches!(pages.first(), Some(Page::Start)));
            close(&mut pages);
            assert!(matches!(pages.top(), Some(Page::Start)) && pages.menu.focus() == Some(7));
        }
        pages.close();
        assert!(!pages.is_open());
    }

    /// Some seconds after the player's finish, while others still race.
    #[test]
    fn whatever_the_player_presses_wakes_the_race() {
        let mut pages = pages();
        let mut now = race(Phase::Racing);
        now.are_results_open = true;
        pages.notice_results(Some(&now), Page::Results);
        assert!(pages.has_results());
        let back = [
            Event::Key { scancode: 19, down: true },
            Event::MouseButton { button: 1, down: true, at: [0, 0] },
            Event::PadButton { pad: PadId(1), button: 0, down: true },
            Event::WheelButton { wheel: tb_types::WheelId(1), button: 0, down: true },
            Event::Minimised(false),
            Event::Focus(true),
        ];
        for event in &back {
            pages.wait();
            pages.wake(event, true);
            assert!(!pages.holds_the_car());
        }
    }

    #[test]
    fn another_track_forgets_the_race_and_keeps_the_pages() {
        let mut pages = pages();
        pages.open(Page::Start);
        pages.notice_results(Some(&race(Phase::Ended)), Page::Results);
        pages.wait();
        pages.forget_race();
        assert!(pages.has_results() && !pages.holds_the_car() && !pages.has(|page| matches!(page, Page::Start)));
        pages.clear();
        pages.notice_results(Some(&race(Phase::Ended)), Page::Results);
        assert!(pages.has_results());
    }
}
