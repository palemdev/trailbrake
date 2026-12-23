//! Prints each check and counts the failures.

use sim::State;

pub struct Report {
    checks: u32,
    failures: u32,
    hash: u64,
}

impl Report {
    pub fn new() -> Report {
        Report { checks: 0, failures: 0, hash: 0xcbf2_9ce4_8422_2325 }
    }

    pub fn title(&self, text: &str) {
        println!("{text}");
    }

    pub fn holds(&mut self, name: &str, is_met: bool, detail: &str) {
        self.checks += 1;
        self.failures += !is_met as u32;
        println!("  {}  {name:<44}  {detail}", if is_met { "ok  " } else { "FAIL" });
    }

    /// The end of a drive.
    pub fn add(&mut self, state: &State) {
        self.hash = (self.hash ^ sim::hash(state)).wrapping_mul(0x0000_0100_0000_01b3);
    }

    pub fn tell_hash(&self, name: &str) {
        println!("        {name}: hash {:016x}", self.hash);
    }

    pub fn finish(&self) -> bool {
        println!("{} checks, {} failed", self.checks, self.failures);
        self.failures == 0 && self.checks > 0
    }
}
