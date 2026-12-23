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
