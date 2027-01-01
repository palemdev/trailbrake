//! The list of servers that trailbrake.gg has for the game, and how a server gets into it.
//!
//! A server that wants to be in the list announces itself. Whoever keeps the list then asks it, as a game does before it
//! joins, and writes down what it answers. The list is a text with a line for each server, and the game reads it from the
//! website. Its first line names the form, so that a game never guesses what a later one means.

use super::packet::{ANNOUNCEMENT, MAGIC};
use super::text::clean_name;
use super::{Proof, MOST_BYTES, MOST_PLAYERS, MOST_TEXT};

/// Of a day.
pub const MINUTES: u16 = 1440;
/// Of the whole text, in bytes. What doesn't fit is left out.
pub const MOST_LIST: usize = 131_072;
const FORM: &str = "Trailbrake servers 1";
/// Between two values. A name can have it, and so comes last.
const BETWEEN: char = '|';
/// Of an address with its port, in characters.
const MOST_ADDRESS: usize = 100;

/// A server of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    /// Whoever keeps the list says so, and no server of itself.
    pub is_official: bool,
    /// To join it, with its port.
    pub address: String,
    pub version: String,
    /// The file's name without its ending, as in `Proof`.
    pub car: String,
    pub track: String,
    /// Of the day there, below `MINUTES`.
    pub minute: u16,
    pub players: u8,
    pub most_players: u8,
    pub name: String,
}

impl Listed {
    /// `None` if the answer isn't one that a list can show, such as one of a version that says it in another way.
    pub fn of(proof: &Proof, address: &str, is_official: bool) -> Option<Listed> {
        let listed = Listed {
            is_official,
            address: String::from(address),
            version: proof.version.clone(),
            car: proof.car.clone(),
            track: proof.track.clone(),
            minute: proof.minute,
            players: proof.players,
            most_players: proof.most_players,
            name: proof.name.clone(),
        };
        // What can't be read again isn't written.
        if read_line(&listed.line()).as_ref() == Some(&listed) { Some(listed) } else { None }
    }

    fn line(&self) -> String {
        let Listed { is_official, address, version, car, track, minute, players, most_players, name } = self;
        let kind = if *is_official { "official" } else { "other" };
        format!("{kind}|{address}|{version}|{car}|{track}|{minute}|{players}|{most_players}|{name}")
    }
}

fn read_line(line: &str) -> Option<Listed> {
    let mut words = line.splitn(9, BETWEEN);
    let is_official = match words.next()? {
        "official" => true,
        "other" => false,
        _ => return None,
    };
    let mut text = |most: usize| words.next().filter(|word| !word.is_empty() && clean_name(word, most) == *word).map(String::from);
    let (address, version) = (text(MOST_ADDRESS)?, text(MOST_TEXT)?);
    let (car, track) = (text(MOST_TEXT)?, text(MOST_TEXT)?);
    let minute = text(4)?.parse::<u16>().ok().filter(|minute| *minute < MINUTES)?;
    let players = text(2)?.parse::<u8>().ok()?;
    let most_players = text(2)?.parse::<u8>().ok().filter(|most| (1..=MOST_PLAYERS as u8).contains(most) && players <= *most)?;
    let name = text(MOST_TEXT)?;
    Some(Listed { is_official, address, version, car, track, minute, players, most_players, name })
}

/// The text for the website.
pub fn write_list(servers: &[Listed]) -> String {
    let mut text = format!("{FORM}\n");
    for server in servers {
        let line = server.line();
        if text.len() + line.len() + 1 <= MOST_LIST {
            text.push_str(&line);
            text.push('\n');
        }
    }
    text
}

/// What the game makes of it. `None` if it isn't such a list, and a line that makes no sense is left out.
pub fn read_list(text: &str) -> Option<Vec<Listed>> {
    let mut lines = text.lines();
    if lines.next()? != FORM {
        return None;
    }
    Some(lines.filter_map(read_line).collect())
}

/// What a server sends to whoever keeps the list. It is as long as the question that comes back, so nobody can use the
/// list to flood somebody else.
pub fn announcement() -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    bytes.push(ANNOUNCEMENT);
    bytes.resize(MOST_BYTES, 0);
    bytes
}

/// The filling isn't looked at, so that a later version may use it.
pub fn is_announcement(bytes: &[u8]) -> bool {
    bytes.len() == MOST_BYTES && bytes[..4] == MAGIC && bytes[4] == ANNOUNCEMENT
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ToPlayer, ToServer};

    fn proof() -> Proof {
        Proof {
            number: 1,
            version: String::from("beta 2027-01-05 cccccccc"),
            content: 2,
            car: String::from("gt3"),
            track: String::from("rabenkamm"),
            name: String::from("Anna's | evening"),
            players: 3,
            most_players: 12,
            proof: 4,
            minute: 1110,
            is_listed: true,
        }
    }

    #[test]
    fn the_list_gives_back_what_it_got() {
        let servers = [
            Listed::of(&proof(), "trailbrake.gg:47801", true).unwrap(),
            Listed::of(&Proof { players: 0, minute: 0, ..proof() }, "[2001:db8::1]:5", false).unwrap(),
        ];
        let text = write_list(&servers);
        assert!(read_list(&text).unwrap() == servers);
        assert!(read_list(&write_list(&[])).unwrap().is_empty());
    }

    /// Nobody can write a second line into it, or a value that the game would take for another one.
    #[test]
    fn what_makes_no_sense_stays_out() {
        let with = |change: &dyn Fn(&mut Proof)| {
            let mut proof = proof();
            change(&mut proof);
            Listed::of(&proof, "1.2.3.4:5", false)
        };
        assert!(with(&|_| {}).is_some());
        assert!(with(&|proof| proof.car = String::from("gt3|x")).is_none());
        assert!(with(&|proof| proof.name = String::from("a\nofficial|b")).is_none());
        assert!(with(&|proof| proof.name = String::new()).is_none());
        assert!(with(&|proof| proof.minute = MINUTES).is_none());
        assert!(with(&|proof| proof.players = 13).is_none());
        assert!(with(&|proof| (proof.players, proof.most_players) = (0, 0)).is_none());
        for text in ["", "<html>", "Trailbrake servers 2\n"] {
            assert!(read_list(text).is_none(), "{text}");
        }
        let good = Listed::of(&proof(), "a:1", false).unwrap();
        let text = format!("{}\nrubbish\nofficial|a|b\n||||||||\n{}\n", FORM, good.line());
        assert!(read_list(&text).unwrap() == [good]);
    }

    #[test]
    fn a_long_list_ends_with_a_whole_line() {
        let one = Listed::of(&proof(), "1.2.3.4:5", false).unwrap();
        let many = vec![one.clone(); 2000];
        let text = write_list(&many);
        assert!(text.len() <= MOST_LIST && text.len() + one.line().len() + 1 > MOST_LIST);
        assert!(read_list(&text).unwrap().iter().all(|other| *other == one));
    }

    #[test]
    fn an_announcement_is_no_other_packet() {
        let bytes = announcement();
        assert!(is_announcement(&bytes) && !is_announcement(&bytes[..MOST_BYTES - 1]) && !is_announcement(&[]));
        assert!(ToServer::read(&bytes).is_none() && ToPlayer::read(&bytes).is_none());
        let hello = ToServer::Hello { number: 1, version: String::from("v") }.write();
        assert!(!is_announcement(&hello) && hello.len() <= bytes.len());
    }
}
