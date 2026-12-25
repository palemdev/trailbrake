//! Names, which are printable ASCII.

use codec::{Reader, Writer};

fn is_printable(c: char) -> bool {
    c == ' ' || c.is_ascii_graphic()
}

/// What is printable of it, without spaces at its ends, up to so many characters. It may be empty then.
pub fn clean_name(name: &str, most: usize) -> String {
    let kept: String = name.chars().filter(|c| is_printable(*c)).collect();
    let cut: String = kept.trim().chars().take(most).collect();
    String::from(cut.trim_end())
}

pub(super) fn write_text(to: &mut Writer, text: &str, most: usize) {
    let text = clean_name(text, most);
    // It always fits.
    let _ = to.write_bytes(text.as_bytes(), most as u32);
}

/// `None` for a text that `write_text` doesn't write.
pub(super) fn read_text(from: &mut Reader<'_>, most: usize) -> Option<String> {
    let text = std::str::from_utf8(from.read_bytes(most as u32)?).ok()?;
    if clean_name(text, most) == text { Some(String::from(text)) } else { None }
}
