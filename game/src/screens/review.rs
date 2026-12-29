//! The review of an exercise: the best of the last attempts against the first drive, beside a picture of where the time went.

use super::{attempts, side, Screen, Step};
use crate::game::Game;
use crate::practice::{goal_text, reason_text, speed_text, Them};
use canvas::Area;
use exercise::{Braking, End, Outcome};
use hud::{clock, lost_text, Sketch, SketchStretch};
use math::Vec3;
use menu::{Answer, Id, Item, Kind, Page, Place};
use tb_types::{Command, Quad};
use training::{Part, Review, Why};

const CONTINUE: Id = 1;
const ATTEMPTS: Id = 2;
const END_PRACTICE: Id = 3;
/// Of the first row in a table.
const FIRST: Id = 100;
const FIRST_PART: Id = 200;

/// The picture's line has this many points.
const POINTS: usize = 80;

/// The entry in the pause.
pub(super) fn entry(id: Id, help: &str, game: &Game) -> Item {
    let why_not = if game.trainer().is_some_and(|trainer| trainer.has_review()) { None } else { Some(String::from("There is no attempt to look back at yet.")) };
    Item { why_not, ..Item::button(id, "Review").with_help(help) }
}

pub(super) fn page(is_sudden: bool, game: &Game) -> Page {
    let is_mph = game.is_mph();
    let mut items = vec![Item::button(CONTINUE, "Continue").large().with_help("On to the next attempt.")];
    let mut text = String::from("There is no attempt to look back at.");
    let mut title = String::from("Review");
    if let Some(review) = game.trainer().and_then(|trainer| trainer.review()) {
        title = match review.why {
            Why::Goal => String::from("Goal reached"),
            Why::Attempts(count) => format!("After {count} attempts"),
            Why::Asked => title,
        };
        text = review.sentence(is_mph);
        // What the coach says comes first, since it is about this player.
        // They may also ask an agent about an exercise of their own.
        if review.is_agents || review.words.is_some() {
            items.push(Item::heading("Your coach"));
            items.push(Item::text(review.words.as_deref().unwrap_or("Your coach hasn't said anything yet.")));
        }
        let columns = ["Braked after", "Lowest", "At the end"].map(String::from).into();
        items.push(Item::new(0, "Drive", Kind::Heading(columns)));
        items.push(row(FIRST, &format!("Attempt {}", review.attempt.number), &review.attempt, is_mph));
        items.push(row(FIRST + 1, name_of(review.them), &review.first, is_mph));
        if review.parts.iter().any(|part| part.drives.is_some()) {
            let columns = ["Time lost", "Your lowest", "Lowest there"].map(String::from).into();
            items.push(Item::new(0, "Where", Kind::Heading(columns)));
            items.extend(review.parts.iter().zip(FIRST_PART..).filter_map(|(part, id)| row_of_part(id, part, is_mph)));
        }
        if let Some(goal) = &review.goal {
            items.push(Item::text(&format!("Goal: {}.", goal_text(goal, is_mph))));
        }
    }
    let is_past = game.trainer().is_some_and(|trainer| trainer.is_review_past());
    items.push(Item { why_not: is_past.then(|| String::from("The next exercise has begun, so they are gone.")), ..attempts::entry(ATTEMPTS) });
    items.push(Item::button(END_PRACTICE, "End the exercise").with_help("The car goes to the start with new tyres. The attempts are gone then."));
    Page { subtitle: game.title(), text, is_sudden, place: Place::Wide, back: Some(String::from("Continue")), ..side(&title, items) }
}

fn name_of(them: Them) -> &'static str {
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

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(ATTEMPTS) => return Step::Open(Screen::Attempts),
        Answer::Chosen(END_PRACTICE) => game.session.end_practice(),
        // The button that asks for a review closes it too.
        Answer::Chosen(CONTINUE) | Answer::Back | Answer::Go | Answer::Asked(Command::Practise) => game.close_review(),
        _ => return Step::Stay,
    }
    Step::Drive(None)
}

/// The picture in what the page leaves free of the window. `top` is how much of it a notice takes.
pub(super) fn beside(game: &Game, page: Area, size: (u32, u32), top: f64) -> Vec<Quad> {
    let (left, gap) = (page.x + page.w, 0.03 * size.1 as f64);
    let place = Area { x: left + gap, y: top + gap, w: size.0 as f64 - left - 2.0 * gap, h: size.1 as f64 - top - 2.0 * gap };
    sketch(game).map_or(Vec::new(), |sketch| game.painter.sketch(&sketch, place, size))
}

fn sketch(game: &Game) -> Option<Sketch> {
    let review = game.trainer()?.review()?;
    let track = game.painter.track().as_ref()?;
    let step = review.length / (POINTS - 1) as f64;
    let line: Vec<Vec3> = (0..POINTS).map(|i| track.centre(review.start + i as f64 * step).position).collect();
    Some(sketch_of(review, line, game.is_mph()))
}

fn two_speeds(own: String, first: String) -> String {
    if own == first { own } else { format!("{own}, not {first}") }
}

fn sketch_of(review: &Review, line: Vec<Vec3>, is_mph: bool) -> Sketch {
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
