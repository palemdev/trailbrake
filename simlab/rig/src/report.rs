//! Prints each check with its numbers, and writes the plots.

use crate::chart::Chart;

pub struct Report {
    folder: String,
    checks: u32,
    failures: u32,
}

impl Report {
    pub fn new(folder: &str) -> Report {
        Report { folder: folder.to_string(), checks: 0, failures: 0 }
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
        println!("  {verdict}  {name:<44}  {detail}");
    }

    /// The comparisons are false for a NaN, so that fails.
    pub fn within(&mut self, name: &str, measured: f64, low: f64, high: f64, unit: &str) {
        let is_met = measured >= low && measured <= high;
        let (got, from, to) = (shown(measured), shown(low), shown(high));
        self.holds(name, is_met, &format!("{got} {unit}, expected {from} to {to}"));
    }

    pub fn near(&mut self, name: &str, measured: f64, expected: f64, percent: f64, unit: &str) {
        let is_met = (measured - expected).abs() <= expected.abs() * percent / 100.0;
        let (got, wanted) = (shown(measured), shown(expected));
        self.holds(name, is_met, &format!("{got} {unit}, expected {wanted} +- {percent}%"));
    }

    pub fn at_most(&mut self, name: &str, measured: f64, limit: f64, unit: &str) {
        let (got, most) = (shown(measured), shown(limit));
        self.holds(name, measured <= limit, &format!("{got} {unit}, expected at most {most}"));
    }

    /// Writes FOLDER/NAME.csv and FOLDER/NAME.svg.
    pub fn plot(&mut self, chart: &Chart) {
        for (kind, text) in [("csv", chart.csv()), ("svg", chart.svg())] {
            let path = format!("{}/{}.{kind}", self.folder, chart.name);
            if let Err(error) = std::fs::write(&path, text) {
                self.holds("plot", false, &format!("{path}: {error}"));
            }
        }
    }

    /// The last line. Says whether every check passed.
    pub fn finish(&self) -> bool {
        println!("{} checks, {} failed, plots in {}", self.checks, self.failures, self.folder);
        self.failures == 0 && self.checks > 0
    }
}

/// With as many decimals as the size deserves.
pub fn shown(number: f64) -> String {
    let size = number.abs();
    if size >= 1000.0 {
        format!("{number:.0}")
    } else if size >= 10.0 {
        format!("{number:.1}")
    } else {
        format!("{number:.3}")
    }
}
