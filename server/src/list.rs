//! `--keep-list`: keeps the list of servers that the game shows, as a file for a web server to hand out.
//!
//! It asks each server as a game does before it joins, every `AGAIN`, and only who answers is in the list. The official ones
//! it knows from the start. All others announce themselves, by `listed` in their `server.txt`. It asks these from another
//! port than the one that they have written to. So a server behind a router that lets nobody in doesn't answer, and players
//! don't see one that they can't join.
//!
//! **It trusts nothing that arrives.** What it asks with is a number that only it can make for that address, so it remembers
//! nothing of anybody who hasn't answered. And since every server answers such a question, the answer also says whether that
//! one wants to be in the list. So nobody can put somebody else's server into it.

use std::net::IpAddr;
use std::thread::sleep;
use std::time::{Duration, Instant};

use host::Address;
use link::{place_of, Port};
use wire::{is_announcement, write_list, Listed, ToPlayer, ToServer, MOST_BYTES};

use super::address;
use super::log::{say, Log};

/// In microseconds.
const SECOND: u64 = 1_000_000;
/// Between two questions to a server.
const AGAIN: u64 = 15 * SECOND;
/// The same for an official one that doesn't answer, such as one that has just begun anew.
const AGAIN_SOON: u64 = 2 * SECOND;
/// Whoever hasn't answered for so long isn't there any more. Three answers may get lost.
const PATIENCE: u64 = 50 * SECOND;
/// The number in a question is good for this time, and up to twice as long.
const WINDOW: u64 = 10 * SECOND;
/// Between two looks at whether the file has to change.
const WRITES: u64 = 2 * SECOND;
const MOST_OTHERS: usize = 300;
/// Of one `customer`.
const MOST_PER_CUSTOMER: usize = 8;
/// Questions to strangers in a second. Anybody can write somebody else's address on an announcement, and each of these has
/// 1200 bytes. Who is in the list already is asked anyway.
const MOST_QUESTIONS: usize = 500;
/// Of these to one customer, so that one computer can't use them all up.
const MOST_TO_CUSTOMER: usize = MOST_PER_CUSTOMER;
const MOST_AT_ONCE: usize = 1000;
const NAP: Duration = Duration::from_millis(20);

/// What the owner of the list wants.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wish {
    /// The file to write.
    pub file: String,
    /// As players join them. They run on this computer, and each has a port of its own.
    pub officials: Vec<String>,
    /// Whose servers stay out: an address without a port, which stands for all that the same `customer` has.
    pub refused: Vec<IpAddr>,
    /// For tests: takes servers from any address, also of this network.
    pub is_near: bool,
}

struct Known {
    address: Address,
    /// As players join an official one.
    official: Option<String>,
    asked: Option<u64>,
    heard: u64,
    shown: Option<Listed>,
}

/// The list without its sockets and its clock.
struct List {
    secret: [u64; 2],
    wish: Wish,
    known: Vec<Known>,
    packets: Vec<(Address, Vec<u8>)>,
    /// The second in which it last asked a stranger, and whom it asked in that one.
    second: u64,
    strangers: Vec<[u8; 16]>,
}

impl List {
    fn new(wish: Wish, secret: [u64; 2]) -> Result<List, String> {
        let mut known = Vec::new();
        for name in &wish.officials {
            let place = place_of(name, link::USUAL_PORT)?;
            known.push(Known { address: here(place.port), official: Some(format!("{}:{}", place.host, place.port)), asked: None, heard: 0, shown: None });
        }
        Ok(List { secret, wish, known, packets: Vec::new(), second: 0, strangers: Vec::new() })
    }

    fn ask(&mut self, now: u64, to: Address) {
        let hello = ToServer::Hello { number: to.stamp(self.secret, now / WINDOW), version: String::from("list") };
        self.packets.push((to, hello.write()));
    }

    /// Somebody wants to be in the list, perhaps.
    fn hear_announcement(&mut self, now: u64, from: Address, bytes: &[u8]) {
        let is_new = !self.known.iter().any(|known| known.address == from);
        if is_new && is_announcement(bytes) && self.takes(&from) {
            if self.second != now / SECOND {
                self.second = now / SECOND;
                self.strangers.clear();
            }
            let whose = customer(&from);
            let is_within = self.strangers.len() < MOST_QUESTIONS
                && self.strangers.iter().filter(|other| **other == whose).count() < MOST_TO_CUSTOMER;
            if is_within {
                self.strangers.push(whose);
                self.ask(now, from);
            }
        }
    }

    fn takes(&self, from: &Address) -> bool {
        let others = self.known.iter().filter(|known| known.official.is_none());
        let of_customer = others.clone().filter(|known| customer(&known.address) == customer(from)).count();
        (self.wish.is_near || is_public(from))
            && others.count() < MOST_OTHERS
            && of_customer < MOST_PER_CUSTOMER
            && !self.wish.refused.iter().any(|ip| customer(&address_of(*ip)) == customer(from))
    }

