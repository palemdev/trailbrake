//! Names that every system takes, and takes for the same file.

const MOST_PARTS: usize = 4;
const LONGEST_PART: usize = 64;

/// The name as it is on the disk, in small letters, so that Linux doesn't tell two apart that are one for Windows. `None`
/// if it can't be one.
pub(super) fn plain(name: &str) -> Option<String> {
    let mut plain = String::new();
    let mut count = 0;
    for part in name.split('/') {
        count += 1;
        if count > MOST_PARTS || !is_part(part) {
            return None;
        }
        if count > 1 {
            plain.push('/');
        }
        for letter in part.chars() {
            plain.push(letter.to_ascii_lowercase());
        }
    }
    Some(plain)
}

fn is_part(part: &str) -> bool {
    let bytes = part.as_bytes();
    if bytes.is_empty() || bytes.len() > LONGEST_PART {
        return false;
    }
    for &byte in bytes {
        if !byte.is_ascii_alphanumeric() && byte != b'-' {
            return false;
        }
    }
    !is_reserved(part)
}

/// Windows has devices of these names, in every folder and with every ending.
fn is_reserved(part: &str) -> bool {
    for name in ["con", "prn", "aux", "nul"] {
        if part.eq_ignore_ascii_case(name) {
            return true;
        }
    }
    let bytes = part.as_bytes();
    if bytes.len() != 4 || !bytes[3].is_ascii_digit() {
        return false;
    }
    let start = [bytes[0].to_ascii_lowercase(), bytes[1].to_ascii_lowercase(), bytes[2].to_ascii_lowercase()];
    start == *b"com" || start == *b"lpt"
}

/// Between a file's name and the ending of one that isn't complete, there is the number of the process that writes it.
const UNFINISHED: &str = ".part";

pub(super) fn unfinished(path: &str, process: u32) -> String {
    format!("{path}.{process}{UNFINISHED}")
}

pub(super) fn is_unfinished(name: &str) -> bool {
    let Some(rest) = name.strip_suffix(UNFINISHED) else { return false };
    let Some((before, process)) = rest.rsplit_once('.') else { return false };
    !before.is_empty() && process.parse::<u32>().is_ok()
}
