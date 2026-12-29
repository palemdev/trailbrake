//! The corners of a track with their names, from the file beside it.

use tb_text::{read_leniently, Reader};

/// No track has more.
const MOST_CORNERS: usize = 60;
/// Of a name or the numbers. A player's own track may have any text there, and the display draws all of it.
const MOST_LETTERS: usize = 40;

#[derive(Clone, Debug, PartialEq)]
pub struct Corner {
    pub name: String,
    /// Such as `8, 9`.
    pub numbers: String,
    /// In m along the track. The end is before the beginning if the start line is in between.
    pub from: f64,
    pub to: f64,
    pub is_right: bool,
    /// In degrees.
    pub angle: f64,
    /// In m, from the first one to the last.
    pub radius: Vec<f64>,
}

/// Made by `tools/track/track.py`.
pub fn corners_of(text: &str) -> Vec<Corner> {
    read_leniently(text, |from| {
        let mut corners = Vec::new();
        for number in 1..=MOST_CORNERS {
            let section = format!("corner {number}");
            if !from.has_section(&section) {
                break;
            }
            corners.push(corner(from, &section));
        }
        corners
    })
    .value
}

fn corner(from: &mut Reader<'_>, section: &str) -> Corner {
    let mut words = |name: &str| from.words_if(section, name).unwrap_or_default().chars().take(MOST_LETTERS).collect::<String>();
    let (name, numbers) = (words("name"), words("numbers"));
    Corner {
        name,
        numbers,
        from: from.number_or(section, "from", 0.0, 0.0, 1e6),
        to: from.number_or(section, "to", 0.0, 0.0, 1e6),
        is_right: from.choice_or(section, "side", &["left", "right"], 0) == 1,
        angle: from.number_or(section, "angle", 0.0, 0.0, 1e4),
        radius: from.list(section, "radius"),
    }
}

/// A corner of a piece of the track, in m after the piece's start. It may reach beyond both ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Within {
    pub name: String,
    pub from: f64,
    pub to: f64,
}

/// The corners that a piece of the track is about, in the order in which one drives them: at least half of each is in the
/// piece, or it is at least half of the piece. `start` and `length` are the piece's and `round` the track's, in m.
pub fn corners_within(corners: &[Corner], start: f64, length: f64, round: f64) -> Vec<Within> {
    let mut found: Vec<Within> = Vec::new();
    if !(round > 0.0 && length > 0.0) {
        return found;
    }
    for corner in corners.iter().filter(|corner| !corner.name.is_empty()) {
        let long = (corner.to - corner.from).rem_euclid(round);
        let after = (corner.from - start).rem_euclid(round);
        // One that begins before the piece may still reach into it.
        for from in [after - round, after] {
            let shared = (from + long).min(length) - from.max(0.0);
            if shared > 0.0 && (shared >= 0.5 * long || shared >= 0.5 * length) {
                found.push(Within { name: corner.name.clone(), from, to: from + long });
            }
        }
    }
    found.sort_by(|one, other| one.from.total_cmp(&other.from));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The display draws a rectangle for each letter, and an image has only so many.
    #[test]
    fn no_name_is_longer_than_the_display_takes() {
        let corners = corners_of(&format!("[corner 1]\nname = {}\nnumbers = 1\nfrom = 5\n", "ö".repeat(70_000)));
        assert!(corners.len() == 1 && corners[0].name == "ö".repeat(MOST_LETTERS) && corners[0].numbers == "1" && corners[0].from == 5.0);
    }
}
