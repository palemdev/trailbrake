//! Prints each check with what was expected and what was measured, and counts the failures. The checks that stand for
//! a row of the plan's vehicle test suite come again in a table at the end.

/// The tests of the vehicle test suite in section 7 of `docs/PLAN.md`, in its order.
const SUITE: [&str; 18] = [
    "Static",
    "Standstill",
    "Symmetry",
    "Coast-down",
    "Launch and acceleration",
    "Gearing",
    "Braking",
    "ABS",
    "Traction control",
    "Skidpad",
    "Step steer",
    "Steering torque",
    "Bump and landing",
    "Reverse",
    "Tyre heat",
    "Timestep",
    "Determinism",
    "Speed",
];

struct Row {
    test: &'static str,
    what: String,
    measured: String,
    threshold: String,
    is_met: bool,
}

pub struct Report {
    checks: u32,
    failures: u32,
    /// Of the suite, for the next check.
    test: Option<&'static str>,
    rows: Vec<Row>,
}

impl Report {
    pub fn new() -> Report {
        Report { checks: 0, failures: 0, test: None, rows: Vec::new() }
    }

    pub fn title(&self, name: &str) {
        println!("{name}");
    }

    /// A line that checks nothing.
    pub fn note(&self, text: &str) {
        println!("        {text}");
    }

    /// The next check is one of this test of the suite.
    pub fn of(&mut self, test: &'static str) -> &mut Report {
        self.test = Some(test);
        self
    }

    pub fn holds(&mut self, name: &str, is_met: bool, measured: &str, threshold: &str) {
        self.checks += 1;
        if !is_met {
            self.failures += 1;
        }
        println!("  {}  {name:<36}  {measured}, expected {threshold}", verdict(is_met));
        if let Some(test) = self.test {
            let (what, measured, threshold) = (name.to_string(), measured.to_string(), threshold.to_string());
            self.rows.push(Row { test, what, measured, threshold, is_met });
        }
        self.test = None;
    }

    /// The comparisons are false for a NaN, so that fails.
    pub fn near(&mut self, name: &str, measured: f64, expected: f64, tolerance: f64, unit: &str) {
        let is_met = (measured - expected).abs() <= tolerance;
        let threshold = format!("{} +- {}", shown(expected), with_unit(tolerance, unit));
        self.holds(name, is_met, &with_unit(measured, unit), &threshold);
    }

    pub fn within_percent(&mut self, name: &str, measured: f64, expected: f64, percent: f64, unit: &str) {
        let is_met = (measured - expected).abs() <= expected.abs() * percent / 100.0;
        let off = if expected == 0.0 { 0.0 } else { (measured / expected - 1.0) * 100.0 };
        let seen = format!("{} ({off:+.2}%)", with_unit(measured, unit));
        self.holds(name, is_met, &seen, &format!("{} +- {percent}%", with_unit(expected, unit)));
    }

    pub fn within(&mut self, name: &str, measured: f64, low: f64, high: f64, unit: &str) {
        let is_met = measured >= low && measured <= high;
        self.holds(name, is_met, &with_unit(measured, unit), &format!("{} to {}", shown(low), with_unit(high, unit)));
    }

    pub fn count(&mut self, name: &str, measured: u64, expected: u64) {
        self.holds(name, measured == expected, &format!("{measured}"), &format!("{expected}"));
    }

    pub fn at_most(&mut self, name: &str, measured: f64, limit: f64, unit: &str) {
        self.holds(name, measured <= limit, &with_unit(measured, unit), &format!("at most {}", with_unit(limit, unit)));
    }

    pub fn at_least(&mut self, name: &str, measured: f64, limit: f64, unit: &str) {
        self.holds(name, measured >= limit, &with_unit(measured, unit), &format!("at least {}", with_unit(limit, unit)));
    }

    /// The suite's table. A test that has no check in it is a failure.
    pub fn table(&mut self) {
        println!("The vehicle test suite of docs/PLAN.md, section 7");
        println!("        {:<24}  {:<42}  {:<30}  threshold", "test", "what", "measured");
        let mut met = 0;
        for test in SUITE {
            let (mut rows, mut failed) = (0, 0);
            for row in &self.rows {
                if row.test == test {
                    // The test's name is on its first line only.
                    let name = if rows == 0 { test } else { "" };
                    let verdict = verdict(row.is_met);
                    println!("  {verdict}  {name:<24}  {:<42}  {:<30}  {}", row.what, row.measured, row.threshold);
                    rows += 1;
                    failed += if row.is_met { 0 } else { 1 };
                }
            }
            if rows == 0 {
                self.holds(test, false, "no check", "at least one");
            } else if failed == 0 {
                met += 1;
            }
        }
        println!("{met} of the suite's {} tests are met", SUITE.len());
    }

    /// The last line. Says whether every check passed.
    pub fn finish(&self) -> bool {
        println!("{} checks, {} failed", self.checks, self.failures);
        self.failures == 0 && self.checks > 0
    }
}

fn verdict(is_met: bool) -> &'static str {
    if is_met { "ok  " } else { "FAIL" }
}

fn with_unit(number: f64, unit: &str) -> String {
    if unit.is_empty() { shown(number) } else { format!("{} {unit}", shown(number)) }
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
    } else if size >= 0.0001 {
        format!("{number:.6}")
    } else {
        format!("{number:.1e}")
    }
}