    fn hear_answer(&mut self, now: u64, from: Address, bytes: &[u8]) {
        let Some(ToPlayer::Proof(proof)) = ToPlayer::read(bytes) else { return };
        let window = now / WINDOW;
        let is_good = |window: u64| proof.number == from.stamp(self.secret, window);
        if !is_good(window) && !(window > 0 && is_good(window - 1)) {
            return;
        }
        let at = self.known.iter().position(|known| known.address == from);
        let official = at.and_then(|at| self.known[at].official.clone());
        let name = official.clone().unwrap_or(address::written(&from));
        if official.is_none() && !proof.is_listed {
            // It never wanted to be there, or has been started again and doesn't any more.
            self.known.retain(|known| known.address != from);
            return;
        }
        let Some(shown) = Listed::of(&proof, &name, official.is_some()) else { return };
        match at {
            Some(at) => (self.known[at].heard, self.known[at].shown) = (now, Some(shown)),
            // Several may have asked at once.
            None if self.takes(&from) => {
                self.known.push(Known { address: from, official: None, asked: Some(now), heard: now, shown: Some(shown) });
            }
            None => {}
        }
    }

    /// Asks whoever is due, and forgets who is gone.
    fn pass(&mut self, now: u64) {
        for known in &mut self.known {
            if now - known.heard > PATIENCE {
                known.shown = None;
            }
        }
        self.known.retain(|known| known.official.is_some() || known.shown.is_some());
        let is_due = |known: &&mut Known| known.asked.is_none_or(|asked| now - asked >= if known.shown.is_some() { AGAIN } else { AGAIN_SOON });
        let mut due = Vec::new();
        for known in self.known.iter_mut().filter(is_due) {
            known.asked = Some(now);
            due.push(known.address);
        }
        for to in due {
            self.ask(now, to);
        }
    }

    /// The official ones first, in their own order, and then those with the most players.
    fn text(&self) -> String {
        let mut shown: Vec<Listed> = self.known.iter().filter_map(|known| known.shown.clone()).collect();
        shown.sort_by_key(|server| if server.is_official { 0 } else { u8::MAX - server.players });
        write_list(&shown)
    }
}

/// An official one, which runs beside this.
fn here(port: u16) -> Address {
    let mut ip = [0; 16];
    (ip[10], ip[11], ip[12], ip[15]) = (255, 255, 127, 1);
    Address { ip, port }
}

/// Whether players from elsewhere can get there at all.
fn is_public(address: &Address) -> bool {
    let ip = &address.ip;
    if !address.is_ipv4() {
        return ip[0] & 0xe0 == 0x20;
    }
    match (ip[12], ip[13]) {
        (0 | 10 | 127 | 224..=255, _) | (192, 168) | (169, 254) => false,
        (172, second) => second & 0xf0 != 16,
        (100, second) => second & 0xc0 != 64,
        _ => true,
    }
}

/// What one customer of a network may have all to themselves: an IPv4 address, or the first 48 bits of an IPv6 one. A home
/// often has 56, but whoever rents a computer easily gets 48.
fn customer(address: &Address) -> [u8; 16] {
    let mut ip = address.ip;
    if !address.is_ipv4() {
        ip[6..].fill(0);
    }
    ip
}

fn address_of(ip: IpAddr) -> Address {
    let six = match ip {
        IpAddr::V4(four) => four.to_ipv6_mapped(),
        IpAddr::V6(six) => six,
    };
    Address { ip: six.octets(), port: 0 }
}

/// The web server never sees a half of it.
fn save(path: &str, text: &str) -> Result<(), String> {
    let new = format!("{path}.new");
    std::fs::write(&new, text).and_then(|()| std::fs::rename(&new, path)).map_err(|error| format!("{path}: {error}"))
}

