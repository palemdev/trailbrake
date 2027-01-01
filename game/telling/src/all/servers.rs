//! The player's name for others, and the servers where they were last. Both are in one file of the player's.

use super::listing::Listing;
use link::{place_of, USUAL_PORT};
use std::thread;
use std::time::{Duration, Instant};
use store::{Answer, Kind, Outcome, Problem, Store, Ticket};
use tb_text::{Unknown, Writer};
use wire::{clean_name, MOST_NAME};

const FILE: Kind = Kind { ending: ".txt", most_bytes: 16_384 };
const NAME: &str = "servers";
/// Without a name of one's own.
const DRIVER: &str = "Driver";
const MOST_SERVERS: usize = 8;
/// Of an address, in characters. Hardly any name is longer, and a port comes with it.
pub const MOST_ADDRESS: usize = 100;

enum Work {
    Reading(Ticket),
    Writing(Ticket),
}

pub struct Servers {
    /// As the player writes them, and so perhaps not finished.
    pub name: String,
    pub address: String,
    /// The servers that everybody can find.
    pub listing: Listing,
    /// For whoever broadcasts. It isn't saved.
    pub code: String,
    /// The last one first.
    last: Vec<String>,
    /// What a later version of the game may have put there.
    unknown: Vec<Unknown>,
    work: Option<Work>,
    /// Something isn't in the file yet.
    is_changed: bool,
}

impl Servers {
    /// Asks for the file. Until it is there, nothing is known.
    pub fn new(store: &Store, listing: Listing) -> Servers {
        let work = if store.has_folder() { Some(Work::Reading(store.read(&FILE, NAME))) } else { None };
        let (name, address, code) = (String::new(), String::new(), String::new());
        Servers { name, address, listing, code, last: Vec::new(), unknown: Vec::new(), work, is_changed: false }
    }

    /// For whoever needs them at once. It takes at most `most`.
    pub fn wait(&mut self, store: &Store, most: Duration) {
        let began = Instant::now();
        while matches!(self.work, Some(Work::Reading(_))) && began.elapsed() < most {
            self.pass(store);
            thread::sleep(Duration::from_millis(1));
        }
    }

    pub fn last(&self) -> &[String] {
        &self.last
    }

    /// The name that others see.
    pub fn player(&self) -> String {
        let name = clean_name(&self.name, MOST_NAME);
        if name.is_empty() { String::from(DRIVER) } else { name }
    }

    /// Why nobody can join what is written there. `None` if somebody can.
    pub fn why_not(&self) -> Option<String> {
        if self.address.trim().is_empty() {
            return Some(String::from("Write the address of a server above."));
        }
        place_of(&self.address, USUAL_PORT).err().map(|message| format!("This can't be: {message}."))
    }

    /// The player was there.
    pub fn remember(&mut self, address: &str) {
        self.forget(address);
        self.last.insert(0, String::from(address.trim()));
        self.last.truncate(MOST_SERVERS);
    }

    pub fn forget(&mut self, address: &str) {
        self.last.retain(|other| !other.eq_ignore_ascii_case(address.trim()));
        self.is_changed = true;
    }

    /// For a name that was written anew.
    pub fn keep(&mut self) {
        self.is_changed = true;
    }

    /// Once per frame. Gives what went wrong.
    pub fn pass(&mut self, store: &Store) -> Option<String> {
        match &self.work {
            Some(Work::Reading(ticket)) => {
                let outcome = ticket.take()?;
                self.work = None;
                self.take_in(outcome)
            }
            Some(Work::Writing(ticket)) => {
                let outcome = ticket.take()?;
                self.work = None;
                outcome.err().map(|problem| format!("The list of servers isn't saved: {}", words(&problem)))
            }
            None if self.is_changed && store.has_folder() => {
                self.is_changed = false;
                self.work = Some(Work::Writing(store.write(&FILE, NAME, self.text().into_bytes())));
                None
            }
            None => None,
        }
    }

