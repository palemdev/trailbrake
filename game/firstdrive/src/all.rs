//! The first minutes of a new player: a whole lap along the line, then one hairpin, and then the same against ghosts. Each new
//! thing is explained before it happens.
//!
//! It says which start it wants, hears how each attempt went, and has the words for the display. It drives nothing and knows
//! no window. Each start is an exercise that the computer's driver makes, whose drive is the ghost.
//! docs/ONBOARDING.md has the reasons. The numbers are first guesses, until newcomers have been watched.

mod cards;
mod follow;
mod lap;
#[cfg(test)]
mod tests;

pub use cards::{Card, CardWords};
pub use follow::{Follow, Seen};
pub use lap::{Lap, Road};

use exercise::{Braking, End, Mark, Outcome, Reason};
use tb_types::{Source, DT, KMH_PER_M_S};

/// What all of it is driven on, by the names of the files.
pub const TRACK: &str = "falkenbruch";
pub const CAR: &str = "roadster";
/// The corner of the second and third part, for a page.
pub const CORNER: &str = "Köhlerkehre";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Once round from a rolling start, with the whole line on the road. The start alone is an exercise.
    Lap,
    /// Getting round the hairpin.
    Corner,
    /// The same against ghosts, each a little quicker than the one before.
    Ghosts,
}

/// A start of an exercise, for the computer's driver to make.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wanted {
    /// Along the track in m, from where the player gets the car to where the attempt ends.
    pub place: f64,
    pub end: f64,
    /// In m/s, as the player gets the car.
    pub speed: f64,
    /// The ghost's, in `PACES`.
    pub pace: usize,
}

/// One of the computer's paces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// Of the tyres' grip that it uses. They are those of the racing line on the road, in the same order.
    pub share: f64,
    /// Its lowest speed in the hairpin in km/h, as measured with `game/firstdrive/lab`.
    pub lowest: f64,
}

const fn pace(share: f64, lowest: f64) -> Pace {
    Pace { share, lowest }
}

pub const PACES: [Pace; 9] = [
    pace(0.3, 29.6),
    pace(0.4, 34.0),
    pace(0.5, 37.8),
    pace(0.6, 41.2),
    pace(0.7, 44.4),
    pace(0.8, 47.3),
    pace(0.88, 49.5),
    pace(0.94, 51.0),
    pace(1.0, 51.6),
];

/// The pace of the first two parts, whose braking zones a newcomer can follow.
const EASY: usize = 1;
/// Where the first lap begins, along the track in m, and where the piece ends that leads into it.
const LAP_START: f64 = 30.0;
const LAP_LEAD: f64 = 330.0;
/// The ghost sets off so many s before the player, who has to make that up until the end of the corner. So it is some 20 m ahead: close
/// enough to be seen well, and too far to fade.
pub const HEAD_START: f64 = 0.6;
/// The car rolls on for so many ticks more after an attempt than in other exercises, for the sentence.
pub const REST: u32 = 1500;
/// After so many attempts the second part ends.
const CORNER_TRIES: u32 = 8;
/// After so many the third part ends, beaten or not.
pub const GHOST_TRIES: u32 = 5;
/// Each time after so many failures, the next start is slower by so many km/h, but no more than so many times.
const FAILURES: u32 = 3;
const SLOWER: f64 = 20.0;
const MOST_CUTS: u32 = 2;
/// Whoever beats a ghost by far skips some, but gets no further than so many paces on.
const MOST_ON: usize = 3;
/// The first ghost is no quicker than this one.
const FIRST_GHOST: usize = 4;

/// In km/h. Less than this is no other speed.
const OTHER_SPEED: f64 = 5.0;
/// In m. Less than this is no other place to brake at.
const OTHER_PLACE: f64 = 10.0;
/// Whoever leaves the road with a lowest speed of so many times the ghost's was slow enough to get round.
const SLOW_ENOUGH: f64 = 1.25;

