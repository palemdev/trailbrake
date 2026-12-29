//! On the way to a server, and the pause there, which is none: the others drive on.

use super::{graphics, plain, setups, side, to_start_screen, Screen, Step};
use crate::game::{Game, Joins};
use crate::places::told;
use menu::{Answer, Id, Item, Page, Place};
use session::Connection;
use settings::Sheet;
use tb_types::Command;
use wire::{Phase, Stage};

const CONTINUE: Id = 1;
const READY: Id = 2;
const RECOVER: Id = 3;
const START: Id = 4;
const SETUP: Id = 5;
const SETTINGS: Id = 6;
const LEAVE: Id = 7;
const QUIT: Id = 8;
const AGAIN: Id = 9;
/// Another one than `LEAVE`, so that the focus is on the first item when that has gone.
const CANCEL: Id = 10;
const GRAPHICS: Id = 11;

/// Until the driver has a place there, and again when the connection has ended.
pub(super) fn connecting(game: &Game) -> Page {
    let address = game.wish().map_or(String::new(), |wish| wish.address.clone());
    if let Some(Joins { names: (car, track), .. }) = game.joins() {
        let text = format!("{}, so your game changes to that.", told(&car, &track));
        let items = vec![Item::button(CANCEL, "Cancel")];
        return Page { subtitle: address, text, place: Place::Centre, back: Some(String::from("Cancel")), ..side("Connecting", items) };
    }
    let connection = game.online().map_or(&Connection::LookingUp, |now| &now.connection);
    let (title, text, items) = match connection {
        Connection::Over(_) => (
            "Not connected",
            String::from(game.why_not()),
            vec![Item::button(AGAIN, "Try again"), Item::button(LEAVE, "Back"), Item::button(QUIT, "Quit")],
        ),
        Connection::LookingUp => ("Connecting", String::from("Looking up the address."), vec![Item::button(CANCEL, "Cancel")]),
        _ => ("Connecting", String::from("Asking for a place."), vec![Item::button(CANCEL, "Cancel")]),
    };
    let back = if let Connection::Over(_) = connection { "Back" } else { "Cancel" };
    let is_sudden = matches!(connection, Connection::Over(_));
    Page { subtitle: address, text, is_sudden, place: Place::Centre, back: Some(String::from(back)), ..side(title, items) }
}

/// The driver sees the track as soon as there is something to see.
pub(super) fn pass_connecting(game: &Game) -> Step {
    match game.online() {
        Some(now) if now.connection == Connection::Online && now.board.is_some() => Step::Drive(None),
        _ => Step::Stay,
    }
}

pub(super) fn answer_connecting(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(AGAIN) => {
            if let Some(wish) = game.wish().cloned() {
                game.join(wish);
            }
            Step::Stay
        }
        Answer::Chosen(QUIT) => Step::Quit,
        // To the page for servers, with the car at the start again behind it.
        Answer::Chosen(LEAVE | CANCEL) | Answer::Back => {
            game.begin_drive();
            Step::Back
        }
        _ => Step::Stay,
    }
}

pub(super) fn pause(game: &Game, is_sudden: bool) -> Page {
    if game.is_caster() {
        return pause_of_caster(game, is_sudden);
    }
    let phase = game.online().map_or(Phase::Empty, |now| now.phase());
    let watches = game.online().and_then(|now| now.own()).is_some_and(|own| own.stage == Stage::Watching);
    let is_qualifying = phase == Phase::Qualifying;
    let of_practice = if phase == Phase::Practice { None } else { Some(String::from("Only in practice.")) };
    // In qualifying one may still be ready, and begin again on new tyres.
    let of_driving = of_practice.clone().filter(|_| !is_qualifying);
    let has_qualifying = game.online().and_then(|now| now.board.as_ref()).is_some_and(|board| board.has_qualifying);
    let (ready, help) = match (is_qualifying, has_qualifying, game.is_ready()) {
        (true, _, true) => ("I'm not ready", "The race waits for the end of qualifying then."),
        (true, _, false) => ("I'm ready to race", "The race begins once everybody is ready, or when qualifying is over. Nobody waits for your lap then."),
        (false, true, true) => ("I'm not ready", "Qualifying waits for the end of the practice then."),
        (false, true, false) => ("I'm ready for qualifying", "It begins once everybody is ready, or when the practice is over."),
        (false, false, true) => ("I'm not ready", "The race waits for the end of the practice then."),
        (false, false, false) => ("I'm ready to race", "The race begins once everybody is ready, or when the practice is over."),
    };
    let has_races = game.online().and_then(|now| now.board.as_ref()).is_some_and(|board| {
        board.phase != Phase::Practice || board.ends.is_some()
    });
    let mut items = vec![Item::button(CONTINUE, "Continue")];
    if has_races {
        items.push(Item { why_not: of_driving.clone(), ..Item::button(READY, ready).with_help(help) });
    }
    if watches {
        items.push(Item::button(RECOVER, "Watch another car"));
    } else {
        items.push(Item::button(RECOVER, "Back on the track").with_help("Where the car was last on the road."));
        items.push(Item {
            why_not: of_driving,
            ..Item::button(START, "To the start").with_help(if is_qualifying {
                "On new tyres. The lap that you are on is gone."
            } else {
                "On new tyres, in the same practice."
            })
        });
    }
    if game.is_watching() {
        items.push(graphics::entry(GRAPHICS));
    }
    let setup = setups::entry(SETUP, game);
    items.extend([
        Item { why_not: of_practice, ..setup },
        Item::button(SETTINGS, "Settings"),
        Item::button(LEAVE, "Leave the server"),
        Item::button(QUIT, "Quit"),
    ]);
    items.extend(settings::controls_in_brief(game.device, &game.names, game.options.demo));
    Page {
        subtitle: game.wish().map_or(String::new(), |wish| wish.address.clone()),
        text: String::from("The others drive on, and your car rolls without you."),
        is_sudden,
        back: Some(String::from("Continue")),
        ..side("On a server", items)
    }
}

fn pause_of_caster(game: &Game, is_sudden: bool) -> Page {
    let items = vec![
        Item::button(CONTINUE, "Continue"),
        graphics::entry(GRAPHICS),
        Item::button(SETTINGS, "Settings"),
        Item::button(LEAVE, "Leave the server"),
        Item::button(QUIT, "Quit"),
    ];
    Page {
        subtitle: game.wish().map_or(String::new(), |wish| wish.address.clone()),
        text: String::from("Viewers of this window see this page too."),
        is_sudden,
        back: Some(String::from("Continue")),
        ..side("Broadcasting", items)
    }
}

pub(super) fn answer_pause(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Chosen(CONTINUE) => Step::Drive(None),
        Answer::Chosen(READY) => {
            game.set_ready(!game.is_ready());
            Step::Drive(None)
        }
        Answer::Chosen(RECOVER) => Step::Drive(Some(Command::Recover)),
        Answer::Chosen(START) => Step::Drive(Some(Command::Reset)),
        Answer::Chosen(SETUP) => {
            game.open_setups();
            Step::Open(Screen::Setups { is_driving: true })
        }
        Answer::Chosen(GRAPHICS) => Step::Open(Screen::Graphics),
        Answer::Chosen(SETTINGS) => Step::Open(Screen::Settings(Sheet::new())),
        Answer::Chosen(LEAVE) => to_start_screen(game),
        Answer::Chosen(QUIT) => Step::Open(Screen::Quit),
        _ => plain(answer),
    }
}
