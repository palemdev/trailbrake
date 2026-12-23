//! When a tick is due, and where between two ticks the picture is. All times are in microseconds since the session
//! began. Nothing here reads a clock, so that the tests can make up the time.

/// Between two ticks.
pub(super) const TICK: u64 = 1000;
/// A thread that is further behind than this many ticks gives them up.
const MOST_DEBT: u64 = 20;
/// How late the thread wakes as a rule. Linux may let a sleep run over by 50 us, and waking takes a few more.
pub(super) const WAKING: u64 = 60;

/// The ticks' schedule. It doesn't drift, since a tick that comes late doesn't move the ones after it.
pub(super) struct Clock {
    due: u64,
    pub(super) dropped: u64,
}

impl Clock {
    pub(super) fn new(now: u64) -> Clock {
        Clock { due: now + TICK, dropped: 0 }
    }

    /// Forgets what was due, and waits a full tick from now.
    pub(super) fn restart(&mut self, now: u64) {
        self.due = now + TICK;
    }

    /// When the next tick is due. It may be in the past.
    pub(super) fn due(&self) -> u64 {
        self.due
    }

    /// Takes the next tick if it is due, and gives the time that it was due at.
    pub(super) fn take(&mut self, now: u64) -> Option<u64> {
        if now < self.due {
            return None;
        }
        let behind = (now - self.due) / TICK;
        if behind > MOST_DEBT {
            self.dropped += behind;
            self.due += behind * TICK;
        }
        let at = self.due;
        self.due += TICK;
        Some(at)
    }
}

/// How far the picture is from the tick before the latest to the latest, which was due at `latest_at`.
///
/// The picture shows the world one tick and `WAKING` late. A tick that comes `WAKING` after it was due is then
/// published just when the picture has reached the tick before it, so the picture never has to wait or jump. One that
/// comes earlier or later than that puts the picture off by the difference, and only until the tick is there.
pub(super) fn share(now: u64, latest_at: u64) -> f64 {
    let since = now.saturating_sub(latest_at + WAKING);
    since.min(TICK) as f64 / TICK as f64
}