/// What the player drives with, and what that is called.
#[derive(Clone, Debug, PartialEq)]
pub struct Controls {
    pub hands: Hands,
    pub steer: String,
    pub throttle: String,
    pub brake: String,
    pub pause: String,
    /// What puts the car back on the road.
    pub recover: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hands {
    Keys,
    Pad,
    Wheel,
}

impl Hands {
    pub fn of(source: Source) -> Hands {
        match source {
            Source::Gamepad => Hands::Pad,
            Source::Wheel => Hands::Wheel,
            Source::Keyboard | Source::Mouse => Hands::Keys,
        }
    }
}

impl Controls {
    /// `keys` has the names of the player's own, to the left, to the right, for the throttle and for the brake, and `start`
    /// is the button of the gamepad that pauses.
    pub fn of(source: Source, [left, right, throttle, brake]: [String; 4], start: &str, recover: String) -> Controls {
        let [throttle, brake] = match source {
            Source::Gamepad => ["Right trigger", "Left trigger"].map(String::from),
            Source::Wheel => ["Right pedal", "Brake pedal"].map(String::from),
            Source::Keyboard | Source::Mouse => [throttle, brake],
        };
        let steer = match source {
            Source::Gamepad => String::from("Left stick"),
            Source::Wheel => String::from("The wheel"),
            Source::Mouse => String::from("Mouse"),
            Source::Keyboard => format!("{left} and {right}"),
        };
        let pause = String::from(if source == Source::Gamepad { start } else { "Escape" });
        Controls { hands: Hands::of(source), steer, throttle, brake, pause, recover }
    }
}

/// Where an attempt is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Moment {
    /// The car drives by itself.
    LeadIn,
    /// So many m after the start of an attempt.
    Driving { progress: f64, has_braked: bool },
    /// On the first lap.
    Lap,
    Over,
}

/// For the display. Without a title there is nothing to say now.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Words {
    /// Small, above the rest.
    pub label: String,
    pub title: String,
    pub text: String,
}

/// What comes after an attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The same again.
    Again,
    /// Another start, which `wanted` has.
    Other,
    /// It is over.
    Over,
}

#[derive(Clone, Debug)]
pub struct FirstDrive {
    part: Part,
    /// Attempts of this part that are over, and how many of them failed since the last slower start.
    tries: u32,
    failures: u32,
    cuts: u32,
    /// The present ghost of the third part.
    pace: usize,
    beaten: u32,
    /// Whether the player got round the hairpin at least once.
    gets_round: bool,
    /// The player goes on against ghosts for as long as they like.
    is_endless: bool,
    is_over: bool,
    /// The last attempt in a sentence, unless another part has begun.
    sentence: Option<String>,
    /// What the player hasn't read yet, the next one last.
    cards: Vec<Card>,
    /// Of the first lap, in s.
    time: Option<f64>,
}

impl FirstDrive {
    pub fn new(part: Part) -> FirstDrive {
        FirstDrive {
            part,
            tries: 0,
            failures: 0,
            cuts: 0,
            pace: 0,
            beaten: 0,
            gets_round: false,
            is_endless: false,
            is_over: false,
            sentence: None,
            cards: match part {
                Part::Lap => vec![Card::Colours, Card::Line, Card::Hands],
                Part::Corner => vec![Card::OneCorner],
                Part::Ghosts => vec![Card::Catch, Card::Ghost],
            },
            time: None,
        }
    }

    /// What is to be read before the car goes on.
    pub fn card(&self) -> Option<Card> {
        self.cards.last().copied()
    }

    /// The player has read it. True if the next one belongs to the same picture, so that the page stays.
    pub fn read_card(&mut self) -> bool {
        self.cards.pop();
        self.card().is_some()
    }

    /// The present start has to wait until the player has read something.
    pub fn waits(&self) -> bool {
        self.card().is_some_and(|card| !card.needs_start())
    }

    pub fn card_words(&self, controls: &Controls) -> Option<CardWords> {
        Some(self.card()?.words(controls, self.time))
    }

    /// The first lap is done, after so many s.
    pub fn end_lap(&mut self, time: f64) -> Step {
        if self.part != Part::Lap {
            return Step::Again;
        }
        self.begin(Part::Corner, 0);
        self.time = Some(time);
        self.cards.push(Card::Round);
        Step::Other
    }

    /// The lap begins again, and what was read stays read.
    pub fn restart_lap(&mut self) {
        if self.part == Part::Lap {
            self.cards.clear();
        }
    }

    pub fn part(&self) -> Part {
        self.part
    }

    pub fn is_over(&self) -> bool {
        self.is_over
    }

    /// The start that belongs to the present part.
    pub fn wanted(&self) -> Wanted {
        start(self.part, self.pace, self.cuts)
    }

    /// The one that is most likely wanted next, so that it can be made while the player drives.
    pub fn likely(&self) -> Option<Wanted> {
        let next = match self.part {
            Part::Lap => FirstDrive::new(Part::Corner),
            Part::Corner => FirstDrive { pace: EASY, ..FirstDrive::new(Part::Ghosts) },
            Part::Ghosts => FirstDrive { pace: (self.pace + 1).min(PACES.len() - 1), cuts: 0, ..self.clone() },
        };
        Some(next.wanted()).filter(|next| *next != self.wanted())
    }

    /// Whether the ghost is to be seen, and the gap to it.
    pub fn shows_ghost(&self) -> bool {
        self.part == Part::Ghosts
    }

