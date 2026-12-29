//! The laps with this car on this track, and what one can do with each.

use pages::player::Player;
use super::{plain, side, Screen, Step};
use crate::game::Game;
use crate::recording::ago;
use hud::{clock, short};
use laps::{Line, List};
use menu::{Answer, Id, Item, Kind, Page, Place};

const WATCH: Id = 1;
const PICK: Id = 2;
const DELETE: Id = 3;
const KEEP: Id = 4;
/// Of the first lap in the list.
const FIRST: Id = 100;
/// A track with more sectors has no column for each.
const MOST_COLUMNS: usize = 4;

/// The entry on other pages.
pub(super) fn entry(id: Id) -> Item {
    Item::button(id, "Laps").with_help("Your laps here with this car: watch one, or pick the ghost.")
}

fn list_of(game: &Game) -> List {
    game.laps.list()
}

pub(super) fn page(game: &Game) -> Page {
    let list = list_of(game);
    let mut items = Vec::new();
    let is_current = |line: &&(usize, &Line)| line.1.is_current;
    let lines: Vec<(usize, &Line)> = list.lines.iter().enumerate().collect();
    let (now, earlier): (Vec<_>, Vec<_>) = lines.iter().partition(is_current);
    for (title, group) in [("Lap", now), ("Earlier versions", earlier)] {
        let sectors = group.iter().map(|(_, line)| line.splits.len()).max().unwrap_or(0);
        let sectors = if sectors > MOST_COLUMNS { 0 } else { sectors };
        if group.is_empty() {
            continue;
        }
        let mut columns: Vec<String> = (1..=sectors).map(|i| format!("Sector {i}")).collect();
        columns.push(String::from("Driven"));
        items.push(Item::new(0, title, Kind::Heading(columns)));
        for (at, line) in group {
            let mut cells: Vec<String> = Vec::new();
            for i in 0..sectors {
                cells.push(line.splits.get(i).map_or(String::from("-"), |ticks| short(*ticks)));
            }
            cells.push(ago(line.time));
            let picked = if line.is_ghost { "  ghost" } else { "" };
            let label = format!("{}{picked}", clock(line.ticks));
            items.push(Item::new(FIRST + at as Id, &label, Kind::Row(cells)).with_help(&driven_with(line)).own(line.is_ghost));
        }
    }
    if let Some(ideal) = list.ideal {
        items.push(Item::fact("Your best sectors together", &clock(ideal)));
    }
    let mut remarks = Vec::new();
    if list.is_reading {
        // Each one that comes would move the others.
        items.clear();
        remarks.push(String::from("Your laps are being read."));
    } else if list.lines.is_empty() {
        remarks.push(String::from("There are none yet. Each lap that counts is saved here if it is among your ten quickest."));
    }
    if list.unreadable > 0 {
        remarks.push(format!("Files that can't be read: {}.", list.unreadable));
    }
    if list.unread_files > 0 {
        remarks.push(format!("Files that are too many to be read: {}.", list.unread_files));
    }
    if list.newer > 0 {
        remarks.push(format!("Laps from a newer version of the game: {}.", list.newer));
    }
    Page {
        subtitle: game.title(),
        text: remarks.join(" "),
        place: Place::Wide,
        ..side("Laps", items)
    }
}

/// The setup and the aids in one line.
fn driven_with(line: &Line) -> String {
    let setup = if line.setup.is_empty() { "Standard" } else { &line.setup };
    format!("Setup {setup}. {}.", aids_of(line))
}

fn aids_of(line: &Line) -> String {
    let mut aids = Vec::new();
    for (is_on, name) in [
        (line.aids.has_abs, "ABS"),
        (line.aids.has_traction_control, "traction control"),
        (line.is_automatic, "automatic shifting"),
    ] {
        if is_on {
            aids.push(name);
        }
    }
    if aids.is_empty() { String::from("No driving aids") } else { format!("With {}", aids.join(", ")) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(id) if *id >= FIRST => match list_of(game).lines.get((*id - FIRST) as usize) {
            Some(line) => Step::Open(Screen::Lap(line.name.clone())),
            None => Step::Stay,
        },
        _ => plain(answer),
    }
}

