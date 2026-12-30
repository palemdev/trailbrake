//! The pause.

use super::start::agents;
use super::{attempts, coached, end_race, graphics, laps, online, plain, race_again, setups, side, to_start_screen, Screen, Step};
use pages::coach::{entry, Reader};
use pages::player::Player;
use crate::game::Game;
use crate::practice::{goal_text, how_to, speed_text};
use input::Control;
use menu::{Answer, Id, Item, Page};
use settings::{Setting, Sheet};
use tb_types::Command;

const CONTINUE: Id = 1;
const AGAIN: Id = 2;
const RECOVER: Id = 3;
const SETTINGS: Id = 4;
const START_SCREEN: Id = 5;
const QUIT: Id = 6;
const SETUP: Id = 7;
const LAPS: Id = 8;
const WATCH: Id = 9;
pub(super) const FORCE: Id = 10;
const GRAPHICS: Id = 11;
const END_PRACTICE: Id = 12;
const ATTEMPTS: Id = 13;
const FASTER: Id = 14;
const SLOWER: Id = 15;
const AGENT: Id = 16;
const END_QUALIFYING: Id = 17;
const END_RACE: Id = 18;
const END_PART: Id = 19;
const NEXT: Id = 20;
const REVIEW: Id = 21;
const COACH: Id = 22;

pub struct Pause {
    /// The focus or the gamepad was lost, and nobody asked for a pause.
    pub is_sudden: bool,
}

impl Pause {
    pub(super) fn page(&self, game: &Game) -> Page {
        if game.is_online() {
            return online::pause(game, self.is_sudden);
        }
        if game.is_show() {
            return self.page_of_show(game);
        }
        if game.is_racing() {
            return self.page_of_race(game);
        }
        if game.is_qualifying() {
            return self.page_of_qualifying(game);
        }
        if game.is_practising() {
            return self.page_of_practice(game);
        }
        if game.options.demo {
            return self.page_of_demo(game);
        }
        let mut items = vec![
            Item::button(CONTINUE, "Continue").large(),
            Item::button(AGAIN, "Start again").with_help("Back to the start, in the same drive."),
            Item::button(RECOVER, "Back on the track").with_help("Where the car was last on the road. This lap won't count."),
        ];
        let coachs: Vec<Item> = entry(COACH, game.shelf()).into_iter().chain(agents(AGENT, game)).collect();
        if game.laps.has_track() {
            items.push(laps::entry(LAPS));
        }
        let why_not = if game.laps.has_drive() { None } else { Some(String::from("This drive has only just begun.")) };
        items.push(Item { why_not, ..Item::button(WATCH, "Watch this drive") });
        items.extend([
            setups::entry(SETUP, game),
            Item::button(SETTINGS, "Settings"),
            Item::button(START_SCREEN, "Start screen").with_help(leaving(game)).quiet(),
            Item::button(QUIT, "Quit").quiet(),
        ]);
        if game.is_in_practice() {
            items.insert(3, Item::button(END_PART, "End practice").with_help("Back to the weekend. You can come back until qualifying begins."));
        }
        // What a notice sends the player here for comes first.
        items.splice(1..1, coachs);
        add_force(&mut items, game);
        if game.laps.has_track() {
            items.push(Item::text(&how_to(&settings::presses(game.device, &game.names, Control::Practise))));
        }
        Page {
            subtitle: game.title(),
            is_sudden: self.is_sudden,
            back: Some(String::from("Continue")),
            card: controls(game),
            ..side(if game.is_in_practice() { "Practice paused" } else { "Paused" }, items)
        }
    }

    /// The car stays as it is, and nothing is practised.
    fn page_of_qualifying(&self, game: &Game) -> Page {
        let again = if game.is_on_a_lap() { "Uses up the lap that you are on." } else { "Back to the start. It costs no lap now." };
        let why_not = if game.laps.has_drive() { None } else { Some(String::from("This drive has only just begun.")) };
        let mut items = vec![
            Item::button(CONTINUE, "Continue").large(),
            Item::button(AGAIN, "Start again").with_help(again),
            Item::button(RECOVER, "Back on the track").with_help("Where the car was last on the road. This lap won't count."),
            Item::button(END_QUALIFYING, "End qualifying").with_help("Your best lap counts."),
            laps::entry(LAPS),
            Item { why_not, ..Item::button(WATCH, "Watch this drive") },
            Item { why_not: Some(String::from("Not during qualifying.")), ..setups::entry(SETUP, game) },
            Item::button(SETTINGS, "Settings"),
            Item::button(START_SCREEN, "Start screen").with_help("Ends the race weekend.").quiet(),
            Item::button(QUIT, "Quit").quiet(),
        ];
        add_force(&mut items, game);
        Page {
            subtitle: game.title(),
            is_sudden: self.is_sudden,
            back: Some(String::from("Continue")),
            card: controls(game),
            ..side("Qualifying paused", items)
        }
    }

