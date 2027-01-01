//! The list of servers, as the page "Multiplayer" shows it. trailbrake.gg has it as a file, which the server program writes
//! with `--keep-list`. The game only reads it and says nothing of itself, and it asks no server of the list: whoever runs one
//! would learn the player's address otherwise.

use std::time::{Duration, Instant};

use wire::{read_list, Listed};

use super::newest::Newest;
use content::cars::Cars;
use content::places::place_of;
use content::tracks::Tracks;

/// If no newer list comes, one that is older isn't shown any more.
const PATIENCE: Duration = Duration::from_secs(60);
/// Between two looks while the page is open.
const AGAIN: Duration = Duration::from_secs(15);

/// A line of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// Stays the same for a server while the game runs, whoever else comes and goes.
    pub number: usize,
    /// Of the day there.
    pub minute: u16,
    /// The track's file, if the game has it.
    pub path: Option<String>,
    pub name: String,
    /// The track, the car, the time of day and how many are there.
    pub cells: [String; 4],
    pub help: String,
    /// Why one can't join it.
    pub why_not: Option<String>,
}

pub struct Listing {
    /// For tests and test versions: a file in place of the one on the website.
    pub file: Option<String>,
    version: String,
    is_awaited: bool,
    has_answer: bool,
    asked: Option<Instant>,
    /// The last answer was one.
    is_good: bool,
    /// When the last good one came.
    heard: Option<Instant>,
    servers: Vec<Listed>,
    /// The addresses of all that were in it so far.
    seen: Vec<String>,
}

impl Listing {
    pub fn new(file: Option<String>, version: String) -> Listing {
        Listing { file, version, is_awaited: false, has_answer: false, asked: None, is_good: false, heard: None, servers: Vec::new(), seen: Vec::new() }
    }

    /// Only a release asks the website. No server there has the version of another build, and a test asks no real network.
    pub fn is_offered(&self) -> bool {
        self.file.is_some() || Newest::of(&self.version) != Newest::Never
    }

    /// Whether no answer has come so far, not even a bad one.
    pub fn is_new(&self) -> bool {
        self.is_offered() && !self.has_answer
    }

    pub fn is_awaited(&self) -> bool {
        self.is_awaited
    }

    /// Whether it is time to ask. Then the caller does, and the answer comes by `hear`.
    pub fn is_due(&self) -> bool {
        self.is_offered() && !self.is_awaited && self.asked.is_none_or(|asked| asked.elapsed() >= AGAIN)
    }

    pub fn ask(&mut self) {
        (self.is_awaited, self.asked) = (true, Some(Instant::now()));
    }

    /// `None` if none came. The list stays as it was then, for about a minute.
    pub fn hear(&mut self, answer: Option<&str>) {
        (self.is_awaited, self.has_answer) = (false, true);
        let servers = answer.and_then(read_list);
        self.is_good = servers.is_some();
        if self.is_good {
            self.heard = Some(Instant::now());
        }
        if let Some(servers) = servers {
            self.servers = servers;
        }
        self.expire();
        for server in &self.servers {
            if !self.seen.contains(&server.address) {
                self.seen.push(server.address.clone());
            }
        }
    }

    /// Once per frame while the page is open. After a long drive, nobody sees who was there before it.
    pub fn expire(&mut self) {
        if self.heard.is_some_and(|heard| heard.elapsed() >= PATIENCE) {
            (self.servers, self.heard, self.is_good, self.has_answer) = (Vec::new(), None, false, false);
        }
    }

    pub fn is_official(&self, address: &str) -> bool {
        self.servers.iter().any(|server| server.is_official && server.address == address)
    }

    pub fn address(&self, number: usize) -> Option<&str> {
        self.seen.get(number).map(String::as_str)
    }

