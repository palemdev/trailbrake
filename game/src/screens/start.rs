//! The start screen, with the car on the track behind it.

use super::first::First;
use super::sample::Sample;
use super::{coached, laps, plain, setups, side, Screen, Step};
use crate::game::Game;
use menu::{Answer, Id, Item, Kind, Page};
use pages::first::Standing;
use settings::{Setting, Sheet, LIVERIES};
use tb_types::Weather;

const DRIVE: Id = 1;
const SAMPLE: Id = 2;
const SETTINGS: Id = 3;
const QUIT: Id = 4;
const SETUP: Id = 5;
const LAPS: Id = 6;
const RACE: Id = 7;
const MULTIPLAYER: Id = 8;
const CAR: Id = 9;
const TRACK: Id = 10;
const LIVERY: Id = 11;
const AGENT: Id = 12;
const HOUR: Id = 13;
const WEATHER: Id = 14;
const FIRST: Id = 15;
const COACH: Id = 16;

pub struct Start {
    /// The player has chosen it while another car or track was on its way, and gets there once that has come.
    put_off: Option<Answer>,
}

impl Start {
    pub(super) fn new() -> Start {
        Start { put_off: None }
    }

    /// The car is above it.
    pub(super) const FOCUS: Id = DRIVE;

    pub(super) fn pass(&mut self, game: &mut Game) -> Step {
        if game.is_changing() {
            return Step::Stay;
        }
        match self.put_off.take() {
            // On the track before, there may have been opponents.
            Some(Answer::Chosen(RACE)) if !has_opponents(game) => Step::Stay,
            Some(Answer::Chosen(RACE | MULTIPLAYER)) if game.chosen_weather().is_wet() => Step::Stay,
            Some(put_off) => answer(&put_off, game),
            None => Step::Stay,
        }
    }

    /// The player wants to drive from a page above this one, but the car or the track is still on its way.
    pub(super) fn put_off_drive(&mut self) {
        self.put_off = Some(Answer::Go);
    }

    /// What the player has chosen didn't come, so nothing begins by itself.
    pub(super) fn forget(&mut self) {
        self.put_off = None;
    }

    pub(super) fn answer(&mut self, wanted: &Answer, game: &mut Game) -> Step {
        self.put_off = None;
        let goes_by_them = !matches!(wanted, Answer::Chosen(SETTINGS | QUIT | SAMPLE | FIRST));
        if game.is_changing() && goes_by_them && matches!(wanted, Answer::Chosen(_) | Answer::Go) {
            self.put_off = Some(wanted.clone());
            return Step::Stay;
        }
        answer(wanted, game)
    }

    pub(super) fn page(&self, game: &Game) -> Page {
        let mut page = page(game);
        let wanted = match self.put_off {
            Some(Answer::Go) => Some(DRIVE),
            Some(Answer::Chosen(item)) => Some(item),
            _ => None,
        };
        if let (Some(wanted), Some((track, _))) = (wanted, game.coming_track()) {
            for item in page.items.iter_mut().filter(|item| item.id == wanted) {
                item.label = format!("{}, as soon as the {track} is there", item.label);
            }
        }
        page
    }
}

/// The button for an exercise of the player's AI agent, if there is one, and all that the agent says of it.
pub(super) fn agents(id: Id, game: &Game) -> Vec<Item> {
    let Some(told) = game.agents_exercise() else { return Vec::new() };
    let name = if told.length() > 1 { format!("Start your coach's {} exercises", told.length()) } else { String::from("Start your coach's exercise") };
    let how = "The car drives up to the start by itself, and then you take over. After each attempt it waits for you.";
    vec![Item::button(id, &name), Item::text(&told.text(game.settings.present().choice(Setting::SpeedUnit) == 1)), Item::text(how)]
}

fn has_opponents(game: &Game) -> bool {
    game.options.garage.rivals_of(game.chosen_car()).is_some()
}

fn car(game: &Game) -> Item {
    let (cars, at) = (&game.options.garage, game.chosen_car());
    let options = (0..cars.count()).map(|number| String::from(cars.name(number))).collect();
    Item::new(CAR, "Car", Kind::Choice { options, at }).with_help(cars.about(at))
}

/// Whether this item changes what the car looks like.
pub(super) fn is_of_the_look(item: Id) -> bool {
    matches!(item, CAR | LIVERY)
}

fn livery(game: &Game) -> Item {
    let options = LIVERIES.iter().map(|name| String::from(*name)).collect();
    let at = game.settings.present().choice(Setting::Livery);
    Item::new(LIVERY, "Livery", Kind::Choice { options, at }).with_help("The paint of your car. In a race, no two are the same.")
}

/// `None` if there is nothing to choose from.
fn track(game: &Game) -> Option<Item> {
    let tracks = &game.options.tracks;
    let at = game.chosen_track().filter(|_| tracks.count() > 1)?;
    let options = (0..tracks.count()).map(|number| String::from(tracks.name(number))).collect();
    Some(Item::new(TRACK, "Track", Kind::Choice { options, at }).with_help(tracks.about(at)))
}

