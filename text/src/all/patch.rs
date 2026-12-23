//! Changing a number in a file, and leaving the rest as it is.

/// The text with another number for a field, or `None` without that field. Its comment stays. `value` has to be finite.
///
/// A field that is repeated or malformed isn't noticed, so the text has to be one that `read` took.
pub fn with_number(text: &str, section: &str, name: &str, value: f64) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    let mut result = String::new();
    let mut is_inside = false;
    let mut is_done = false;
    for whole in text.split_inclusive('\n') {
        let (content, comment) = match whole.find('#') {
            Some(at) => whole.split_at(at),
            None => whole.split_at(whole.trim_end().len()),
        };
        if let Some(rest) = content.trim().strip_prefix('[') {
            is_inside = rest.strip_suffix(']').is_some_and(|inside| inside.trim() == section);
        } else if is_inside && !is_done && content.split_once('=').is_some_and(|(before, _)| before.trim() == name) {
            result.push_str(name);
            result.push_str(&format!(" = {value}"));
            // The blanks before a comment.
            result.push_str(&content[content.trim_end().len()..]);
            result.push_str(comment);
            is_done = true;
            continue;
        }
        result.push_str(whole);
    }
    if is_done { Some(result) } else { None }
}
