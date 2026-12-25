//! How many packets of strangers are answered.

use super::player::Rate;

/// In a second: from one household, and from all.
const MOST_OF_HOME: u32 = 50;
const MOST_OF_ALL: u32 = 5000;
/// Households share these limits by chance, since each stranger's own would need memory without end.
pub(super) const HOMES: usize = 256;

/// For one kind of packet. A single address can't use up what others need, and many made-up ones have to send a lot.
pub(super) struct Gate {
    all: Rate,
    homes: Vec<Rate>,
}

impl Gate {
    pub(super) fn new() -> Gate {
        Gate { all: Rate::new(), homes: vec![Rate::new(); HOMES] }
    }

    /// Whether one more from this household, below `HOMES`, is within the limits.
    pub(super) fn allows(&mut self, now: u64, home: usize) -> bool {
        self.homes[home % HOMES].allows(now, MOST_OF_HOME) && self.all.allows(now, MOST_OF_ALL)
    }
}
