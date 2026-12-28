/// The text without a section, from its heading to the next blank line, and without the blank line above it. So a file
/// that has got a new section is again what it was, to the byte. A text without this section stays as it is.
pub fn without_section(text: &str, section: &str) -> String {
    let heading = format!("\n\n[{section}]\n");
    let Some((before, rest)) = text.split_once(heading.as_str()) else { return String::from(text) };
    match rest.split_once("\n\n") {
        Some((_, after)) => format!("{before}\n\n{after}"),
        None => format!("{before}\n"),
    }
}
