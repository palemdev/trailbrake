//! Text that the typeface can write, in lines that fit.

use super::drawing::Canvas;

/// Longer texts are cut, since no place has room for them.
const LONGEST: usize = 600;

/// `text` in characters that the typeface has, or `None` if nothing is to be seen. Each that it lacks becomes a question
/// mark, but the marks that come from good typography become plain ones. Line breaks stay.
pub fn cleaned(text: &str) -> Option<String> {
    let mut clean = String::new();
    let mut count = 0;
    let mut is_blank = true;
    for letter in text.trim().chars() {
        if count == LONGEST {
            break;
        }
        count += 1;
        let plain = match letter {
            '\n' | '!'..='~' | 'Ä' | 'Ö' | 'Ü' | 'ä' | 'ö' | 'ü' => letter,
            // The end of a line on Windows, whose second half follows.
            '\r' => continue,
            ' ' | '\t' | '\u{a0}' => ' ',
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201c}' | '\u{201d}' => '"',
            '\u{2010}'..='\u{2014}' | '\u{2212}' => '-',
            _ => '?',
        };
        is_blank = is_blank && (plain == ' ' || plain == '\n');
        clean.push(plain);
    }
    if is_blank { None } else { Some(clean) }
}

fn string_of(letters: &[char]) -> String {
    let mut text = String::new();
    for &letter in letters {
        text.push(letter);
    }
    text
}

/// Breaks what `cleaned` gives into at most `most` lines of up to `width` pixels, between words where it can. What is
/// left over is cut, and three dots say so.
pub fn wrapped(canvas: &Canvas<'_>, text: &str, capital: f64, width: f64, most: usize) -> Vec<String> {
    let mut lines: Vec<Vec<char>> = Vec::new();
    let mut line: Vec<char> = Vec::new();
    // Of `line`, in pixels.
    let mut wide = 0.0;
    for letter in text.chars() {
        if lines.len() > most {
            break;
        }
        if letter == '\n' {
            if !line.is_empty() {
                lines.push(line);
                line = Vec::new();
                wide = 0.0;
            }
            continue;
        }
        // The space between two words is lost where a line breaks.
        if letter == ' ' && line.is_empty() {
            continue;
        }
        line.push(letter);
        wide += canvas.width_of_letter(letter, capital);
        if line.len() > 1 && wide > width {
            let rest = split(&mut line);
            lines.push(line);
            line = rest;
            wide = canvas.measure(&string_of(&line), capital);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }

    let is_cut = lines.len() > most;
    lines.truncate(most);
    let count = lines.len();
    let mut texts = Vec::new();
    for i in 0..count {
        let mut text = string_of(&lines[i]);
        if is_cut && i + 1 == count {
            text.push_str("...");
            while lines[i].len() > 1 && canvas.measure(&text, capital) > width {
                let _ = lines[i].pop();
                text = string_of(&lines[i]);
                text.push_str("...");
            }
        }
        texts.push(text);
    }
    texts
}

/// Takes the last word off a line that got one letter too long, or only that letter if it is all one word.
fn split(line: &mut Vec<char>) -> Vec<char> {
    let mut at = line.len() - 1;
    while at > 0 && line[at] != ' ' {
        at -= 1;
    }
    let mut rest = Vec::new();
    let begin = if at > 0 { at + 1 } else { line.len() - 1 };
    for i in begin..line.len() {
        rest.push(line[i]);
    }
    line.truncate(if at > 0 { at } else { begin });
    rest
}
