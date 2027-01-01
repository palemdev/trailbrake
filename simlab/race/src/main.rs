//! Races without a picture. Run it at the top of the repository.
//!
//!     races [--threads N] [car NAME] ...  optional `--threads N` sets worker count (default: cores - 2);
//!                                         `car NAME` uses `content/cars/NAME.car` on the Falkenbruchring, or
//!                                         `NAME@TRACK` on another track that it has practised.
//!                                         `hashes` and `rules` have cars and a track of their own
//!     races [car NAME] with-rules ...     `limits`, `starts`, `chase` or `lapping` with the rules on. In
//!                                         `rude`, others drive through most of those cars then
//!     races lapping [RACES [SEED]] [trace]
//!                                         whether slow opponents let somebody past who laps them, by the limits of
//!                                         docs/RACE-RULES.md, which only races with the rules on have to keep
//!     races whole CARS LAPS SEED [FILE]   a race from the grid to the end, with a person who doesn't look out for others.
//!                                         It is recorded, into the file if there is one, and has to play back.
//!     races play FILE [SEAT FROM TO] [TRACK]
//!                                         such a file, or one of the game's, on the real track or the one of this file.
//!                                         With a seat, it tells what this opponent does and why, between these times in s
//!     races line TRACK                    writes a line beside this file that is only calculated, for tests with opponents
//!     races check                         some short races, whose results have to make sense
//!     races hashes [judged]               what two compilers or two systems have to agree on. `judged` are the two
//!                                         races with the rules on
//!     races rules check|write             whether opponents, rules and judge are as before; `write` puts what they are now
//!                                         into `racecraft::RULES` and `JUDGE`, and older recordings of races can't be played
//!                                         any more, or only those with the rules on
//!     races limits RACES LAPS SEED... [trace] [--fail-fast]
//!                                         twelve cars against the limits of docs/M4-OPPONENTS.md. One is a stranger, who
//!                                         drives otherwise and doesn't look to the side. With several seeds, so many races
//!                                         from each are judged together. `trace` tells of each hard contact, and where
//!                                         an opponent left the road or hit a wall; `--fail-fast` stops a sweep as soon as
//!                                         a single race or group guarantees a broken limit
//!     races starts [COUNT]                whether opponents get away from the grid as a person at full throttle does, and
//!                                         how many places they lose to an attacker by the third bend, over so many starts
//!     races chase RACES [trace]           whether a car whose own lap is 3% quicker gets past another one. `trace` tells of each
//!                                         contact above 1 m/s
//!     races strangers [COUNT [FROM]] [trace]
//!                                         three opponents come up behind somebody who brakes early, or who drives back onto
//!                                         the road in front of them: how hard they hit each other. FROM is the first trial
//!     races pack [RACES [SEED]] [trace]   twelve opponents from the grid and no person: how much time each loses to the others.
//!                                         `trace` tells of each contact above 1 m/s
//!     races fight [RACES [SEED]] [WAY...] [trace]
//!                                         eleven opponents of strength 100 and a person who is as quick as the best of them and
//!                                         begins last, and one who is a little slower and begins third: which places they
//!                                         win and lose, how much the opponents slow down for them, and the contacts. A WAY is
//!                                         a file with the places of a recorded drive, as in `Skill::recorded`: then somebody
//!                                         drives that way from the last place, and doesn't give way to those beside them
//!     races duel [few|KIND] [from TURN] [long]
//!                                         one opponent against one other car, from close starts at speed: whether it presses,
//!                                         gets past, holds its place and drives fairly, as docs/RACECRAFT.md wants. TURN is
//!                                         the first start, 0 without it, and a `long` one lasts three laps
//!     races duel trace KIND SHARE TURN    one of them, with what the opponent does and why every 0.1 s
//!     races rude [COUNT] [trace]          one that brakes hard, stands on the line, comes the wrong way, and weaves. `trace`
//!                                         tells of each hit
//!     races pileup [trace]                people stand across the road in the tight bends of a street, opponents come, and then
//!                                         the people ask to be put back: how hard they hit each other, and when all are past
//!     races slope                         whether an opponent keeps off one that brakes hard ahead of it, on the level, downhill
//!                                         and uphill
//!     races judge [--few]                 the judge of `sim/stewards` against drivers who are to blame, and against traps in
//!                                         which nobody is, by the limits of docs/RACE-RULES.md
//!     races clean [COUNT [CAR]]           how often the judge would be wrong if clean drivers had been off the road, and which gains
//!                                         it would find, over so many races. With a car, three people drive that one in
//!                                         each race, among opponents in theirs
//!     races judged FILE...                what the judge says of recorded races, and which places were won off the road,
//!                                         which the game doesn't say
//!     races points [RACES [LAPS [SEED]]] [trace]
//!                                         the incident points of docs/PENALTIES.md, in so many races of eleven opponents and
//!                                         a stranger. No opponent may reach the limit. `trace` tells of each
//!     races points FILE...                the same for recorded races
//!     races points back [--tune]          in the trials of `judge`: whom it would spare if who is hit from behind got none, unless
//!                                         they had braked or lifted without a need
//!     races stalls [COUNT]                what somebody wins who fakes a stalled connection, over so many races
//!     races ticks                         how long a tick with twelve cars takes, with the rules off and on, if the computer has
//!                                         nothing else to do

