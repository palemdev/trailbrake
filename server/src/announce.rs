//! Tells whoever keeps the list of servers that this one is there, if `server.txt` says that it is to be in it.

use std::net::SocketAddrV6;

use link::{Lookup, Place, Port};
use wire::announcement;

use super::log::Log;

/// In microseconds.
const MINUTE: u64 = 60_000_000;
/// The name of the list may lead to another computer one day.
const LOOKS_UP: u64 = 60 * MINUTE;

pub struct Announcer {
    list: Place,
    lookup: Option<Lookup>,
    looked_up: Option<u64>,
    to: Option<SocketAddrV6>,
    sent: Option<u64>,
}

impl Announcer {
    pub fn new(list: Place) -> Announcer {
        Announcer { list, lookup: None, looked_up: None, to: None, sent: None }
    }

    /// Once per round of the loop. It never waits.
    pub fn pass(&mut self, now: u64, port: &Port, log: &mut Log) {
        if self.lookup.is_none() && self.looked_up.is_none_or(|before| now - before >= LOOKS_UP) {
            (self.lookup, self.looked_up) = (Some(Lookup::start(self.list.clone())), Some(now));
        }
        if let Some(found) = self.lookup.as_ref().and_then(Lookup::take) {
            self.lookup = None;
            match found {
                Ok(line) => self.to = line.main(),
                // The one that it had before is still good, and otherwise it looks again in a minute.
                Err(message) => {
                    log.write(&format!("the list of servers: {message}"));
                    if self.to.is_none() {
                        self.looked_up = Some(now.saturating_sub(LOOKS_UP - MINUTE));
                    }
                }
            }
        }
        if let Some(to) = self.to.filter(|_| self.sent.is_none_or(|sent| now - sent >= MINUTE)) {
            self.sent = Some(now);
            port.send(&to, &announcement());
        }
    }
}
