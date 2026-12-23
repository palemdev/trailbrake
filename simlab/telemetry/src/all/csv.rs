//! Samples as a table that any program reads.

use super::sample::{Channel, Sample, CHANNELS};

/// The names of these channels with their units, as the first line of a table.
pub fn csv_head(channels: &[Channel]) -> String {
    let mut line = String::new();
    for (i, channel) in channels.iter().enumerate() {
        let (_, name, unit) = CHANNELS[*channel as usize];
        if i > 0 {
            line.push(',');
        }
        line.push_str(name);
        if !unit.is_empty() {
            line.push_str(&format!(" [{unit}]"));
        }
    }
    line.push('\n');
    line
}

/// One line. What isn't known stays empty.
pub fn csv_row(channels: &[Channel], sample: &Sample) -> String {
    let mut line = String::new();
    for (i, channel) in channels.iter().enumerate() {
        if i > 0 {
            line.push(',');
        }
        let value = sample.get(*channel);
        if value.is_finite() {
            line.push_str(&short(value));
        }
    }
    line.push('\n');
    line
}

/// Up to six digits after the point, without needless zeros.
fn short(value: f64) -> String {
    let text = format!("{value:.6}");
    let cut = text.trim_end_matches('0').trim_end_matches('.');
    if cut == "-0" { String::from("0") } else { String::from(cut) }
}