    /// The page around it has the way to the whole game.
    fn page_of_demo(&self, game: &Game) -> Page {
        let mut items = vec![
            Item::button(CONTINUE, "Continue").large(),
            Item::button(AGAIN, "Start again").with_help("Back to the start."),
            Item::button(RECOVER, "Back on the track").with_help("Where the car was last on the road. This lap won't count."),
            Item::button(SETTINGS, "Settings"),
        ];
        Page {
            subtitle: game.title(),
            is_sudden: self.is_sudden,
            back: Some(String::from("Continue")),
            card: controls(game),
            ..side("Paused", items)
        }
    }

    /// The car, its setup and its aids stay as they were at the start of the piece.
    fn page_of_practice(&self, game: &Game) -> Page {
        let is_mph = is_mph(game);
        let speed = match game.start_speeds() {
            Some((now, Some(next))) => format!("{}, then {}", speed_text(now, is_mph), speed_text(next, is_mph)),
            Some((now, None)) => speed_text(now, is_mph),
            None => String::from("-"),
        };
        let why_not = Some(String::from("Not during an exercise."));
        let help = |text: &str, control: Control| format!("{text} While driving: {}.", settings::presses(game.device, &game.names, control));
        let mut items = vec![
            Item::button(CONTINUE, "Continue").large(),
            Item::button(AGAIN, "Next attempt").with_help("The car goes back to the lead-in at once."),
            Item::fact("Speed at the start", &speed),
            Item::button(FASTER, "Faster").with_help(&help(FASTER_HELP, Control::TractionControl)),
            Item::button(SLOWER, "Slower").with_help(&help(FASTER_HELP, Control::Abs)),
            Item::button(END_PRACTICE, "End the exercise").with_help("The car goes to the start with new tyres. The attempts are gone then."),
            pages::review::entry(REVIEW, &help("Your last attempt, and where the time went.", Control::Practise), game.trainer()),
            attempts::entry(ATTEMPTS),
            Item { why_not, ..setups::entry(SETUP, game) },
            Item::button(SETTINGS, "Settings").with_help("The driving aids count again after the exercise."),
            Item::button(START_SCREEN, "Start screen").with_help(leaving(game)).quiet(),
            Item::button(QUIT, "Quit").quiet(),
        ];
        if let Some(entry) = entry(COACH, game.shelf()) {
            items.insert(7, entry);
        }
        if game.is_in_practice() {
            items.insert(6, Item::button(END_PART, "End practice").with_help("Back to the weekend. The exercise ends too."));
        }
        add_force(&mut items, game);
        if let Some((course, exercise)) = game.agents_present().and_then(|course| Some((course, course.exercise()?))) {
            if course.next().is_some() {
                items.insert(2, Item::button(NEXT, "Next exercise").with_help(&help("After the present attempt.", Control::Automatic)));
            }
            let of = if course.length() > 1 { format!("{} of {}: ", course.now().at + 1, course.length()) } else { String::new() };
            items.push(Item::heading(&format!("{of}{}", exercise.title)));
            items.extend(exercise.note.as_ref().map(|note| Item::text(note)));
            if let Some(goal) = &exercise.goal {
                let so_far = if course.is_reached() { String::from("Reached") } else { format!("{} of {}", course.in_a_row(), goal.times) };
                items.push(Item::text(&format!("Goal: {}.", goal_text(goal, is_mph))));
                items.push(Item::fact("Goal so far", &so_far));
            }
        }
        Page {
            subtitle: game.title(),
            is_sudden: self.is_sudden,
            back: Some(String::from("Continue")),
            card: settings::controls_in_exercise(game.device, &game.names),
            ..side("Exercise paused", items)
        }
    }

    /// The hints for whoever watches are in the picture.
    fn page_of_show(&self, game: &Game) -> Page {
        let items = vec![
            Item::button(CONTINUE, "Continue").large(),
            Item::button(AGAIN, "Start again").with_help("Another race, from the grid."),
            graphics::entry(GRAPHICS),
            Item::button(SETTINGS, "Settings"),
            Item::button(START_SCREEN, "Start screen").with_help("Ends this race.").quiet(),
            Item::button(QUIT, "Quit").quiet(),
        ];
        Page {
            subtitle: game.title(),
            is_sudden: self.is_sudden,
            back: Some(String::from("Continue")),
            ..side("Race paused", items)
        }
    }

