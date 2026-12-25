//! Where to drive with others, and as whom.

use super::{plain, side, Screen, Step};
use crate::game::Game;
use crate::online::Wish;
use crate::servers::MOST_ADDRESS;
use menu::{Answer, Id, Item, Kind, Page};
use wire::MOST_NAME;

const NAME: Id = 1;
const ADDRESS: Id = 2;
const JOIN: Id = 3;
/// And from here on, one for each of the last servers.
const LAST: Id = 100;

pub(super) fn page(game: &Game) -> Page {
    let servers = &game.servers;
    let field = |id: Id, label: &str, text: &str, most: usize, empty: &str| Item {
        second: Some(String::from("Clear")),
        ..Item::new(id, label, Kind::Field { text: String::from(text), most, empty: String::from(empty) })
    };
    let mut items = vec![
        field(ADDRESS, "Server", &servers.address, MOST_ADDRESS, "a name or an address")
            .with_help("Whoever runs the server knows it. A port other than the usual one comes after a colon."),
        field(NAME, "Your name", &servers.name, MOST_NAME, "Driver").with_help("The others see it above your car."),
        Item { why_not: servers.why_not(), ..Item::button(JOIN, "Join") },
    ];
    if !servers.last().is_empty() {
        items.push(Item::heading("Where you were last"));
        items.extend(servers.last().iter().enumerate().map(|(i, address)| Item {
            second: Some(String::from("Forget")),
            ..Item::button(LAST + i as Id, address)
        }));
    }
    Page { subtitle: String::from("Everybody drives the roadster"), ..side("Multiplayer", items) }
}

pub(super) fn answer(answer: &Answer, game: &mut Game) -> Step {
    let last = |id: Id, game: &Game| id.checked_sub(LAST).and_then(|i| game.servers.last().get(i as usize)).cloned();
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
        Answer::Chosen(JOIN | ADDRESS) if game.servers.why_not().is_none() => join(game),
        Answer::Chosen(id) => match last(*id, game) {
            Some(address) => {
                game.servers.address = address;
                join(game)
            }
            None => Step::Stay,
        },
        // The control that pauses would begin a drive alone.
        Answer::Go => Step::Stay,
        _ => plain(answer),
    }
}

fn join(game: &mut Game) -> Step {
    let wish = Wish { address: String::from(game.servers.address.trim()), name: game.servers.player() };
    if game.join(wish) { Step::Open(Screen::Connecting) } else { Step::Stay }
}
