//! The log, on the standard output. Each line has the time in UTC.
//!
//! Strangers can cause lines, so there are only so many in a minute.

use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use host::{Account, Against, Charge, Leaving, Measure, Note, What};
use tb_types::DT;
use wire::{Phase, Refusal};

use super::address::written;

/// If nobody reads it, that's no reason to stop.
pub fn say(text: &str) {
    let _ = writeln!(std::io::stdout(), "{text}");
}

/// Of a minute.
const MOST_LINES: u32 = 240;
const MOST_REFUSALS: u32 = 10;
/// Of what players can cause as often as they like, so that there is always room for the races and their results.
const MOST_COMINGS: u32 = 60;
/// They have room of their own, so that bad connections don't hide a ruling. All players share it, see [`is_worth_a_line`].
const MOST_STALLS: u32 = 30;
const MOST_UNRULED: u32 = 30;
const MOST_POINTS: u32 = 40;

#[derive(Default)]
pub struct Log {
    lines: u32,
    refusals: u32,
    comings: u32,
    stalls: u32,
    unruled: u32,
    points: u32,
    left_out: u64,
}

impl Log {
    pub fn write(&mut self, text: &str) {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        say(&format!("{} {text}", utc(seconds)));
    }

    pub fn note(&mut self, note: &Note) {
        if !is_worth_a_line(note) {
            return;
        }
        let mut others = 0;
        let (count, most) = match note {
            Note::Refused { .. } => (&mut self.refusals, MOST_REFUSALS),
            Note::Joined { .. }
            | Note::CameBack { .. }
            | Note::Away { .. }
            | Note::Left { .. }
            | Note::CasterJoined { .. }
            | Note::CasterBack { .. }
            | Note::CasterLeft { .. }
            | Note::Fault { .. } => (&mut self.comings, MOST_COMINGS),
            Note::Stall { .. } => (&mut self.stalls, MOST_STALLS),
            Note::OffRoad { account: Account { ruled: None, .. }, .. } => (&mut self.unruled, MOST_UNRULED),
            Note::Points { .. } => (&mut self.points, MOST_POINTS),
            _ => (&mut others, MOST_LINES),
        };
        if self.lines >= MOST_LINES || *count >= most {
            self.left_out += 1;
            return;
        }
        *count += 1;
        self.lines += 1;
        self.write(&words_of(note));
    }

    pub fn begin_minute(&mut self) {
        if self.left_out > 0 {
            self.write(&format!("{} more lines were left out", self.left_out));
        }
        *self = Log::default();
    }
}

/// Each stall says which one it is, so of many every fifth is enough, and one player takes little of the others' room.
fn is_worth_a_line(note: &Note) -> bool {
    !matches!(note, Note::Stall { count, .. } if *count > 5 && count % 5 != 0)
}

fn words_of(note: &Note) -> String {
    match note {
        Note::Joined { place, name, from } => format!("{name} joined at place {}, from {}", place + 1, written(from)),
        Note::CameBack { place, name } => format!("{name} is back at place {}", place + 1),
        Note::Away { place, name } => format!("{name} at place {} isn't heard any more, and the place is kept", place + 1),
        Note::Left { place, name, why } => {
            let why = match why {
                Leaving::Goodbye => "left",
                Leaving::Silent => "wasn't heard any more, and lost",
            };
            format!("{name} {why} place {}", place + 1)
        }
        Note::Refused { why, from } => {
            let why = match why {
                Refusal::Full => "the server is full",
                Refusal::TooManyFromHere => "too many come from there",
                Refusal::Name => "the name can't be shown",
                Refusal::CastersFull => "there is no free place to broadcast",
                Refusal::Code => "the code to broadcast is wrong",
                Refusal::TooManyCodes => "too many wrong codes come from there",
            };
            format!("refused {}: {why}", written(from))
        }
        Note::CasterJoined { name, from } => format!("{name} joined to broadcast, from {}", written(from)),
        Note::CasterBack { name } => format!("{name} is back to broadcast"),
        Note::CasterLeft { name, why: Leaving::Goodbye } => format!("{name} broadcasts no more"),
        Note::CasterLeft { name, why: Leaving::Silent } => format!("{name} wasn't heard any more, and broadcasts no more"),
        Note::Lap { name, ticks, is_valid } => {
            format!("{name} drove a lap in {}{}", lap_time(*ticks), if *is_valid { "" } else { ", which doesn't count" })
        }
        Note::Fault { name, tick } => format!("the physics gave up on the car of {name} at tick {tick}"),
        Note::OffRoad { name, account, lap } => off_road(name, account, *lap),
        Note::Stall { name, count } => format!("no input of {name} came in time for a while, so nobody steers the car: stall {count} in this race"),
        Note::Phase(phase) => String::from(match phase {
            Phase::Empty => "nobody is here",
            Phase::Practice => "practice begins",
            Phase::Qualifying => "qualifying begins",
            Phase::Countdown => "a race is about to begin",
            Phase::Race => "the race begins",
            Phase::Results => "the race is over",
        }),
        Note::Points { name, charge, other, metres, lap, total, limit } => {
            let Charge { time, what, points, .. } = charge;
            let why = match what {
                What::Contact { speed, .. } => format!("contact with {} at {speed:.1} m/s", other.as_deref().unwrap_or("somebody")),
                What::Wall { speed } => format!("hitting a wall at {speed:.1} m/s"),
                What::Lost => String::from("losing the car"),
                What::Off => String::from("leaving the road"),
            };
            // On the grid it is before the line.
            let number = (metres / lap).floor().max(0.0);
            format!(
                "{name} got {points} for {why}, {} into the race, lap {:.0} at {:.0} m: {total} of {limit} points",
                lap_time(*time),
                number + 1.0,
                metres - number * lap,
            )
        }
        Note::BlackFlag { name, points } => format!("BLACK FLAG for {name}, with {points} points"),
        Note::Result { position, name, laps, ticks, penalty, points, is_disqualified } => {
            let mut line = match ticks {
                Some(ticks) => format!("{position}. {name}, {laps} laps in {}", lap_time(*ticks)),
                None if *is_disqualified => format!("{position}. {name}, disqualified after {laps} laps"),
                None => format!("{position}. {name}, not finished after {laps} laps"),
            };
            if *penalty > 0 && ticks.is_some() {
                line.push_str(&format!(" and {penalty} s penalty"));
            }
            if *points > 0 {
                line.push_str(&format!(", {points} points"));
            }
            line
        }
        Note::Stalled { ticks } => format!("this computer stood still, and {ticks} ms were left out"),
    }
}