    /// On to the next part, as the player wishes. `Over` after the last one.
    pub fn skip(&mut self) -> Step {
        match self.part {
            Part::Lap => self.begin(Part::Corner, 0),
            Part::Corner => self.begin(Part::Ghosts, EASY),
            Part::Ghosts => {
                self.is_over = true;
                return Step::Over;
            }
        }
        Step::Other
    }

    /// Goes on against ghosts after the end, without one.
    pub fn go_on(&mut self) -> Step {
        self.is_over = false;
        self.is_endless = true;
        if self.part == Part::Ghosts {
            return Step::Again;
        }
        self.begin(Part::Ghosts, 0);
        Step::Other
    }

    fn begin(&mut self, part: Part, pace: usize) {
        *self = FirstDrive { pace, beaten: self.beaten, gets_round: self.gets_round, is_endless: self.is_endless, ..FirstDrive::new(part) };
    }

    /// An attempt is over, which began from this start. It counts only if that is still the wanted one: another start may
    /// have needed more time than there was.
    pub fn hear(&mut self, from: Wanted, outcome: &Outcome, hands: Hands) -> Step {
        // The piece that leads into the lap has no end that matters.
        if outcome.end == End::Restarted || self.is_over || self.part == Part::Lap {
            return Step::Again;
        }
        let is_done = outcome.end == End::Done;
        let is_beaten = is_done && outcome.against.is_some_and(|against| outcome.mark.ticks < against.ticks);
        if from != self.wanted() {
            return Step::Again;
        }
        self.sentence = Some(self.judge(outcome, hands));
        self.tries += 1;
        self.gets_round = self.gets_round || is_done;
        match self.part {
            Part::Corner if is_done => {
                let lowest = outcome.mark.keys.lowest_speed * KMH_PER_M_S;
                self.go_to(Part::Ghosts, above(lowest).min(FIRST_GHOST));
                return Step::Other;
            }
            Part::Corner if self.tries >= CORNER_TRIES => {
                self.is_over = true;
                return Step::Over;
            }
            _ => {}
        }
        let before = self.wanted();
        if is_beaten && self.part == Part::Ghosts {
            self.beaten += 1;
            self.failures = 0;
            self.cuts = 0;
            let lowest = outcome.mark.keys.lowest_speed * KMH_PER_M_S;
            self.pace = above(lowest).clamp(self.pace + 1, self.pace + MOST_ON).min(PACES.len() - 1);
        } else if !is_done {
            self.failures += 1;
            if self.failures >= FAILURES && self.cuts < MOST_CUTS {
                self.failures = 0;
                self.cuts += 1;
            }
        }
        if self.part == Part::Ghosts && self.tries >= GHOST_TRIES && !self.is_endless {
            self.is_over = true;
            return Step::Over;
        }
        if self.wanted() == before { Step::Again } else { Step::Other }
    }

    /// The sentence stays until the next part's own words.
    fn go_to(&mut self, part: Part, pace: usize) {
        let sentence = self.sentence.take();
        self.begin(part, pace);
        self.sentence = sentence;
    }

    /// The one thing that matters most of an attempt.
    fn judge(&self, outcome: &Outcome, hands: Hands) -> String {
        let (own, ghost) = (outcome.mark, outcome.against);
        if let End::Failed(reason) = outcome.end {
            return String::from(match reason {
                Reason::OffTrack => off_the_road(&own, ghost.as_ref(), hands),
                Reason::Backwards => "Easier on the throttle until the car points straight.",
                Reason::CameBack | Reason::TooSlow | Reason::TooLong => "Keep rolling: back on the throttle after the corner.",
                Reason::Fault => "The simulation failed. Once more.",
            });
        }
        let Some(ghost) = ghost.filter(|_| self.part == Part::Ghosts) else {
            return String::from("You got round!");
        };
        let gap = (own.ticks as f64 - ghost.ticks as f64) * DT;
        if own.ticks < ghost.ticks {
            return format!("{:.2} s quicker.", -gap);
        }
        let slower = |own: f64, ghost: f64| (ghost - own) * KMH_PER_M_S >= OTHER_SPEED;
        if slower(own.keys.lowest_speed, ghost.keys.lowest_speed) {
            String::from("You can carry more speed through the middle.")
        } else if slower(own.keys.last_speed, ghost.keys.last_speed) {
            String::from("On the throttle as soon as you see the exit.")
        } else if braked_at(&own).zip(braked_at(&ghost)).is_some_and(|(own, ghost)| ghost - own >= OTHER_PLACE) {
            String::from("You can brake a little later.")
        } else {
            format!("Only {gap:.2} s behind.")
        }
    }

