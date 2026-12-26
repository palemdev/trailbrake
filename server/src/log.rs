//! The log, on the standard output. Each line has the time in UTC.
//!
//! Strangers can cause lines, so there are only so many in a minute.

use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use host::{Leaving, Note};
use tb_types::DT;
use wire::{Phase, Refusal};

use super::address::written;

/// If nobody reads it, that's no reason to stop.
pub fn say(text: &str) {
    let _ = writeln!(std::io::stdout(), "{text}");
}

/// Of a minute.
const MOST_LINES: u32 = 200;
const MOST_REFUSALS: u32 = 10;
/// Of what players can cause as often as they like, so that there is always room for the races and their results.
const MOST_COMINGS: u32 = 60;

#[derive(Default)]
pub struct Log {
    lines: u32,
    refusals: u32,
    comings: u32,
    left_out: u64,
}

impl Log {
    pub fn write(&mut self, text: &str) {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        say(&format!("{} {text}", utc(seconds)));
    }

    pub fn note(&mut self, note: &Note) {
        let is_refusal = matches!(note, Note::Refused { .. });
        let is_coming = matches!(
            note,
            Note::Joined { .. } | Note::CameBack { .. } | Note::Away { .. } | Note::Left { .. } | Note::Fault { .. }
        );
        let is_full = (is_refusal && self.refusals >= MOST_REFUSALS) || (is_coming && self.comings >= MOST_COMINGS);
        if self.lines >= MOST_LINES || is_full {
            self.left_out += 1;
            return;
        }
        self.lines += 1;
        self.refusals += is_refusal as u32;
        self.comings += is_coming as u32;
        self.write(&words_of(note));
    }

    pub fn begin_minute(&mut self) {
        if self.left_out > 0 {
            self.write(&format!("{} more lines were left out", self.left_out));
        }
        *self = Log::default();
    }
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
            };
            format!("refused {}: {why}", written(from))
        }
        Note::Lap { name, ticks, is_valid } => {
            format!("{name} drove a lap in {}{}", lap_time(*ticks), if *is_valid { "" } else { ", which doesn't count" })
        }
        Note::Fault { name, tick } => format!("the physics gave up on the car of {name} at tick {tick}"),
        Note::Phase(phase) => String::from(match phase {
            Phase::Empty => "nobody is here",
            Phase::Practice => "practice begins",
            Phase::Countdown => "a race is about to begin",
            Phase::Race => "the race begins",
            Phase::Results => "the race is over",
        }),
        Note::Result { position, name, laps, ticks } => match ticks {
            Some(ticks) => format!("{position}. {name}, {laps} laps in {}", lap_time(*ticks)),
            None => format!("{position}. {name}, not finished after {laps} laps"),
        },
        Note::Stalled { ticks } => format!("this computer stood still, and {ticks} ms were left out"),
    }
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
        }
        assert_eq!((log.lines, log.left_out), (70, 990 + 940));
        for _ in 0..1000 {
            log.note(&Note::Phase(Phase::Practice));
        }
        assert_eq!((log.lines, log.left_out), (200, 990 + 940 + 870));
        log.begin_minute();
        assert_eq!((log.lines, log.left_out), (0, 0));
    }
}