    fn take_in(&mut self, outcome: Outcome) -> Option<String> {
        match outcome {
            Ok(Answer::Bytes(bytes)) => {
                self.read(&String::from_utf8_lossy(&bytes));
                None
            }
            Ok(_) | Err(Problem::Missing) => None,
            Err(problem) => Some(format!("The list of servers can't be read: {}", words(&problem))),
        }
    }

    /// Somebody may have written it by hand, so it takes what makes sense. What the player did meanwhile counts more.
    fn read(&mut self, text: &str) {
        let read = tb_text::read_leniently(text, |file| {
            let name = file.words_if("player", "name").unwrap_or_default();
            let last: Vec<String> =
                (1..=MOST_SERVERS).filter_map(|i| file.words_if("servers", &format!("server {i}"))).collect();
            (name, last)
        });
        let (name, last) = read.value;
        if self.name.is_empty() {
            self.name = clean_name(&name, MOST_NAME);
        }
        for address in last {
            let is_new = !self.last.iter().any(|other| other.eq_ignore_ascii_case(&address));
            if is_new && address.len() <= MOST_ADDRESS && place_of(&address, USUAL_PORT).is_ok() {
                self.last.push(address);
            }
        }
        self.last.truncate(MOST_SERVERS);
        if self.address.is_empty() {
            self.address = self.last.first().cloned().unwrap_or_default();
        }
        self.unknown = read.unknown;
    }

    fn text(&self) -> String {
        let mut file = Writer::new();
        file.words("player", "name", &self.name);
        for (i, address) in self.last.iter().enumerate() {
            file.words("servers", &format!("server {}", i + 1), address);
        }
        file.keep(&self.unknown);
        file.finish("Your name on servers, and those where you were last.")
    }
}

fn words(problem: &Problem) -> String {
    match problem {
        Problem::Other(message) => message.clone(),
        Problem::TooLarge => String::from("the file is too large"),
        _ => String::from("too much is being saved already"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty() -> Servers {
        Servers::new(&Store::new(None), Listing::new(None, String::new()))
    }

    #[test]
    fn the_last_server_comes_first_and_none_twice() {
        let mut servers = empty();
        for i in 0..10 {
            servers.remember(&format!("host{i}"));
        }
        servers.remember(" Host5 ");
        assert!(servers.last() == ["Host5", "host9", "host8", "host7", "host6", "host4", "host3", "host2"]);
        servers.forget("HOST9");
        assert!(servers.last().len() == 7 && servers.last()[1] == "host8");
    }

    #[test]
    fn the_file_gives_back_what_it_got() {
        let mut servers = empty();
        servers.name = String::from("Anna B.");
        servers.remember("[::1]:5000");
        servers.remember("example.org");
        servers.code = String::from("the league 2026");
        assert!(!servers.text().contains("league"));
        let mut again = empty();
        again.read(&servers.text());
        assert!(again.name == "Anna B." && again.last() == servers.last() && again.address == "example.org");
        assert!(again.text() == servers.text());
    }

    #[test]
    fn a_file_full_of_nonsense_does_no_harm() {
        let mut servers = empty();
        servers.address = String::from("mine");
        servers.remember("a");
        servers.read("rubbish\n[servers]\nserver 1 = not an address\nserver 2 = b:0\nserver 3 = A\nserver 4 = c\n\
            colour = red\n[player]\nname = \u{e4}\n[more]\nx = 1\n");
        assert!(servers.last() == ["a", "c"] && servers.address == "mine" && servers.player() == DRIVER);
        assert!(servers.text().contains("colour = red") && servers.text().contains("[more]"));
        servers.read(&"[".repeat(9999));
    }

    #[test]
    fn one_can_join_only_what_is_an_address() {
        let mut servers = empty();
        assert!(servers.why_not().unwrap().starts_with("Write"));
        servers.address = String::from("a b");
        assert!(servers.why_not().unwrap().starts_with("This can't be"));
        servers.address = String::from(" example.org:5000 ");
        assert!(servers.why_not().is_none());
    }
}