    /// Laps don't count in a race, and nobody changes their car on the way.
    fn page_of_race(&self, game: &Game) -> Page {
        let why_not = Some(String::from("Not during a race."));
        let is_weekend = game.weekend.is_some();
        let mut items = vec![
            Item::button(CONTINUE, "Continue").large(),
            Item::button(AGAIN, "Start again").with_help("Another race, from the grid."),
            Item::button(RECOVER, "Back on the track").with_help("You wait beside it until there is room for you."),
            Item { why_not, ..setups::entry(SETUP, game) },
            Item::button(SETTINGS, "Settings"),
            Item::button(START_SCREEN, "Start screen").with_help(if is_weekend { "Ends the race weekend." } else { "Ends this race." }).quiet(),
            Item::button(QUIT, "Quit").quiet(),
        ];
        if is_weekend {
            items.insert(3, Item::button(END_RACE, "End the race").with_help("Back to the weekend, where you can change the setup and race again."));
        }
        add_force(&mut items, game);
        Page {
            subtitle: game.title(),
            is_sudden: self.is_sudden,
            back: Some(String::from("Continue")),
            card: controls(game),
            ..side("Race paused", items)
        }
    }
}

const FASTER_HELP: &str = "From the next attempt on. The computer drives up to the start, and its drive is the first ghost.";

/// For the card beside the page.
pub(super) fn controls(game: &Game) -> Vec<Item> {
    settings::controls_in_brief(game.device, &game.names, game.options.demo)
}

/// What the way to the start screen ends, for whoever drives alone.
fn leaving(game: &Game) -> &'static str {
    if game.is_in_practice() { "Ends the race weekend." } else { "Ends this drive." }
}

fn is_mph(game: &Game) -> bool {
    game.settings.present().choice(Setting::SpeedUnit) == 1
}

/// Below what continues, if the steering wheel ran away from its force.
pub(super) fn add_force(items: &mut Vec<Item>, game: &Game) {
    if game.wheel.desk.is_locked() {
        let help = "It went off since the wheel turned fast against it. If it does so again, set the wheel up again.";
        items.insert(1, Item::button(FORCE, "Wheel's force on again").with_help(help));
    }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    if game.is_online() {
        return online::answer_pause(answer, game);
    }
    match answer {
        Answer::Chosen(CONTINUE) => Step::Drive(None),
        Answer::Chosen(AGAIN) if game.is_race_on() => Step::Open(Screen::EndRace(end_race::Next::Race)),
        Answer::Chosen(AGAIN) if game.is_racing() || game.is_show() => race_again(game),
        Answer::Chosen(AGAIN) if game.is_on_a_lap() => Step::Open(Screen::EndRace(end_race::Next::Lap)),
        Answer::Chosen(AGAIN) => Step::Drive(Some(Command::Reset)),
        Answer::Chosen(END_QUALIFYING) => match &game.weekend {
            Some(weekend) if weekend.is_on_a_lap() || weekend.laps_left() > 0 => Step::Open(Screen::EndRace(end_race::Next::Qualifying)),
            _ => Step::Weekend,
        },
        Answer::Chosen(END_RACE) if game.is_race_on() => Step::Open(Screen::EndRace(end_race::Next::Weekend)),
        Answer::Chosen(END_RACE | END_PART) => Step::Weekend,
        Answer::Chosen(FORCE) => {
            game.wheel.unlock(&game.session);
            Step::Stay
        }
        Answer::Chosen(RECOVER) => Step::Drive(Some(Command::Recover)),
        Answer::Chosen(SETUP) => {
            game.open_setups();
            Step::Open(Screen::Setups { is_driving: true })
        }
        Answer::Chosen(END_PRACTICE) => {
            game.session.end_practice();
            Step::Drive(None)
        }
        Answer::Chosen(way @ (FASTER | SLOWER)) => {
            game.start_faster(*way == FASTER);
            Step::Stay
        }
        Answer::Chosen(NEXT) => {
            game.next_exercise();
            Step::Drive(None)
        }
        Answer::Chosen(AGENT) => if game.begin_agents_exercise() { Step::Drive(None) } else { Step::Stay },
        Answer::Chosen(ATTEMPTS) => Step::Open(Screen::Attempts),
        Answer::Chosen(REVIEW) => {
            game.open_review();
            Step::Open(Screen::Review { is_sudden: false, reader: Reader::beside_review(game.shelf()) })
        }
        Answer::Chosen(COACH) => Step::Open(coached::open(game)),
        Answer::Chosen(GRAPHICS) => Step::Open(Screen::Graphics),
        Answer::Chosen(LAPS) => Step::Open(Screen::Laps),
        Answer::Chosen(WATCH) => match game.laps.this_drive() {
            Some(film) => Step::Open(Screen::Player(Box::new(Player::new("This drive", None, film, game.painter.body())))),
            None => Step::Stay,
        },
        Answer::Chosen(SETTINGS) => {
            Step::Open(Screen::Settings(if game.options.demo { Sheet::of_demo() } else { Sheet::new() }))
        }
        Answer::Chosen(START_SCREEN) => to_start_screen(game),
        Answer::Chosen(QUIT) => Step::Open(Screen::Quit),
        _ => plain(answer),
    }
}
