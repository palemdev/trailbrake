//! The review of an attempt against the first drive, beside a picture of where the time went
//! or a page of the coach's.

use coach::{Kept, Shelf};
use exercise::{Braking, End, Outcome};
use hud::{clock, lost_text, Sketch, SketchStretch};
use math::Vec3;
use menu::{Id, Item, Kind, Page, Place};
use telling::practice::{goal_text, reason_text, speed_text, standing_text, Them};
use training::{Part, Review, Trainer, Why};

use super::coach::Reader;
use super::side;

pub const CONTINUE: Id = 1;
pub const ATTEMPTS: Id = 2;
pub const END_PRACTICE: Id = 3;
/// To the coach's page and back.
pub const COACH: Id = 4;
pub const SHEET: Id = 5;
/// Of the first row in a table.
const FIRST: Id = 100;
const FIRST_PART: Id = 200;

/// The entry in the pause.
pub fn entry(id: Id, help: &str, trainer: Option<&Trainer>) -> Item {
    let why_not = if trainer.is_some_and(|trainer| trainer.has_review()) { None } else { Some(String::from("There is no attempt to look back at yet.")) };
    Item { why_not, ..Item::button(id, "Review").with_help(help) }
}

/// `attempts` is the button for all of them, whose id is `ATTEMPTS`.
pub fn page(trainer: Option<&Trainer>, reader: &Reader, attempts: Item, is_mph: bool) -> Page {
    let shelf = trainer.and_then(|trainer| trainer.shelf());
    let next = trainer.map_or("Next attempt", |trainer| trainer.follows());
    let help = if trainer.is_some_and(|trainer| trainer.is_driving()) {
        "You are in the middle of it, and it goes on from there at once."
    } else {
        "The car drives up to the start by itself, and then you take over. It waits here until you want to."
    };
    let mut items = vec![Item::button(CONTINUE, next).large().with_help(help)];
    let present = reader.present(shelf).filter(|_| reader.has_room());
    // What the coach sends comes while the player reads, so all of it has its place already or is below the rest.
    items.extend(changing(present, shelf));
    let is_past = trainer.is_some_and(|trainer| trainer.is_review_past());
    items.push(Item { why_not: is_past.then(|| String::from("What comes next has begun already, so they are gone.")), ..attempts });
    items.push(Item::button(END_PRACTICE, "End the exercise").with_help("The car goes to the start with new tyres. The attempts are gone then."));
    items.extend(present.and_then(|_| reader.turning(SHEET, shelf)));
    let mut text = String::from("There is no attempt to look back at.");
    let mut title = String::from("Review");
    if let Some(review) = trainer.and_then(|trainer| trainer.review()) {
        title = match review.why {
            Why::Goal => String::from("Goal reached"),
            Why::Attempt | Why::Asked => format!("Attempt {}", review.attempt.number),
        };
        text = review.sentence(is_mph);
        let columns = ["Braked after", "Lowest", "At the end"].map(String::from).into();
        items.push(Item::new(0, "Drive", Kind::Heading(columns)));
        items.push(row(FIRST, &format!("Attempt {}", review.attempt.number), &review.attempt, is_mph));
        items.push(row(FIRST + 1, name_of(review.them), &review.first, is_mph));
        if review.parts.iter().any(|part| part.drives.is_some()) {
            let columns = ["Time lost", "Your lowest", "Lowest there"].map(String::from).into();
            items.push(Item::new(0, "Where", Kind::Heading(columns)));
            items.extend(review.parts.iter().zip(FIRST_PART..).filter_map(|(part, id)| row_of_part(id, part, is_mph)));
        }
        items.extend(review.verdict.as_ref().map(|verdict| Item::text(&format!("{verdict}."))));
        if let Some(goal) = &review.goal {
            let standing = review.standing.as_ref().filter(|_| review.outlook.is_none()).map_or(String::new(), |standing| format!(" {}.", standing_text(standing)));
            items.push(Item::text(&format!("Goal: {}.{standing}", goal_text(goal, is_mph))));
        }
        items.extend(review.outlook.map(|outlook| Item::text(&format!("Goal reached. {outlook}."))));
        // They may also ask an agent about an exercise of their own.
        let words = match (&review.words, present) {
            (Some(words), _) => Some(words.as_str()),
            (None, Some(_)) => Some("Look at the page beside this."),
            (None, None) => review.is_agents.then_some("Nothing yet. It comes here."),
        };
        items.extend(words.map(|words| Item::text(&format!("Your coach: {words}"))));
    }
    Page { text, place: Place::Wide, back: Some(String::from(next)), ..side(&title, items) }
}

/// Between the review's own picture and the coach's newest page, once there is one.
fn changing(present: Option<&Kept>, shelf: Option<&Shelf>) -> Option<Item> {
    if present.is_some() {
        return Some(Item::button(COACH, "Where the time went").with_help("The picture of this piece of the track."));
    }
    super::coach::entry(COACH, shelf)
}

pub(super) fn name_of(them: Them) -> &'static str {
    match them {
        Them::Computer => "The computer",
        Them::FirstDrive => "First drive",
    }
}

fn row(id: Id, name: &str, drive: &Outcome, is_mph: bool) -> Item {
    let result = match drive.end {
        End::Done => clock(drive.mark.ticks),
        End::Failed(reason) => String::from(reason_text(reason)),
        End::Restarted => String::from("-"),
    };
    let keys = drive.mark.keys;
    let braked = match keys.braking {
        Braking::Never => String::from("-"),
        Braking::FromTheStart => String::from("At the start"),
        Braking::At(metres) => format!("{metres:.0} m"),
    };
    let cells = vec![braked, speed_text(keys.lowest_speed, is_mph), speed_text(keys.last_speed, is_mph)];
    Item::new(id, &format!("{name}   {result}"), Kind::Row(cells))
}

fn row_of_part(id: Id, part: &Part, is_mph: bool) -> Option<Item> {
    let (own, first) = part.drives?;
    let cells = vec![lost_text(part.lost()?), speed_text(own.slowest, is_mph), speed_text(first.slowest, is_mph)];
    Some(Item::new(id, &part.name, Kind::Row(cells)).with_help("From the end of the corner before it. Below 0, you won time."))
}

fn two_speeds(own: String, first: String) -> String {
    if own == first { own } else { format!("{own}, not {first}") }
}

/// The picture of where the time went, along this line of the road.
pub fn sketch(review: &Review, line: Vec<Vec3>, is_mph: bool) -> Sketch {
    let stretch = |part: &Part| SketchStretch {
        name: part.name.clone(),
        to: part.to / review.length,
        lost: part.lost(),
        detail: part.drives.map_or(String::new(), |(own, first)| two_speeds(speed_text(own.slowest, is_mph), speed_text(first.slowest, is_mph))),
    };
    Sketch {
        line,
        stretches: review.parts.iter().map(stretch).collect(),
        own: review.braked_at(&review.attempt),
        other: review.braked_at(&review.first),
        own_text: String::from("You braked here"),
        other_text: format!("{} braked here", name_of(review.them)),
    }
}