/// Whether the card has the track, and not yet the controls for whoever has never driven.
pub(super) fn has_track_card(game: &Game) -> bool {
    game.settings.present().is_on(Setting::HasDriven) || game.coming_track().is_some()
}

fn page(game: &Game) -> Page {
    let weather = game.chosen_weather();
    let mut items = vec![Item::button(DRIVE, "Drive").large().with_help("Alone on the track, for as long as you like.")];
    if game.may_drive_first() && game.first_standing() == Standing::Begun {
        items.insert(0, Item::button(FIRST, "Go on with your first drive").large().with_help("From where you stopped. There you can also leave it for good."));
    }
    if game.options.track.is_some() {
        let (garage, car) = (&game.options.garage, game.chosen_car());
        let rivals = garage.rivals_of(car);
        let race = if rivals.is_none_or(|rivals| rivals == car) {
            "Against up to 11 opponents in the same car."
        } else {
            "Against up to 11 opponents, who all drive the roadster, since they haven't practised with this car here."
        };
        let is_wet = weather.is_wet().then(|| String::from("Races are only in the dry for now."));
        let why_not = if rivals.is_none() { Some(String::from("Nobody has practised on this track.")) } else { is_wet.clone() };
        let multiplayer = Item::button(MULTIPLAYER, "Multiplayer").with_help("With others, on a server that anybody can run.");
        let multiplayer = Item { why_not: is_wet, ..multiplayer };
        items.push(Item { why_not, ..Item::button(RACE, "Race").large().with_help(race) });
        items.push(multiplayer.large());
    }
    items.extend(agents(AGENT, game).into_iter().map(|item| item.large()));
    items.extend(pages::coach::entry(COACH, game.shelf()));
    items.extend([car(game), livery(game)]);
    items.extend(track(game));
    items.push(settings::hour_item(HOUR, &game.settings));
    // The endless plane and the demo are always dry.
    if game.options.may_choose_weather() {
        let at = Weather::ALL.iter().position(|one| *one == weather).unwrap_or(0);
        items.push(settings::weather_item(WEATHER, &game.settings, at));
    }
    if game.options.has_sample_page {
        items.push(Item::button(SAMPLE, "Another drive").quiet());
    }
    if game.laps.has_track() {
        items.push(laps::entry(LAPS).quiet());
    }
    items.push(setups::entry(SETUP, game).quiet());
    items.push(Item::button(SETTINGS, "Settings").quiet());
    items.push(Item::button(QUIT, "Quit").quiet());
    let controls = || settings::controls_in_brief(game.device, &game.names, game.options.demo);
    Page {
        subtitle: game.title(),
        darkness: 0.0,
        back: Some(String::from("Quit")),
        card: if has_track_card(game) { Vec::new() } else { controls() },
        has_sign: true,
        ..side("Trailbrake", items)
    }
}

fn answer(answer: &Answer, game: &mut Game) -> Step {
    match answer {
        Answer::Picked(CAR, at) => {
            game.choose_car(*at);
            Step::Stay
        }
        Answer::Picked(LIVERY, at) => {
            game.settings.choose(Setting::Livery, *at as f64);
            Step::Stay
        }
        Answer::Picked(HOUR, at) => {
            game.settings.choose(Setting::Hour, *at as f64);
            Step::Stay
        }
        Answer::Picked(WEATHER, at) => {
            game.choose_weather(Weather::ALL.get(*at).copied().unwrap_or(Weather::Dry));
            Step::Stay
        }
        Answer::Picked(TRACK, at) => {
            game.choose_track(*at);
            Step::Stay
        }
        Answer::Chosen(DRIVE) => Step::Drive(None),
        Answer::Chosen(AGENT) => if game.begin_agents_exercise() { Step::Drive(None) } else { Step::Stay },
        Answer::Chosen(RACE) => Step::Open(Screen::Race),
        Answer::Chosen(MULTIPLAYER) => Step::Open(Screen::Multiplayer),
        Answer::Chosen(SAMPLE) => Step::Open(Screen::Sample(Sample::new(game))),
        Answer::Chosen(SETUP) => {
            game.open_setups();
            Step::Open(Screen::Setups { is_driving: false })
        }
        Answer::Chosen(LAPS) => Step::Open(Screen::Laps),
        Answer::Chosen(COACH) => Step::Open(coached::open(game)),
        Answer::Chosen(FIRST) => Step::Open(Screen::First(First::new())),
        Answer::Chosen(SETTINGS) => Step::Open(Screen::Settings(if game.may_drive_first() { Sheet::new().with_first_drive() } else { Sheet::new() })),
        Answer::Chosen(QUIT) => Step::Quit,
        Answer::Back => Step::Open(Screen::Quit),
        _ => plain(answer),
    }
}
