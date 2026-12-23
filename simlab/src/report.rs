//! Prints each check with what was expected and what was measured, and counts the failures.

pub struct Report {
    checks: u32,
    failures: u32,
}

impl Report {
    pub fn new() -> Report {
        Report { checks: 0, failures: 0 }
    }

    pub fn title(&self, name: &str) {
        println!("{name}");
    }

    /// A line that checks nothing.
    pub fn note(&self, text: &str) {
        println!("        {text}");
    }

    pub fn holds(&mut self, name: &str, is_met: bool, detail: &str) {
        self.checks += 1;
        if !is_met {
            self.failures += 1;
        }
        let verdict = if is_met { "ok  " } else { "FAIL" };
        println!("  {verdict}  {name:<36}  {detail}");
    }

    /// The comparisons are false for a NaN, so that fails.
    pub fn near(&mut self, name: &str, measured: f64, expected: f64, tolerance: f64, unit: &str) {
        let is_met = (measured - expected).abs() <= tolerance;
        let (got, wanted, slack) = (shown(measured), shown(expected), shown(tolerance));
        self.holds(name, is_met, &format!("{got} {unit}, expected {wanted} +- {slack} {unit}"));
    }

    pub fn within_percent(&mut self, name: &str, measured: f64, expected: f64, percent: f64, unit: &str) {
        let is_met = (measured - expected).abs() <= expected.abs() * percent / 100.0;
        let off = if expected == 0.0 { 0.0 } else { (measured / expected - 1.0) * 100.0 };
        let (got, wanted) = (shown(measured), shown(expected));
        self.holds(name, is_met, &format!("{got} {unit}, expected {wanted} {unit} +- {percent}% (off by {off:.2}%)"));
    }

    pub fn count(&mut self, name: &str, measured: u64, expected: u64) {
        self.holds(name, measured == expected, &format!("{measured}, expected {expected}"));
    }

    pub fn at_most(&mut self, name: &str, measured: f64, limit: f64, unit: &str) {
        let (got, most) = (shown(measured), shown(limit));
        self.holds(name, measured <= limit, &format!("{got} {unit}, expected at most {most} {unit}"));
    }

    pub fn at_least(&mut self, name: &str, measured: f64, limit: f64, unit: &str) {
        let (got, least) = (shown(measured), shown(limit));
        self.holds(name, measured >= limit, &format!("{got} {unit}, expected at least {least} {unit}"));
    }

    /// The last line. Says whether every check passed.
    pub fn finish(&self) -> bool {
        println!("{} checks, {} failed", self.checks, self.failures);
        self.failures == 0 && self.checks > 0
    }
}

/// With as many decimals as the size deserves.
pub fn shown(number: f64) -> String {
    let size = number.abs();
    if size >= 1000.0 {
        format!("{number:.0}")
    } else if size >= 10.0 {
        format!("{number:.2}")
    } else if size >= 0.1 || size == 0.0 {
        format!("{number:.4}")
    } else {
        format!("{number:.6}")
    }
}