/// All that one needs to check afterwards what the judge said. Without a comparison, only a jump has a ruling. Its places are in m from the line, on the lap where it began.
fn off_road(name: &str, account: &Account, lap: f64) -> String {
    let Account { at, from, to, took, measure, is_excused, .. } = account;
    // On the grid it is before the line.
    let number = (from / lap).floor().max(0.0);
    let compared = match measure {
        Some(Measure { against, time, free }) => {
            let whose = match against {
                Against::CleanTimes => "the quickest clean times of the race",
                Against::Reference => "the reference lap",
            };
            format!("{time:.2} s by {whose}, so {:+.2} s gained, with {free:.2} s free", time - took)
        }
        None if *is_excused => String::from("excused by a hit or a yellow flag"),
        None => String::from("nothing to compare it with"),
    };
    let ruling = match account.ruled {
        Some(gained) => format!("RULING: gained {gained:.2} s{}", if measure.is_none() { " by a jump" } else { "" }),
        None => String::from("no ruling"),
    };
    format!(
        "{name} was off the road, {} into the race, lap {:.0} from {:.0} m to {:.0} m, in {took:.2} s: {compared}. {ruling}",
        lap_time(*at),
        number + 1.0,
        from - number * lap,
        to - number * lap,
    )
}

fn lap_time(ticks: u64) -> String {
    let seconds = ticks as f64 * DT;
    let minutes = (seconds / 60.0).floor();
    format!("{minutes}:{:06.3}", seconds - 60.0 * minutes)
}

/// `2026-12-24 18:05:09` for the seconds since 1970.
fn utc(seconds: u64) -> String {
    let (days, rest) = (seconds / 86400, seconds % 86400);
    // Years begin in March here, so that the leap day is the last one. An era has 400 of them.
    let days = days + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let date = day - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 { (month + 3, 0) } else { (month - 9, 1) };
    let year = era * 400 + year + next;
    format!("{year}-{month:02}-{date:02} {:02}:{:02}:{:02}", rest / 3600, rest / 60 % 60, rest % 60)
}

#[cfg(test)]
mod tests {
    use host::Address;

    use super::*;

    #[test]
    fn dates_are_right() {
        for (seconds, date) in [
            (0, "1970-01-01 00:00:00"),
            (951_782_399, "2000-02-28 23:59:59"),
            (951_782_400, "2000-02-29 00:00:00"),
            (1_709_251_200, "2024-03-01 00:00:00"),
            (1_798_131_909, "2026-12-24 17:05:09"),
            (4_107_542_400, "2100-03-01 00:00:00"),
        ] {
            assert_eq!(utc(seconds), date);
        }
    }

    #[test]
    fn a_lap_has_minutes_and_thousandths() {
        assert_eq!(lap_time(65_432), "1:05.432");
        assert_eq!(lap_time(0), "0:00.000");
        assert_eq!(lap_time(719_999), "11:59.999");
    }