    /// What stands there in place of servers.
    pub fn remark(&self) -> Option<&'static str> {
        if !self.is_offered() {
            Some("This isn't a release, and no server in the list would have its version.")
        } else if !self.servers.is_empty() {
            None
        } else if self.is_good {
            Some("No server is running right now.")
        } else if self.is_awaited || self.asked.is_none() {
            Some("Looking for servers.")
        } else {
            Some("The list can't be reached right now. Joining by address still works.")
        }
    }

    /// Either the official ones or all others. The list says which those are, since a server's name can claim anything.
    pub fn rows(&self, cars: &Cars, tracks: &Tracks, are_official: bool) -> Vec<Row> {
        let row = |server: &Listed| {
            let (car, track) = (cars.named(&server.car), tracks.named(&server.track));
            let time = format!("{:02}:{:02}", server.minute / 60, server.minute % 60);
            Row {
                number: self.seen.iter().position(|address| *address == server.address).unwrap_or(0),
                minute: server.minute,
                path: track.map(|track| String::from(tracks.path(track))),
                name: server.name.clone(),
                cells: [
                    String::from(track.map_or(server.track.as_str(), |track| tracks.name(track))),
                    String::from(car.map_or(server.car.as_str(), |car| cars.name(car))),
                    time,
                    format!("{} / {}", server.players, server.most_players),
                ],
                help: if server.is_official { String::from("An official server.") } else { format!("A player's server, at {}.", server.address) },
                why_not: if server.version != self.version {
                    Some(format!("It has another version of the game: {}.", server.version))
                } else {
                    place_of(cars, tracks, &server.car, &server.track).err().map(|missing| format!("Your game has no {missing}."))
                },
            }
        };
        self.servers.iter().filter(|server| server.is_official == are_official).map(row).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wire::write_list;

    const VERSION: &str = "beta 2027-01-05 cccccccc";

    fn server(address: &str, players: u8) -> Listed {
        Listed {
            is_official: address == "a:1", address: String::from(address), version: String::from(VERSION), car: String::from("gt3"),
            track: String::from("rabenkamm"), minute: 1110, players, most_players: 12, name: format!("Server {address}"),
        }
    }

    fn rows(listing: &Listing) -> Vec<Row> {
        let (cars, tracks) = (Cars::new("content/cars", None, Vec::new()), Tracks::new("content/tracks", None, false));
        [true, false].into_iter().flat_map(|are_official| listing.rows(&cars, &tracks, are_official)).collect()
    }

    #[test]
    fn a_server_keeps_its_number() {
        let mut listing = Listing::new(None, String::from(VERSION));
        assert!(listing.is_due() && listing.is_new() && listing.remark() == Some("Looking for servers."));
        listing.ask();
        assert!(!listing.is_due() && listing.is_awaited());
        listing.hear(Some(&write_list(&[server("a:1", 0), server("b:1", 3)])));
        assert!(!listing.is_due() && !listing.is_awaited() && listing.remark().is_none());
        let first = rows(&listing);
        assert!(first[1].cells[1..] == ["GT3", "18:30", "3 / 12"] && first[1].why_not.is_none(), "{:?}", first[1]);
        assert!(first[0].help.contains("official") && !first[1].help.contains("official") && listing.is_official("a:1") && !listing.is_official("b:1"));
        listing.hear(Some(&write_list(&[server("c:1", 5), server("b:1", 3)])));
        let numbers: Vec<usize> = rows(&listing).iter().map(|row| row.number).collect();
        assert!(numbers == [2, 1] && listing.address(2) == Some("c:1"));
        // One that is missing changes nothing, but they don't stay for ever.
        listing.hear(None);
        assert!(rows(&listing).len() == 2);
        listing.heard = Instant::now().checked_sub(PATIENCE);
        listing.expire();
        assert!(rows(&listing).is_empty() && listing.is_new());
        listing.hear(None);
        assert!(listing.remark().unwrap().contains("can't be reached"));
    }

    #[test]
    fn one_hears_why_a_server_is_no_use() {
        let mut listing = Listing::new(None, String::from(VERSION));
        let old = Listed { version: String::from("beta 2026-12-31 aaaaaaaa"), ..server("a:1", 1) };
        let strange = Listed { track: String::from("moon"), ..server("b:1", 1) };
        listing.hear(Some(&write_list(&[old, strange])));
        let rows = rows(&listing);
        assert!(rows[0].why_not.as_ref().unwrap().contains("aaaaaaaa") && rows[1].why_not.as_ref().unwrap().contains("moon"));
    }

    #[test]
    fn it_says_if_there_is_no_list() {
        let mut listing = Listing::new(None, String::from(VERSION));
        listing.ask();
        listing.hear(Some("<html>"));
        assert!(!listing.is_new() && listing.remark().unwrap().contains("can't be reached"));
        listing.hear(None);
        assert!(listing.remark().unwrap().contains("can't be reached"));
        listing.hear(Some(&write_list(&[])));
        assert!(listing.remark() == Some("No server is running right now."));
        let other = |file: Option<&str>| Listing::new(file.map(String::from), String::from("development"));
        assert!(!other(None).is_due() && other(Some("a")).is_due());
    }
}