mod attacker;
mod clean;
mod duel;
mod fight;
mod judge;
mod lapping;
mod limits;
mod pack;
mod pileup;
mod places;
mod points;
mod rude;
mod rules;
mod slope;
mod stalls;
mod starts;
mod strangers;
mod watch;
mod whole;

fn main() -> std::process::ExitCode {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let mut choice = whole::Choice { car: String::from("roadster"), has_rules: false };
    let mut has_car = false;
    loop {
        if words.first().is_some_and(|word| word == "--threads") {
            match words.get(1).and_then(|word| word.parse::<u32>().ok()) {
                Some(n) if n > 0 => limits::set_threads(n),
                _ => {
                    eprintln!("races: --threads expects a positive integer");
                    return std::process::ExitCode::FAILURE;
                }
            }
            words.drain(..2);
        } else if words.first().is_some_and(|word| word == "car") && words.len() > 1 {
            choice.car = words[1].clone();
            words.drain(..2);
            has_car = true;
        } else if words.first().is_some_and(|word| word == "with-rules") {
            words.remove(0);
            choice.has_rules = true;
        } else {
            break;
        }
    }
    const WITH_RULES: [&str; 4] = ["limits", "starts", "chase", "lapping"];
    let is_with_rules = words.first().is_some_and(|word| WITH_RULES.contains(&word.as_str()));
    let done = match words.first().map(|word| word.as_str()) {
        _ if choice.has_rules && !is_with_rules => Err(String::from("only some can be `with-rules`: see src/main.rs")),
        Some("lapping") => lapping::lapping(&choice, &words[1..]),
        Some("whole") => whole::whole(&choice, &words[1..]),
        Some("play") => whole::play(&choice, &words[1..]),
        Some("line") => whole::line(&choice, &words[1..]),
        Some("chase") => rude::chase(&choice, &words[1..]),
        Some("starts") => starts::starts(&choice, &words[1..]),
        Some("pack") => pack::pack(&choice, &words[1..]),
        Some("fight") => fight::fight(&choice, &words[1..]),
        Some("duel") => duel::duel(&choice, &words[1..]),
        Some("rude") => rude::rude(&choice, &words[1..]),
        Some("pileup") => pileup::pileup(&choice, &words[1..]),
        Some("slope") => slope::slope(&choice),
        Some("strangers") => strangers::strangers(&choice, &words[1..]),
        Some("judge") => judge::judge(&choice, &words[1..]),
        Some("clean") => clean::clean(&choice, &words[1..]),
        Some("judged") => judge::judged(&choice, &words[1..]),
        Some("points") => points::points(&choice, &words[1..]),
        Some("stalls") => stalls::stalls(&choice, &words[1..]),
        Some("ticks") => limits::ticks(&choice),
        Some("limits") => limits::limits(&choice, &words[1..]),
        Some("check") => whole::check(&choice),
        Some("hashes" | "rules") if has_car => Err(String::from("`hashes` and `rules` have cars of their own")),
        Some("hashes") => rules::hashes(&words[1..]),
        Some("rules") => rules::rules(&words[1..]),
        _ => Err(String::from("see src/main.rs")),
    };
    match done {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("races: {message}");
            std::process::ExitCode::FAILURE
        }
    }
}
