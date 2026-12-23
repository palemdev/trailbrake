//! One number for what a file says.

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// Two texts have the same number if they differ only in comments, spaces, blank lines, the ends of lines, and in what
/// `without` names: pairs of a section and a field, or of a section and "" for all of it. Takes any text, also one that
/// `read` refuses.
///
/// A number that is written in another way, such as 880.0 for 880, counts as a change.
pub fn digest(text: &str, without: &[(&str, &str)]) -> u64 {
    let mut value = OFFSET;
    let mut section = "";
    let is_out = |section: &str, field: &str| without.iter().any(|pair| *pair == (section, field));
    for whole in text.lines() {
        let content = whole.split('#').next().unwrap_or("").trim();
        if let Some(rest) = content.strip_prefix('[') {
            section = rest.strip_suffix(']').unwrap_or(rest).trim();
        }
        let is_left_out = match content.split_once('=') {
            Some((name, _)) => is_out(section, name.trim()),
            None => false,
        };
        if content.is_empty() || is_left_out || is_out(section, "") {
            continue;
        }
        for word in content.split_whitespace() {
            for byte in word.bytes() {
                value = (value ^ byte as u64).wrapping_mul(PRIME);
            }
        }
        value = (value ^ b'\n' as u64).wrapping_mul(PRIME);
    }
    value
}
