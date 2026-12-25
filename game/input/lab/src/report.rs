//! Prints what happens, and counts the checks that fail.

use tb_types::Source;

pub struct Report {
    checks: u32,
    failed: u32,
}

impl Report {
    pub fn new() -> Report {
        Report { checks: 0, failed: 0 }
    }

    pub fn title(&mut self, text: &str) {
        println!("{text}");
    }

    pub fn line(&mut self, text: &str) {
        println!("{text}");
    }

    pub fn check(&mut self, holds: bool, text: &str) {
        self.checks += 1;
        if !holds {
            self.failed += 1;
            println!("  FAIL  {text}");
        }
    }

    /// Whether every check held.
    pub fn finish(&self) -> bool {
        println!("{} checks, {} failed", self.checks, self.failed);
        self.failed == 0
    }
}

pub fn name_of(source: Source) -> &'static str {
    match source {
        Source::Gamepad => "stick   ",
        Source::Keyboard => "keyboard",
        Source::Mouse => "mouse   ",
        Source::Wheel => "wheel   ",
    }
}
