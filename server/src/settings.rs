//! `server.txt`.

use host::{Level, Settings};
use link::{place_of, Place};
use tb_text::TextError;
use wire::{clean_name, MINUTES, MOST_CASTERS, MOST_CODE, MOST_PLAYERS, MOST_TEXT};

#[derive(Clone, Debug, PartialEq)]
pub struct ServerFile {
    pub port: u16,
    /// A file's name in `content/tracks`.
    pub track: String,
    /// What everybody drives: a file's name in `content/cars`, without its ending.
    pub car: String,
    /// Who keeps the list of servers, if this one is to be in it.
    pub list: Option<Place>,
    pub host: Settings,
}

/// The one that the game shows.
const LIST: &str = "trailbrake.gg";
pub const LIST_PORT: u16 = 47799;
const AFTERNOON: f64 = 15.0;
const SECTION: &str = "server";
/// A day.
const MOST_MINUTES: f64 = 1440.0;
/// Of a code, in characters. A shorter one could be found by trying.
const LEAST_CODE: usize = 8;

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
        let qualifying_minutes = whole("qualifying_minutes", 0.0, 0.0, MOST_MINUTES);
        let race_laps = whole("race_laps", 5.0, 1.0, host::MOST_LAPS as f64);
        let most_casters = whole("most_casters", 2.0, 0.0, MOST_CASTERS as f64) as usize;
        let strength = whole("strength", 70.0, 0.0, 100.0) as f64;
        let has_contact = reader.choice_or(SECTION, "contact", &["yes", "no"], 0) == 0;

        let level = match reader.choice_or(SECTION, "rules", &["warnings", "penalties", "off"], 0) {
            0 => Level::Warnings,
            1 => Level::Penalties,
            _ => Level::Off,
        };

        let hour = reader.number_or(SECTION, "hour", AFTERNOON, 0.0, 24.0);
        // 24 is midnight too.
        let minute = (hour * 60.0).round() as u16 % MINUTES;
        let is_listed = reader.choice_or(SECTION, "listed", &["yes", "no"], 1) == 0;
        let list = reader.words_if(SECTION, "list").unwrap_or(String::from(LIST));
        let list = match place_of(&list, LIST_PORT) {
            Ok(place) => is_listed.then_some(place),
            Err(_) => {
                let line = reader.line_of(SECTION, "list");
                reader.refuse(line, String::from("`list` needs the address of whoever keeps a list of servers"));
                None
            }
        };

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
        let car = reader.words_if(SECTION, "car").unwrap_or(String::from("roadster"));
        if car.is_empty() || car.contains(['/', '\\', '.']) {
            let line = reader.line_of(SECTION, "car");
            reader.refuse(line, String::from("`car` needs the name of a file in content/cars, without its ending"));
        }
        // One that is empty or can't be typed is a mistake. If it counted as none, anybody could come.
        let caster_code = reader.words_if(SECTION, "caster_code");
        let is_fine = |code: &String| code.len() >= LEAST_CODE && clean_name(code, MOST_CODE) == *code;
        if !caster_code.as_ref().is_none_or(is_fine) {
            let line = reader.line_of(SECTION, "caster_code");
            let rule = format!("`caster_code` needs {LEAST_CODE} to {MOST_CODE} letters, digits and signs, without accents and `#`");
            reader.refuse(line, rule);
        }
        let host = Settings {
            name,
            most_players,
            most_per_address,
            practice_minutes,
            qualifying_minutes,
            race_laps,
            has_contact,
            level,
            opponents: has_opponents.then_some(strength),
            most_casters,
            caster_code,
            minute,
            is_listed,
        };
        ServerFile { port, track, car, list, host }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_that_comes_with_the_server_has_the_usual_values() {
        let shipped = parse(include_str!("server.txt")).unwrap();
        assert_eq!(shipped, parse("").unwrap());
        assert_eq!((shipped.port, shipped.track.as_str(), shipped.car.as_str()), (47800, "falkenbruch.track", "roadster"));
        assert_eq!((shipped.host.most_players, shipped.host.most_per_address), (12, 4));
        assert_eq!((shipped.host.practice_minutes, shipped.host.race_laps, shipped.host.has_contact), (10, 5, true));
        assert_eq!(shipped.host.qualifying_minutes, 0);
        assert_eq!((shipped.host.level, shipped.host.opponents), (Level::Warnings, None));
        assert_eq!((shipped.host.minute, shipped.host.is_listed, shipped.list), (900, false, None));
        assert_eq!((shipped.host.most_casters, shipped.host.caster_code), (2, None));
    }

    #[test]
    fn values_are_read() {
        let text = "[server]\nname = Anna's evening\nport = 5000\nmost_players = 3\npractice_minutes = 0\ncontact = no\n\
                    track = test-oval.track\ncar = gt3";
        let file = parse(text).unwrap();
        assert_eq!((file.port, file.track.as_str(), file.host.name.as_str()), (5000, "test-oval.track", "Anna's evening"));
        assert_eq!(file.car, "gt3");
        assert_eq!((file.host.most_players, file.host.practice_minutes, file.host.has_contact), (3, 0, false));
        let opponents = |text: &str| parse(text).unwrap().host.opponents;
        assert_eq!(opponents("[server]\nopponents = yes"), Some(70.0));
        assert_eq!(opponents("[server]\nopponents = yes\nstrength = 0"), Some(0.0));
        assert_eq!(opponents("[server]\nstrength = 40"), None);
        assert_eq!(parse("[server]\nqualifying_minutes = 5").unwrap().host.qualifying_minutes, 5);
        for (word, level) in [("off", Level::Off), ("warnings", Level::Warnings), ("penalties", Level::Penalties)] {
            assert_eq!(parse(&format!("[server]\nrules = {word}")).unwrap().host.level, level);
        }
        for (hour, minute) in [("0", 0), ("18.5", 1110), ("23.999", 0), ("24", 0)] {
            assert_eq!(parse(&format!("[server]\nhour = {hour}")).unwrap().host.minute, minute);
        }
        let list = |text: &str| parse(text).unwrap().list.map(|place| (place.host, place.port));
        assert_eq!(list("[server]\nlisted = yes"), Some((String::from(LIST), LIST_PORT)));
        assert_eq!(list("[server]\nlisted = yes\nlist = a.example:5"), Some((String::from("a.example"), 5)));
        assert_eq!(list("[server]\nlist = a.example:5"), None);
        let casters = parse("[server]\nmost_casters = 0\ncaster_code = the league 2026").unwrap().host;
        assert_eq!((casters.most_casters, casters.caster_code.as_deref()), (0, Some("the league 2026")));
    }

    #[test]
    fn mistakes_are_told_with_their_line() {
        for line in [
            "port = 0", "port = 65536", "port = 1.5", "port = x", "most_players = 0", "most_players = 13",
            "most_per_address = 0", "practice_minutes = -1", "qualifying_minutes = 0.5", "race_laps = 0", "race_laps = 1e9", "contact = perhaps", "rules = penalty", "rules = yes",
            "opponents = 5", "strength = 101", "strength = -1", "strength = 1.5",
            "name =", "name = K\u{e4}the", "track = ../secret", "track =", "car = ../secret", "car = gt3.car", "car =", "password = x",
            "hour = 25", "hour = noon", "listed = 1", "list = a b", "most_casters = 5", "most_casters = -1", "caster_code =", "caster_code = seven77", "caster_code = K\u{e4}the 2026",
            "caster_code = short#but not after this", "caster_code = this one is longer than 32 signs, by one",
        ] {
            let error = parse(&format!("[server]\n{line}")).err().unwrap_or_else(|| panic!("{line}"));
            assert_eq!(error.line, 2, "{line}: {error}");
        }
    }
}