    /// What the display says now. `is_present` if the start that drives now is the wanted one.
    pub fn words(&self, moment: Moment, is_present: bool, lap: Option<&Lap>, controls: &Controls) -> Words {
        let label = match self.part {
            Part::Lap => format!("Your first lap. Pause: {}", controls.pause),
            _ if !is_present => String::from(CORNER),
            // The one that has just ended counts already.
            _ if moment == Moment::Over => String::from(CORNER),
            Part::Ghosts if !self.is_endless => format!("{CORNER}, try {} of {GHOST_TRIES}", (self.tries + 1).min(GHOST_TRIES)),
            _ => format!("{CORNER}, try {}", self.tries + 1),
        };
        let says = |title: &str, text: String| Words { label: label.clone(), title: String::from(title), text };
        let sentence = || self.sentence.as_ref().map(|sentence| says(sentence, String::new()));
        let brake = || says("Brake where the road turns orange", controls.brake.clone());
        match moment {
            Moment::Over => sentence().unwrap_or_else(|| says("", String::new())),
            _ if !is_present => says("", String::new()),
            Moment::LeadIn if self.tries > 0 => sentence().unwrap_or_else(|| says("", String::new())),
            Moment::LeadIn => match self.part {
                Part::Lap => says("The car is yours when the lamps turn green", format!("Throttle: {}", controls.throttle)),
                Part::Corner => says("Brake first, then turn", String::from("All you have to do is get round")),
                Part::Ghosts => says("Catch the ghost", String::from("Be in front at the end of the corner")),
            },
            Moment::Lap => match lap.and_then(|lap| lap.hint(controls)) {
                Some((title, text)) => says(title, text),
                None => says("", String::new()),
            },
            Moment::Driving { progress, has_braked } => match self.part {
                Part::Lap => says("Throttle", controls.throttle.clone()),
                Part::Corner if !has_braked && progress < 210.0 => brake(),
                _ => says("", String::new()),
            },
        }
    }

    /// For the page at the end.
    pub fn summary(&self) -> String {
        match (self.beaten, self.gets_round) {
            (0, false) => format!("The {CORNER} is a hard corner to begin with. A whole lap has easier ones."),
            (0, true) => format!("You got round the {CORNER}."),
            (1, _) => format!("You beat a ghost in the {CORNER}."),
            (count, _) => format!("You beat {count} ghosts in the {CORNER}."),
        }
    }
}

/// `pace` is that of the third part.
fn start(part: Part, pace: usize, cuts: u32) -> Wanted {
    let (place, end, speed, pace) = match part {
        Part::Lap => (LAP_START, LAP_LEAD, 100.0, EASY),
        Part::Corner => (1860.0, 2235.0, 100.0, EASY),
        Part::Ghosts => (1860.0, 2235.0, 100.0 + 10.0 * pace as f64, pace),
    };
    Wanted { place, end, speed: (speed - SLOWER * cuts as f64) / KMH_PER_M_S, pace }
}

/// Every start that `wanted` can say, for a check that each can be made.
pub fn all_starts() -> Vec<(Part, Wanted)> {
    let mut all = vec![(Part::Lap, start(Part::Lap, 0, 0))];
    for cuts in 0..=MOST_CUTS {
        all.push((Part::Corner, start(Part::Corner, 0, cuts)));
        all.extend((0..PACES.len()).map(|pace| (Part::Ghosts, start(Part::Ghosts, pace, cuts))));
    }
    all
}

/// The slowest pace that gets through the hairpin quicker than with so many km/h, or the quickest one.
fn above(lowest: f64) -> usize {
    PACES.iter().position(|pace| pace.lowest > lowest).unwrap_or(PACES.len() - 1)
}

fn braked_at(mark: &Mark) -> Option<f64> {
    match mark.keys.braking {
        Braking::Never => None,
        Braking::FromTheStart => Some(0.0),
        Braking::At(place) => Some(place),
    }
}

fn off_the_road(own: &Mark, ghost: Option<&Mark>, hands: Hands) -> &'static str {
    let Some(ghost) = ghost else { return "Brake at the start of the orange." };
    if own.keys.lowest_speed <= SLOW_ENOUGH * ghost.keys.lowest_speed {
        return "Slow enough. Now easier on the throttle as you turn.";
    }
    let is_late = match (braked_at(own), braked_at(ghost)) {
        (Some(own), Some(ghost)) => own >= ghost + OTHER_PLACE,
        _ => true,
    };
    match hands {
        _ if is_late => "Brake at the start of the orange.",
        Hands::Pad => "Brake harder: pull the trigger all the way.",
        Hands::Wheel => "Brake harder: push the pedal all the way.",
        Hands::Keys => "Keep the brake down until you turn.",
    }
}
