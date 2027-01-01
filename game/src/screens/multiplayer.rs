//! Where to drive with others, and as whom.

use super::{plain, side, Screen, Step};
use crate::game::Game;
use crate::online::Wish;
use crate::servers::MOST_ADDRESS;
use menu::{Answer, Id, Item, Kind, Page, Place};
use wire::{MOST_CODE, MOST_NAME};

const NAME: Id = 1;
const ADDRESS: Id = 2;
const JOIN: Id = 3;
const CODE: Id = 4;
const BROADCAST: Id = 5;
/// And from here on, one for each of the last servers.
const LAST: Id = 100;
/// And from here on, one for each server of the list.
const LISTED: Id = 1000;

pub(super) fn page(game: &Game) -> Page {
    let servers = &game.servers;
    let field = |id: Id, label: &str, text: &str, most: usize, empty: &str| Item {
        second: Some(String::from("Clear")),
        ..Item::new(id, label, Kind::Field { text: String::from(text), most, empty: String::from(empty), is_hidden: id == CODE })
    };
    let listing = &servers.listing;
    let columns = ["Track", "Car", "Time", "Drivers"].map(String::from).to_vec();
    let mut items: Vec<Item> = Vec::new();
    if let Some(remark) = listing.remark() {
        items.extend([Item::heading("Servers"), Item::text(remark)]);
    }
    // Apart, since anybody can give a server the name of an official one.
    let (official, others): (Vec<_>, Vec<_>) = listing.rows(&game.options.garage, &game.options.tracks).into_iter().partition(|row| row.is_official);
    for (heading, rows) in [("Official servers", official), ("Players' servers", others)] {
        if !rows.is_empty() {
            items.push(Item::new(0, heading, Kind::Heading(columns.clone())));
        }
        items.extend(rows.into_iter().map(|row| Item {
            why_not: row.why_not,
            ..Item::new(LISTED + row.number as Id, &row.name, Kind::Row(row.cells.to_vec())).with_help(&row.help)
        }));
    }
    items.extend([
        Item::heading("By address"),
        field(ADDRESS, "Server", &servers.address, MOST_ADDRESS, "a name or an address")
            .with_help("Whoever runs the server knows it. A port other than the usual one comes after a colon."),
        field(NAME, "Your name", &servers.name, MOST_NAME, "Driver").with_help("The others see it above your car."),
        Item { why_not: servers.why_not(), ..Item::button(JOIN, "Join").large() },
        Item::heading("Show a race to viewers"),
        field(CODE, "Code", &servers.code, MOST_CODE, "none")
            .with_help("Some servers want one from whoever broadcasts. Whoever runs the server knows it."),
        Item { why_not: servers.why_not(), ..Item::button(BROADCAST, "Join as broadcaster") }
            .with_help("You have no car and take no driver's place, and see everybody's."),
    ]);
    if !servers.last().is_empty() {
        items.push(Item::heading("Where you were last"));
        items.extend(servers.last().iter().enumerate().map(|(i, address)| Item {
            second: Some(String::from("Forget")),
            ..Item::button(LAST + i as Id, address)
        }));
    }
    Page { subtitle: String::from("Everybody drives the server's car"), place: Place::Wide, ..side("Multiplayer", items) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    let last = |id: Id, game: &Game| match id.checked_sub(LISTED) {
        Some(number) => game.servers.listing.address(number as usize).map(String::from),
        None => id.checked_sub(LAST).and_then(|i| game.servers.last().get(i as usize)).cloned(),
    };
    match answer {
        Answer::Typed(NAME, text) => {
            game.servers.name = text.clone();
            game.servers.keep();
            Step::Stay
        }
        Answer::Typed(ADDRESS, text) => {
            game.servers.address = text.clone();
            Step::Stay
        }
        Answer::Typed(CODE, text) => {
            game.servers.code = text.clone();
            Step::Stay
        }
        Answer::Second(CODE) => {
            game.servers.code.clear();
            Step::Stay
        }
        Answer::Second(NAME) => {
            game.servers.name.clear();
            game.servers.keep();
            Step::Stay
        }
        Answer::Second(ADDRESS) => {
            game.servers.address.clear();
            Step::Stay
        }
        Answer::Second(id) => {
            if let Some(address) = last(*id, game) {
                game.servers.forget(&address);
            }
            Step::Stay
        }
        // Enter in the field of the address goes on at once too, if it is one.
        Answer::Chosen(JOIN | ADDRESS) if game.servers.why_not().is_none() => join(game, false),
        Answer::Chosen(BROADCAST | CODE) if game.servers.why_not().is_none() => join(game, true),
        Answer::Chosen(id) => match last(*id, game) {
            Some(address) => {
                game.servers.address = address;
                join(game, false)
            }
            None => Step::Stay,
        },
        // The control that pauses would begin a drive alone.
        Answer::Go => Step::Stay,
        _ => plain(answer),
    }
}

fn join(game: &mut Game, casts: bool) -> Step {
    let servers = &game.servers;
    let casts = casts.then(|| servers.code.clone());
    let wish = Wish { address: String::from(servers.address.trim()), name: servers.player(), casts };
    if game.join(wish) { Step::Open(Screen::Connecting) } else { Step::Stay }
}