pub fn keep(wish: Wish, port: u16) -> Result<(), String> {
    let (door, asker) = (Port::open(port)?, Port::open(0)?);
    let mut list = List::new(wish.clone(), [link::secret(), link::secret()])?;
    let mut log = Log::default();
    log.write(&format!("the list of servers is open on UDP port {} and goes to {}", door.number(), wish.file));
    let start = Instant::now();
    let clock = || start.elapsed().as_micros() as u64;
    let mut bytes = [0; MOST_BYTES + 1];
    let mut written: Option<String> = None;
    let mut looked = 0;
    loop {
        for _ in 0..MOST_AT_ONCE {
            let Some((length, from)) = door.receive(&mut bytes) else { break };
            list.hear_announcement(clock(), address::of(&from), &bytes[..length]);
        }
        for _ in 0..MOST_AT_ONCE {
            let Some((length, from)) = asker.receive(&mut bytes) else { break };
            list.hear_answer(clock(), address::of(&from), &bytes[..length]);
        }
        let now = clock();
        list.pass(now);
        for (to, bytes) in list.packets.drain(..) {
            asker.send(&address::to(&to), &bytes);
        }
        // The official ones have answered before the first look. All others come back with their next announcement.
        if now - looked >= WRITES {
            looked = now;
            let text = list.text();
            if written.as_ref() != Some(&text) {
                match save(&wish.file, &text) {
                    Ok(()) => written = Some(text),
                    // It tries again, and whoever reads the file meanwhile has the last one.
                    Err(message) => say(&message),
                }
            }
        }
        sleep(NAP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wire::{announcement, read_list, Proof};

    const SECRET: [u64; 2] = [1, 2];

    fn at(last: u8, port: u16) -> Address {
        let mut ip = here(port).ip;
        (ip[12], ip[13], ip[14], ip[15]) = (93, 184, 216, last);
        Address { ip, port }
    }

    fn list() -> List {
        let wish = Wish { officials: vec![String::from("home.example:47801")], refused: vec!["93.184.216.9".parse().unwrap(), "2001:db8:5::1".parse().unwrap()], ..Wish::default() };
        List::new(wish, SECRET).unwrap()
    }

    fn answer(question: &[u8], name: &str, players: u8) -> Vec<u8> {
        answer_of(question, name, players, true)
    }

    fn answer_of(question: &[u8], name: &str, players: u8, is_listed: bool) -> Vec<u8> {
        let Some(ToServer::Hello { number, .. }) = ToServer::read(question) else { panic!("no question") };
        let (car, track) = (String::from("gt3"), String::from("rabenkamm"));
        ToPlayer::Proof(Proof {
            number, version: String::from("v"), content: 1, car, track, name: String::from(name), players, most_players: 12, proof: 1, minute: 900, is_listed,
        })
        .write()
    }

    /// Everybody of these answers what they are asked.
    fn answered(list: &mut List, now: u64, there: &[(Address, &str, u8)]) {
        for (to, question) in std::mem::take(&mut list.packets) {
            if let Some((_, name, players)) = there.iter().find(|(address, ..)| *address == to) {
                list.hear_answer(now, to, &answer(&question, name, *players));
            }
        }
    }

    fn names(list: &List) -> Vec<String> {
        read_list(&list.text()).unwrap().into_iter().map(|server| format!("{} {}", server.address, server.name)).collect()
    }

    #[test]
    fn who_answers_is_in_the_list_and_who_stops_is_not() {
        let mut list = list();
        let there = [(here(47801), "Home", 0), (at(1, 5), "Few", 1), (at(2, 6), "Many", 7)];
        list.pass(0);
        for (address, ..) in &there[1..] {
            list.hear_announcement(0, *address, &announcement());
        }
        assert!(names(&list).is_empty(), "nobody has answered yet");
        answered(&mut list, 1, &there);
        assert_eq!(names(&list), ["home.example:47801 Home", "93.184.216.2:6 Many", "93.184.216.1:5 Few"]);
        assert!(read_list(&list.text()).unwrap().iter().map(|server| server.is_official).eq([true, false, false]));
        for step in 1..20 {
            list.pass(step * 5 * SECOND);
            answered(&mut list, step * 5 * SECOND, &there[..2]);
        }
        assert_eq!(names(&list), ["home.example:47801 Home", "93.184.216.1:5 Few"]);
        for step in 20..40 {
            list.pass(step * 5 * SECOND);
            list.packets.clear();
        }
        assert!(names(&list).is_empty() && list.known.len() == 1, "the official one is asked for ever");
    }

    #[test]
    fn nobody_gets_in_without_hearing_the_question() {
        let mut list = list();
        list.hear_announcement(0, at(1, 5), &announcement());
        let (_, question) = list.packets.pop().unwrap();
        // From another address or port, too late, or never asked.
        list.hear_answer(1, at(2, 5), &answer(&question, "Thief", 1));
        list.hear_answer(1, at(1, 6), &answer(&question, "Thief", 1));
        list.hear_answer(3 * WINDOW, at(1, 5), &answer(&question, "Late", 1));
        list.hear_answer(1, at(3, 5), &answer(&ToServer::Hello { number: 7, version: String::new() }.write(), "Guess", 1));
        assert!(names(&list).is_empty() && list.known.len() == 1);
        list.hear_answer(1, at(1, 5), &answer(&question, "Anna", 1));
        assert_eq!(names(&list), ["93.184.216.1:5 Anna"]);
    }

    /// Every server answers who asks it, so somebody could announce one that only friends are to know.
    #[test]
    fn who_does_not_want_to_be_there_is_not() {
        let mut list = list();
        list.hear_announcement(0, at(1, 5), &announcement());
        let (_, question) = list.packets.pop().unwrap();
        list.hear_answer(1, at(1, 5), &answer_of(&question, "Private", 1, false));
        assert!(names(&list).is_empty() && list.known.len() == 1);
        // And one that did, until it was started again.
        list.hear_answer(1, at(1, 5), &answer(&question, "Anna", 1));
        assert_eq!(names(&list).len(), 1);
        list.hear_answer(2, at(1, 5), &answer_of(&question, "Anna", 1, false));
        assert!(names(&list).is_empty() && list.known.len() == 1);
        // The official ones are there by another way.
        list.pass(3);
        let (_, question) = list.packets.pop().unwrap();
        list.hear_answer(3, here(47801), &answer_of(&question, "Home", 1, false));
        assert_eq!(names(&list), ["home.example:47801 Home"]);
    }

    #[test]
    fn nobody_makes_it_flood_others() {
        let mut list = list();
        // One that never answers leaves room for others.
        for port in 1..2000 {
            list.hear_announcement(SECOND, at(1, port), &announcement());
        }
        assert_eq!(list.packets.len(), MOST_TO_CUSTOMER);
        list.hear_announcement(SECOND, at(2, 5), &announcement());
        assert_eq!(list.packets.len(), MOST_TO_CUSTOMER + 1);
        for i in 0..2000u16 {
            let mut from = at(i as u8, 5);
            from.ip[14] = (i >> 8) as u8;
            list.hear_announcement(SECOND, from, &announcement());
        }
        assert_eq!(list.packets.len(), MOST_QUESTIONS);
        list.hear_announcement(2 * SECOND, at(1, 5), &announcement());
        assert_eq!(list.packets.len(), MOST_QUESTIONS + 1);
    }

    #[test]
    fn some_are_never_asked() {
        let mut list = list();
        let mut asks = |from: Address, bytes: &[u8]| {
            list.hear_announcement(0, from, bytes);
            std::mem::take(&mut list.packets).len()
        };
        assert_eq!(asks(at(1, 5), &announcement()), 1);
        assert_eq!(asks(at(1, 5), &announcement()[..40]), 0);
        assert_eq!(asks(at(9, 5), &announcement()), 0, "refused");
        for near in [[10, 0, 0, 1], [127, 0, 0, 1], [172, 20, 0, 1], [192, 168, 1, 1], [100, 64, 0, 1], [169, 254, 1, 1], [0, 0, 0, 0]] {
            let mut from = here(5);
            from.ip[12..].copy_from_slice(&near);
            assert_eq!(asks(from, &announcement()), 0, "{near:?}");
        }
        let six = |first: u8| Address { ip: [first, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1], port: 5 };
        let refused = address::of(&"[2001:db8:5:77::9]:5".parse().unwrap());
        assert_eq!(asks(refused, &announcement()), 0, "of somebody who is refused");
        assert_eq!((asks(six(0x20), &announcement()), asks(six(0xfe), &announcement()), asks(six(0), &announcement())), (1, 0, 0));
    }

    /// One computer can't fill the list, and neither can all together.
    #[test]
    fn there_is_only_so_much_room() {
        let mut list = list();
        for port in 1..=20 {
            list.hear_announcement(0, at(1, port), &announcement());
        }
        let all: Vec<(Address, &str, u8)> = (1..=20).map(|port| (at(1, port), "Anna", 1)).collect();
        answered(&mut list, 1, &all);
        assert_eq!(names(&list).len(), MOST_PER_CUSTOMER);
        // With an address of its own for each.
        for i in 0..20 {
            let mut from = address::of(&"[2001:db8:7::1]:5".parse().unwrap());
            from.ip[7] = i;
            list.hear_announcement(1, from, &announcement());
            answered(&mut list, 1, &[(from, "Clara", 1)]);
        }
        assert_eq!(names(&list).len(), 2 * MOST_PER_CUSTOMER);
        for i in 0..1000u16 {
            let mut from = at(i as u8, 5);
            from.ip[14] = (i >> 8) as u8;
            list.hear_announcement((2 + i as u64 / 400) * SECOND, from, &announcement());
            answered(&mut list, (2 + i as u64 / 400) * SECOND, &[(from, "Berta", 1)]);
        }
        assert_eq!(list.known.len(), MOST_OTHERS + 1);
        // All of them fit into the file, whatever they say of themselves.
        let long = "x".repeat(wire::MOST_TEXT);
        for known in &mut list.known {
            let shown = Listed { is_official: false, address: "x".repeat(47), version: long.clone(), car: long.clone(), track: long.clone(), minute: 1439, players: 12, most_players: 12, name: long.clone() };
            known.shown = Some(shown);
        }
        assert_eq!(names(&list).len(), MOST_OTHERS + 1);
    }
}
