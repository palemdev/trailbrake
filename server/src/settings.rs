//! `server.txt`.

use host::Settings;
use tb_text::TextError;
use wire::{clean_name, MOST_PLAYERS, MOST_TEXT};

#[derive(Clone, Debug, PartialEq)]
pub struct ServerFile {
    pub port: u16,
    /// A file's name in `content/tracks`.
    pub track: String,
    pub host: Settings,
}

const SECTION: &str = "server";
/// A day.
const MOST_MINUTES: f64 = 1440.0;

/// An empty text gives the usual values.
pub fn parse(text: &str) -> Result<ServerFile, TextError> {
    tb_text::read(text, |reader| {
        let mut whole = |name: &str, usual: f64, least: f64, most: f64| -> u32 {
            let number = reader.number_or(SECTION, name, usual, least, most);
            if number.fract() != 0.0 {
                let line = reader.line_of(SECTION, name);
                reader.refuse(line, format!("`{name}` needs a whole number"));
            }
            number as u32
        };
        let port = whole("port", link::USUAL_PORT as f64, 1.0, 65535.0) as u16;
        let most_players = whole("most_players", MOST_PLAYERS as f64, 1.0, MOST_PLAYERS as f64) as usize;
        let most_per_address = whole("most_per_address", 4.0, 1.0, MOST_PLAYERS as f64) as usize;
        let practice_minutes = whole("practice_minutes", 10.0, 0.0, MOST_MINUTES);
        let race_laps = whole("race_laps", 5.0, 1.0, host::MOST_LAPS as f64);
        let strength = whole("strength", 70.0, 0.0, 100.0) as f64;
        let has_contact = reader.choice_or(SECTION, "contact", &["yes", "no"], 0) == 0;

        let has_opponents = reader.choice_or(SECTION, "opponents", &["yes", "no"], 1) == 0;

        let given = reader.words_if(SECTION, "name").unwrap_or(String::from("Trailbrake server"));
        let name = clean_name(&given, MOST_TEXT);
        if name != given || name.is_empty() {
            let line = reader.line_of(SECTION, "name");
            reader.refuse(line, format!("`name` needs 1 to {MOST_TEXT} letters, digits and signs, without accents"));
        }
        let track = reader.words_if(SECTION, "track").unwrap_or(String::from("falkenbruch.track"));
        if track.is_empty() || track.contains(['/', '\\']) {
            let line = reader.line_of(SECTION, "track");
            reader.refuse(line, String::from("`track` needs the name of a file in content/tracks"));
        }
        let opponents = has_opponents.then_some(strength);
        let host = Settings { name, most_players, most_per_address, practice_minutes, race_laps, has_contact, opponents };
        ServerFile { port, track, host }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_that_comes_with_the_server_has_the_usual_values() {
        let shipped = parse(include_str!("server.txt")).unwrap();
        assert_eq!(shipped, parse("").unwrap());
        assert_eq!((shipped.port, shipped.track.as_str()), (47800, "falkenbruch.track"));
        assert_eq!((shipped.host.most_players, shipped.host.most_per_address), (12, 4));
        assert_eq!((shipped.host.practice_minutes, shipped.host.race_laps, shipped.host.has_contact), (10, 5, true));
        assert_eq!(shipped.host.opponents, None);
    }

    #[test]
    fn values_are_read() {
        let text = "[server]\nname = Anna's evening\nport = 5000\nmost_players = 3\npractice_minutes = 0\ncontact = no\n\
                    track = test-oval.track";
        let file = parse(text).unwrap();
        assert_eq!((file.port, file.track.as_str(), file.host.name.as_str()), (5000, "test-oval.track", "Anna's evening"));
        assert_eq!((file.host.most_players, file.host.practice_minutes, file.host.has_contact), (3, 0, false));
        let opponents = |text: &str| parse(text).unwrap().host.opponents;
        assert_eq!(opponents("[server]\nopponents = yes"), Some(70.0));
        assert_eq!(opponents("[server]\nopponents = yes\nstrength = 0"), Some(0.0));
        assert_eq!(opponents("[server]\nstrength = 40"), None);
    }

    #[test]
    fn mistakes_are_told_with_their_line() {
        for line in [
            "port = 0", "port = 65536", "port = 1.5", "port = x", "most_players = 0", "most_players = 13",
            "most_per_address = 0", "practice_minutes = -1", "race_laps = 0", "race_laps = 1e9", "contact = perhaps",
            "opponents = 5", "strength = 101", "strength = -1", "strength = 1.5",
            "name =", "name = K\u{e4}the", "track = ../secret", "track =", "password = x",
        ] {
            let error = parse(&format!("[server]\n{line}")).err().unwrap_or_else(|| panic!("{line}"));
            assert_eq!(error.line, 2, "{line}: {error}");
        }
    }
}
