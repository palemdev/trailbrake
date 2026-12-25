//! One player: a socket, the player's side of the connection, and the AI driver.

use std::fmt;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use car_file::Garage;
use driver::{Course, Driver, Hands, Limits, Plan, PractisedLine};
use guest::{Guest, Request, Stage, To};
use link::{Line, Place};
use tb_types::{Aids, DT};
use track::Track;
use wire::{Phase, MOST_BYTES};

pub struct World {
    pub content: u64,
    pub garage: Garage,
    pub track: Arc<Track>,
    pub course: Course,
    pub limits: Limits,
    pub line: PractisedLine,
}

/// Steps of the other cars between two looks at the socket.
const WORK: usize = 40;
/// And for each tick, as in the game. With less, a busy computer never catches up, and no correction arrives.
const WORK_A_TICK: usize = 6;
/// Whoever is slower than this in m/s for so many ticks is put back.
const CRAWL: f64 = 2.0;
const PATIENCE: u32 = 5000;

#[derive(Default)]
pub struct Report {
    name: String,
    end: String,
    is_online: bool,
    /// How often the connection was lost.
    lost: u32,
    /// In km.
    driven: f64,
    laps: u32,
    races: u32,
    put_back: u32,
    corrections: u64,
    /// In m.
    largest: f64,
    /// In bytes a second.
    sent: f64,
    received: f64,
    /// The longest time between two looks at the clock, in ms. If it is long, this computer was busy.
    longest: f64,
    /// The most ticks that others were carried on.
    carried: u64,
}

impl Report {
    pub const HEAD: &'static str =
        "player    end      lost   km  laps races back corrected  at most  kB/s out  in  longest pause  carried";

    /// A correction is no fault, since cars touch and packets come late. But a car is never far off.
    pub fn is_good(&self) -> bool {
        self.is_online && self.lost == 0 && self.driven > 0.1 && self.largest < 5.0
    }
}

impl fmt::Display for Report {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            to,
            "{:9} {:8} {:4} {:5.1} {:4} {:5} {:4} {:9} {:7.2} m {:7.1} {:4.0} {:8.1} ms {:6} ms",
            self.name,
            self.end,
            self.lost,
            self.driven,
            self.laps,
            self.races,
            self.put_back,
            self.corrections,
            self.largest,
            self.sent / 1000.0,
            self.received / 1000.0,
            self.longest,
            self.carried
        )
    }
}

fn plan_of(world: &World, number: usize) -> Plan {
    let mut plan = world.line.plan(&world.course, &world.limits, 0.86 + 0.01 * (number % 8) as f64);
    plan.pace(&world.limits);
    plan
}

fn work(guest: &mut Guest, most: usize) {
    for _ in 0..most {
        if !guest.work() {
            break;
        }
    }
}

pub fn play(world: &World, place: &Place, number: usize, time: Duration, is_ready: bool, sees_others: bool) -> Result<Report, String> {
    let line = Line::open(place)?;
    let version = std::env::var("CROWD_VERSION").unwrap_or(String::from("development"));
    let name = format!("Robot {}", number + 1);
    let request = Request { name: name.clone(), version, content: world.content, setup: [None; 8] };
    let start = Instant::now();
    let micros = || start.elapsed().as_micros() as u64;
    let common = guest::World { garage: world.garage.clone(), track: Arc::clone(&world.track) };
    let mut guest = Guest::new(request, common, link::secret(), 0);
    guest.watch(sees_others);
    let plan = plan_of(world, number);
    let info = sim::info(world.garage.car());
    let mut driver = Driver::new(&world.limits, &info, Hands::QUICK, DT);
    let mut report = Report { name, ..Report::default() };
    let mut bytes = [0; MOST_BYTES];
    let (mut before, mut stage, mut phase, mut last_lap, mut crawled) = (0, Stage::Asking, Phase::Empty, None, 0);
    while start.elapsed() < time {
        while let Some((length, from)) = line.receive(&mut bytes) {
            report.received += length as f64;
            guest.hear(micros(), from, &bytes[..length]);
        }
        let now = micros();
        report.longest = report.longest.max((now - before) as f64 / 1000.0);
        before = now;
        for _ in 0..guest.pass(now) {
            if guest.take_jump() {
                driver = Driver::new(&world.limits, &info, Hands::QUICK, DT);
                crawled = 0;
            }
            let mut input = driver.drive(&plan, guest.own());
            input.aids = Aids::ALL;
            guest.drive(&input);
            let speed = guest.own().body.velocity.length();
            report.driven += speed * DT / 1000.0;
            crawled = if speed < CRAWL && guest.has_car() && phase != Phase::Countdown { crawled + 1 } else { 0 };
            if crawled == PATIENCE {
                guest.put_back();
                report.put_back += 1;
                crawled = 0;
            }
            work(&mut guest, WORK_A_TICK);
        }
        guest.set_ready(is_ready);
        if guest.stage() != &stage {
            stage = guest.stage().clone();
            report.lost += (stage == Stage::Lost) as u32;
        }
        let new_phase = guest.board().map_or(Phase::Empty, |board| board.phase);
        report.races += (new_phase == Phase::Race && phase != Phase::Race) as u32;
        phase = new_phase;
        let last = guest.laps().last;
        report.laps += (last.is_some() && last != last_lap) as u32;
        last_lap = last;
        work(&mut guest, WORK);
        for (to, bytes) in guest.take_packets() {
            report.sent += bytes.len() as f64;
            line.send(if let To::One(i) = to { Some(i) } else { None }, &bytes);
        }
        report.carried = report.carried.max(guest.counts().carried);
        sleep(Duration::from_micros(700));
    }
    let seconds = start.elapsed().as_secs_f64();
    let counts = guest.counts();
    report.is_online = stage == Stage::Online;
    report.end = match stage {
        Stage::Online => String::from("online"),
        other => format!("{other:?}"),
    };
    (report.corrections, report.largest) = (counts.corrections, counts.largest);
    (report.sent, report.received) = (report.sent / seconds, report.received / seconds);
    guest.leave();
    for (to, bytes) in guest.take_packets() {
        line.send(if let To::One(i) = to { Some(i) } else { None }, &bytes);
    }
    Ok(report)
}
