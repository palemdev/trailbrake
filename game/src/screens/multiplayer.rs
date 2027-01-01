//! Where to drive with others, and as whom: the official servers first, and on pages of their own all others and what only
//! whoever broadcasts needs.

use super::{plain, side, Screen, Step};
use crate::game::Game;
use crate::online::Wish;
use crate::servers::{Servers, MOST_ADDRESS};
use canvas::Icon;
use menu::{Answer, Id, Item, Kind, Page, Place};
use wire::{MOST_CODE, MOST_NAME};

const NAME: Id = 1;
const ADDRESS: Id = 2;
const JOIN: Id = 3;
const CODE: Id = 4;
const BROADCAST: Id = 5;
const OTHERS: Id = 6;
/// In place of the official servers. Once they are there, the focus goes from here to the first of them.
const NONE: Id = 7;
/// And from here on, one for each of the last servers.
const LAST: Id = 100;
/// And from here on, one for each server of the list.
const LISTED: Id = 1000;

fn field(id: Id, label: &str, text: &str, most: usize, empty: &str) -> Item {
    Item {
        second: Some(String::from("Clear")),
        ..Item::new(id, label, Kind::Field { text: String::from(text), most, empty: String::from(empty), is_hidden: id == CODE })
    }
}

fn address(game: &Game) -> Item {
    field(ADDRESS, "Address", &game.servers.address, MOST_ADDRESS, "a name or an address")
        .with_help("Whoever runs the server knows it. A port other than the usual one comes after a colon.")
}

pub(super) fn page(game: &Game) -> Page {
    let servers = &game.servers;
    let rows = servers.listing.rows(&game.options.garage, &game.options.tracks, true);
    let mut items = vec![Item::heading("Official servers")];
    items.extend(rows.into_iter().map(|row| {
        let [track, car, time, drivers] = &row.cells;
        let map = row.path.as_ref().and_then(|path| game.sketches.of(path)).cloned();
        let marks = vec![(Icon::of_minute(row.minute), time.clone()), (Icon::Person, drivers.clone())];
        let tile = Kind::Tile { map, about: car.clone(), marks };
        Item { why_not: row.why_not, ..Item::new(LISTED + row.number as Id, track, tile) }
            .large()
            .with_help(&format!("{}. Everybody drives the {car}.", row.name))
    }));
    if items.len() == 1 {
        let why_not = servers.listing.remark().unwrap_or("No official server is running right now.");
        let label = if servers.listing.is_new() { "Looking for servers" } else { "None right now" };
        items.push(Item { why_not: Some(String::from(why_not)), ..Item::button(NONE, label).large() });
    }
    items.push(field(NAME, "Your name", &servers.name, MOST_NAME, "Driver").with_help("The others see it above your car."));
    items.push(Item::button(OTHERS, "Other servers").quiet().with_help("Those that players run, and how to join a friend by address."));
    Page { place: Place::Wide, ..side("Multiplayer", items) }
}

/// Those that others run.
pub(super) fn others(game: &Game) -> Page {
    let servers = &game.servers;
    let rows = servers.listing.rows(&game.options.garage, &game.options.tracks, false);
    let mut items = vec![
        Item::heading("By address"),
        address(game),
        Item { why_not: servers.why_not(), ..Item::button(JOIN, "Join") },
    ];
    items.extend(servers.last().iter().enumerate().map(|(i, address)| Item {
        second: Some(String::from("Forget")),
        ..Item::button(LAST + i as Id, address).with_help("You were there before.")
    }));
    items.push(Item::new(0, "Players' servers", Kind::Heading(["Track", "Car", "Time", "Drivers"].map(String::from).to_vec())));
    let heads = items.len();
    items.extend(rows.into_iter().map(|row| Item {
        why_not: row.why_not,
        ..Item::new(LISTED + row.number as Id, &row.name, Kind::Row(row.cells.to_vec())).with_help(&row.help)
    }));
    if items.len() == heads {
        items.push(Item::text(servers.listing.remark().unwrap_or("None is running right now.")));
    }
    items.push(Item::button(BROADCAST, "Broadcast a race").quiet().with_help("For a stream: you have no car, and see everybody's."));
    Page { place: Place::Wide, ..side("Other servers", items) }
}

/// For who shows a race to viewers.
pub(super) fn broadcast(game: &Game) -> Page {
    let servers = &game.servers;
    let items = vec![
        address(game),
        field(CODE, "Code", &servers.code, MOST_CODE, "none").with_help("Some servers want one from whoever broadcasts. Whoever runs the server knows it."),
        Item { why_not: servers.why_not(), ..Item::button(BROADCAST, "Join as broadcaster").large() }
            .with_help("You have no car and take no driver's place, and see everybody's."),
    ];
    side("Broadcast a race", items)
}

/// Of all three pages. `casts` on the one for broadcasters.
pub(super) fn answer(answer: &Answer, game: &mut Game, casts: bool) -> Step {
    let servers = &mut game.servers;
    let last = |id: Id, servers: &Servers| id.checked_sub(LAST).and_then(|i| servers.last().get(i as usize)).cloned();
    match answer {
        Answer::Typed(NAME, text) => {
            servers.name = text.clone();
            servers.keep();
        }
        Answer::Typed(ADDRESS, text) => servers.address = text.clone(),
        Answer::Typed(CODE, text) => servers.code = text.clone(),
        Answer::Second(CODE) => servers.code.clear(),
        Answer::Second(NAME) => {
            servers.name.clear();
            servers.keep();
        }
        Answer::Second(ADDRESS) => servers.address.clear(),
        Answer::Second(id) => {
            if let Some(address) = last(*id, servers) {
                servers.forget(&address);
            }
        }
        Answer::Chosen(OTHERS) => return Step::Open(Screen::OtherServers),
        Answer::Chosen(BROADCAST) if !casts => return Step::Open(Screen::Broadcast),
        // The code comes after the address there, and a server counts each wrong one.
        Answer::Chosen(ADDRESS) if casts => {}
        // Enter in a field goes on at once too, if there is an address.
        Answer::Chosen(JOIN | ADDRESS | BROADCAST | CODE) => {
            if servers.why_not().is_none() {
                let address = servers.address.clone();
                return join(game, &address, casts);
            }
        }
        Answer::Chosen(id) => {
            let listed = id.checked_sub(LISTED).and_then(|number| servers.listing.address(number as usize)).map(String::from);
            if let Some(address) = listed.or(last(*id, servers)) {
                // Whoever broadcasts from there next finds it on that page.
                if !servers.listing.is_official(&address) {
                    servers.address = address.clone();
                }
                return join(game, &address, false);
            }
        }
        // The control that pauses would begin a drive alone.
        Answer::Go => {}
        _ => return plain(answer),
    }
    Step::Stay
}

fn join(game: &mut Game, address: &str, casts: bool) -> Step {
    let servers = &game.servers;
    let wish = Wish { address: String::from(address.trim()), name: servers.player(), casts: casts.then(|| servers.code.clone()) };
    if game.join(wish) { Step::Open(Screen::Connecting) } else { Step::Stay }
}
