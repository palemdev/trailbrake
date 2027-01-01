//! The server's one loop: what has arrived, the ticks that are due, what is to be sent, and a short sleep.

use std::thread::sleep;
use std::time::{Duration, Instant};

use host::{Host, Settings, World};
use link::{Place, Port};
use wire::MOST_BYTES;

use super::address;
use super::announce::Announcer;
use super::log::Log;

/// So many packets at once, and then the cars have to go on, however many there are.
const MOST_AT_ONCE: usize = 4000;
/// In microseconds. While nobody drives, it only looks now and then whether somebody comes.
const IDLE: u64 = 20_000;
const MOST_SLEEP: u64 = 1000;
const MINUTE: u64 = 60_000_000;

/// `list` is who keeps the list of servers, if this one is to be in it.
pub fn serve(settings: Settings, world: World, port: u16, list: Option<Place>) -> Result<(), String> {
    let port = Port::open(port)?;
    let mut log = Log::default();
    log.write(&format!("\"{}\" is open on UDP port {}, version {}", settings.name, port.number(), world.version));
    let start = Instant::now();
    let clock = || start.elapsed().as_micros() as u64;
    let mut host = Host::new(settings, world, [link::secret(), link::secret()], clock());
    let mut bytes = [0; MOST_BYTES + 1];
    let mut minute = Minute::default();
    let mut announcer = list.map(Announcer::new);
    loop {
        for _ in 0..MOST_AT_ONCE {
            let Some((length, from)) = port.receive(&mut bytes) else { break };
            host.hear(clock(), address::of(&from), &bytes[..length]);
        }
        let before = clock();
        host.advance(before);
        for (to, bytes) in host.take_packets() {
            port.send(&address::to(&to), &bytes);
        }
        for note in host.take_notes() {
            log.note(&note);
        }
        if let Some(announcer) = &mut announcer {
            announcer.pass(before, &port, &mut log);
        }
        let now = clock();
        minute.longest = minute.longest.max(now - before);
        minute.busy += now - before;
        if now - minute.began >= MINUTE {
            minute.tell(&mut log, &mut host, now);
        }
        // A tick that is late already doesn't wait.
        let wait = host.due().map_or(IDLE, |due| due.saturating_sub(now).min(MOST_SLEEP));
        if wait > 0 {
            sleep(Duration::from_micros(wait));
        }
    }
}

/// In microseconds.
#[derive(Default)]
struct Minute {
    began: u64,
    /// What the ticks at once took at most, and all together.
    longest: u64,
    busy: u64,
}

impl Minute {
    /// Nothing is said if there was nothing.
    fn tell(&mut self, log: &mut Log, host: &mut Host, now: u64) {
        let time = now - self.began;
        let counts = host.take_counts();
        if counts.ticks > 0 {
            log.write(&format!(
                "the last minute: {} players, {} broadcasting, {} ticks, {:.0}% of the time busy, at most {:.1} ms at once, {} inputs too late",
                host.player_count(),
                host.caster_count(),
                counts.ticks,
                self.busy as f64 / time as f64 * 100.0,
                self.longest as f64 / 1000.0,
                counts.late,
            ));
        }
        let dropped = counts.damaged + counts.too_many + counts.strange;
        if dropped > 0 {
            log.write(&format!(
                "dropped {dropped} packets: {} damaged, {} too many, {} from strangers",
                counts.damaged, counts.too_many, counts.strange
            ));
        }
        log.begin_minute();
        *self = Minute { began: now, ..Minute::default() };
    }
}
