//! Prints each check and counts the failures.

pub struct Report {
    checks: u32,
    failures: u32,
}

impl Report {
    pub fn new() -> Report {
        Report { checks: 0, failures: 0 }
    }

    pub fn title(&self, text: &str) {
        println!("{text}");
    }

    pub fn holds(&mut self, name: &str, is_met: bool, detail: &str) {
        self.checks += 1;
        self.failures += !is_met as u32;
        println!("  {}  {name:<44}  {detail}", if is_met { "ok  " } else { "FAIL" });
    }

    pub fn finish(&self) -> bool {
        println!("{} checks, {} failed", self.checks, self.failures);
        self.failures == 0 && self.checks > 0
    }
}