fn line_of(name: &str, game: &Game) -> Option<Line> {
    list_of(game).lines.into_iter().find(|line| line.name == name)
}

/// The page of a lap that is gone closes.
pub(super) fn pass(name: &str, game: &Game) -> Step {
    if line_of(name, game).is_some() { Step::Stay } else { Step::Back }
}

pub(super) fn page_of(name: &str, game: &Game) -> Page {
    let Some(line) = line_of(name, game) else { return side("Lap", Vec::new()) };
    let refused = |item: Item, why: &str| Item { why_not: Some(String::from(why)), ..item };
    let watch = Item::button(WATCH, "Watch");
    let watch = if line.is_broken {
        refused(watch, "Its file can't be read.")
    } else if !line.is_same_track {
        refused(watch, "The track has changed since then.")
    } else {
        watch
    };
    let pick = if line.is_picked {
        Item::button(PICK, "Drive against the best lap again").with_help("From your next lap on.")
    } else {
        Item::button(PICK, "Drive against this lap").with_help("Its ghost drives from your next lap on.")
    };
    // A choice can always be undone.
    let pick = if line.is_picked {
        pick
    } else if line.is_broken {
        refused(pick, "Its file can't be read.")
    } else if !line.is_current {
        refused(pick, "The driving, the car or the track has changed since then.")
    } else {
        pick
    };
    let sectors: Vec<String> = line.splits.iter().map(|ticks| short(*ticks)).collect();
    let items = vec![
        watch,
        pick,
        Item::button(DELETE, "Delete"),
        Item::fact("Sectors", &sectors.join("   ")),
        Item::fact("Setup", if line.setup.is_empty() { "Standard" } else { &line.setup }),
        Item::fact("Aids", &aids_of(&line)),
        Item::fact("Driven", &ago(line.time)),
    ];
    Page { subtitle: game.title(), ..side(&clock(line.ticks), items) }
}

pub(super) fn answer_of(name: &str, answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(WATCH) => {
            let line = line_of(name, game);
            let title = line.as_ref().map_or(String::from("Lap"), |line| format!("Lap of {}", clock(line.ticks)));
            let mut player = match game.film(name) {
                Ok(film) => Player::new(&title, Some(name), film, game.painter.body()),
                Err(opening) => Player::waiting(&title, Some(name), opening, game.painter.body()),
            };
            if !line.is_some_and(|line| line.is_current) {
                player.refuse_practice(String::from("This can't be practised: the driving, the car or the track has changed since then."));
            }
            Step::Open(Screen::Player(Box::new(player)))
        }
        Answer::Chosen(PICK) => {
            let is_picked = line_of(name, game).is_some_and(|line| line.is_picked);
            game.pick_lap(if is_picked { None } else { Some(name) });
            Step::Stay
        }
        Answer::Chosen(DELETE) => Step::Open(Screen::Delete(String::from(name))),
        _ => plain(answer),
    }
}

pub(super) fn question(name: &str, game: &Game) -> Page {
    let title = match line_of(name, game) {
        Some(line) => format!("Delete the lap of {}?", clock(line.ticks)),
        None => String::from("Delete the lap?"),
    };
    let items = vec![Item::button(KEEP, "Keep it").large(), Item::button(DELETE, "Delete")];
    Page {
        text: String::from("It can't be brought back."),
        place: Place::Centre,
        is_sudden: true,
        back: Some(String::from("Keep it")),
        ..side(&title, items)
    }
}

pub(super) fn answer_question(name: &str, answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(DELETE) => {
            game.delete_lap(name);
            // The lap's own page closes by itself then.
            Step::Back
        }
        Answer::Chosen(KEEP) | Answer::Back => Step::Back,
        _ => Step::Stay,
    }
}
