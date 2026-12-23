//! Numbers as text.

/// `value` with up to three `places` after the point, rounded to the nearest. It never gives "-0", and only a dash for
/// a value that isn't finite. One beyond `greatest`, which has to be below a million, is
/// shown as that, so the text never gets longer than its place.
pub(super) fn fixed(value: f64, places: u32, greatest: f64) -> String {
    let mut text = String::new();
    if !value.is_finite() {
        text.push('-');
        return text;
    }
    let places = places.min(3);
    let mut unit = 1;
    for _ in 0..places {
        unit *= 10;
    }
    let count = (value.abs().min(greatest) * unit as f64).round() as u64;
    if value < 0.0 && count > 0 {
        text.push('-');
    }
    push_whole(&mut text, count / unit, 1);
    if places > 0 {
        text.push('.');
        push_whole(&mut text, count % unit, places as usize);
    }
    text
}

/// In place of a time that there isn't yet.
pub(super) const NO_TIME: &str = "-:--.---";
/// 99 hours, 59 minutes and so on, in ticks.
const LONGEST: u64 = 359_999_999;

/// Ticks as minutes, seconds and thousandths, like 1:23.456, and from an hour on like 1:01:23.456.
pub(super) fn clock(ticks: u64) -> String {
    let ticks = ticks.min(LONGEST);
    let (seconds, minutes, hours) = (ticks / 1000, ticks / 60_000, ticks / 3_600_000);
    let mut text = String::new();
    if hours > 0 {
        push_whole(&mut text, hours, 1);
        text.push(':');
    }
    push_whole(&mut text, minutes % 60, if hours > 0 { 2 } else { 1 });
    text.push(':');
    push_whole(&mut text, seconds % 60, 2);
    text.push('.');
    push_whole(&mut text, ticks % 1000, 3);
    text
}

/// Like `clock`, but below a minute without the minutes: 38.123.
pub(super) fn short(ticks: u64) -> String {
    let text = clock(ticks);
    match text.strip_prefix("0:") {
        // Not "05.123" either.
        Some(rest) => String::from(rest.strip_prefix('0').unwrap_or(rest)),
        None => text,
    }
}

/// How much longer `ticks` is than `reference`, with its sign: +0.123, or -1:02.345 from a minute on.
pub(super) fn difference(ticks: u64, reference: u64) -> String {
    let mut text = String::new();
    text.push(if ticks < reference { '-' } else { '+' });
    let size = ticks.abs_diff(reference);
    if size >= 60_000 {
        text.push_str(&clock(size));
    } else {
        push_whole(&mut text, size / 1000, 1);
        text.push('.');
        push_whole(&mut text, size % 1000, 3);
    }
    text
}

/// With zeros in front, up to `least` digits.
fn push_whole(text: &mut String, number: u64, least: usize) {
    let mut digits = [0u8; 20];
    let mut count = 0;
    let mut rest = number;
    while count < digits.len() && (rest > 0 || count < least) {
        digits[count] = (rest % 10) as u8;
        rest /= 10;
        count += 1;
    }
    for i in 0..count {
        text.push((b'0' + digits[count - 1 - i]) as char);
    }
}