    /// Somebody has to be able to work it out again.
    #[test]
    fn a_ruling_says_how_it_came_about() {
        let measure = Measure { against: Against::Reference, time: 7.0, free: 0.5 };
        let account =
            Account { at: 83_456, from: 4_100.4, to: 4_300.0, took: 6.1, measure: Some(measure), is_excused: false, is_long: true, ruled: Some(0.9) };
        let words = |account: Account| words_of(&Note::OffRoad { name: String::from("Anna"), account, lap: 4_000.0 });
        assert_eq!(
            words(account),
            "Anna was off the road, 1:23.456 into the race, lap 2 from 100 m to 300 m, in 6.10 s: \
             7.00 s by the reference lap, so +0.90 s gained, with 0.50 s free. RULING: gained 0.90 s"
        );
        let measure = Measure { against: Against::CleanTimes, time: 6.0, free: 0.5 };
        let lost = words(Account { from: -20.0, measure: Some(measure), ruled: None, ..account });
        assert!(lost.contains("lap 1 from -20 m") && lost.ends_with("6.00 s by the quickest clean times of the race, so -0.10 s gained, with 0.50 s free. no ruling"), "{lost}");
        assert!(words(Account { measure: None, ruled: None, ..account }).ends_with("nothing to compare it with. no ruling"));
        let jump = words(Account { measure: None, is_excused: true, ..account });
        assert!(jump.ends_with("excused by a hit or a yellow flag. RULING: gained 0.90 s by a jump"), "{jump}");
    }

    #[test]
    fn points_say_what_they_were_for() {
        let charge = Charge { number: 2, time: 83_456, what: What::Contact { other: 3, speed: 3.42 }, points: 4 };
        let words = |charge: Charge, other: Option<&str>| {
            let (name, other) = (String::from("Anna"), other.map(String::from));
            words_of(&Note::Points { name, charge, other, metres: 4_300.0, lap: 4_000.0, total: 6, limit: 25 })
        };
        assert_eq!(words(charge, Some("Ben")), "Anna got 4 for contact with Ben at 3.4 m/s, 1:23.456 into the race, lap 2 at 300 m: 6 of 25 points");
        assert!(words(Charge { what: What::Off, points: 1, ..charge }, None).starts_with("Anna got 1 for leaving the road, "));
        let result = |ticks: Option<u64>, penalty: u32, points: u32, is_disqualified: bool| {
            words_of(&Note::Result { position: 2, name: String::from("Anna"), laps: 3, ticks, penalty, points, is_disqualified })
        };
        assert_eq!(result(Some(65_432), 0, 0, false), "2. Anna, 3 laps in 1:05.432");
        assert_eq!(result(Some(65_432), 3, 6, false), "2. Anna, 3 laps in 1:05.432 and 3 s penalty, 6 points");
        assert_eq!(result(None, 3, 19, true), "2. Anna, disqualified after 3 laps, 19 points");
        assert_eq!(result(None, 3, 0, false), "2. Anna, not finished after 3 laps");
    }

    #[test]
    fn strangers_cannot_fill_the_log() {
        let mut log = Log::default();
        let from = Address { ip: [0; 16], port: 1 };
        for _ in 0..1000 {
            log.note(&Note::Refused { why: Refusal::Full, from });
        }
        assert_eq!((log.lines, log.left_out), (10, 990));
        // Nor can players who come and go.
        for _ in 0..500 {
            log.note(&Note::Joined { place: 1, name: String::from("Eve"), from });
            log.note(&Note::Left { place: 1, name: String::from("Eve"), why: Leaving::Goodbye });
            log.note(&Note::CasterJoined { name: String::from("Eve"), from });
            log.note(&Note::CasterLeft { name: String::from("Eve"), why: Leaving::Goodbye });
            log.note(&Note::CasterBack { name: String::from("Eve") });
        }
        assert_eq!((log.lines, log.left_out), (70, 990 + 2440));
        for _ in 0..1000 {
            log.note(&Note::Phase(Phase::Practice));
        }
        assert_eq!((log.lines, log.left_out), (240, 990 + 2440 + 830));
        log.begin_minute();
        // One player's stalls leave room for the others', and all of them for rulings.
        for count in 1..=20 {
            log.note(&Note::Stall { name: String::from("Eve"), count });
        }
        assert_eq!((log.lines, log.left_out), (8, 0));
        for _ in 0..1000 {
            log.note(&Note::Stall { name: String::from("Eve"), count: 1 });
        }
        assert_eq!((log.lines, log.left_out), (30, 978));
        let account =
            Account { at: 1, from: 0.0, to: 9.0, took: 1.0, measure: None, is_excused: false, is_long: true, ruled: None };
        for ruled in [None, Some(0.9)] {
            for _ in 0..40 {
                log.note(&Note::OffRoad { name: String::from("Eve"), account: Account { ruled, ..account }, lap: 4_000.0 });
            }
        }
        assert_eq!((log.lines, log.left_out), (100, 978 + 10));
        for number in 1..=50 {
            let charge = Charge { number, time: 1, what: What::Off, points: 1 };
            log.note(&Note::Points { name: String::from("Eve"), charge, other: None, metres: 9.0, lap: 4_000.0, total: number, limit: 25 });
        }
        assert_eq!((log.lines, log.left_out), (140, 978 + 20));
        log.begin_minute();
        assert_eq!((log.lines, log.left_out), (0, 0));
    }
}
