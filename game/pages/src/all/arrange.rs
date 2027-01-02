//! The page on which the player puts the parts of the display where they want them: by sliders, or by pulling them with the
//! mouse. Each change counts at once.

use super::side;
use hud::{Hud, Part, Spot};
use menu::{Answer, Id, Item, Kind, Page, Place, Pointing};
use settings::{Setting, Settings};
use tb_types::Event;

const PART: Id = 1;
const ACROSS: Id = 2;
const DOWN: Id = 3;
const SIZE: Id = 4;
const BACK: Id = 5;
const ALL_BACK: Id = 6;

/// Of a part that was moved, in percent.
const STEP: f64 = 0.5;
const SIZE_STEP: f64 = 5.0;
/// SDL's numbers.
const LEFT_BUTTON: u32 = 1;
const RIGHT_BUTTON: u32 = 3;
/// The mouse has to move so far before a part does, in pixels, so that a click only chooses it.
const AWAKE: f64 = 3.0;

/// The demo in a browser has no other cars, and so none of the others.
const OF_DEMO: [Part; 4] = [Part::Times, Part::Map, Part::Tyres, Part::Speed];

/// What the page goes by.
#[derive(Clone, Copy)]
pub struct Desk<'a> {
    /// The display in the picture.
    pub hud: &'a Hud,
    /// Of the window or of its middle, in pixels.
    pub size: (u32, u32),
    /// There are other places in a headset.
    pub is_in_vr: bool,
}

/// The part that the mouse holds.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    /// At which share of its width and height.
    grip: (f64, f64),
    /// In percent.
    size: f64,
    /// Where it was pressed, until it moves.
    from: Option<(f64, f64)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrange {
    chosen: Part,
    held: Option<Held>,
    is_demo: bool,
}

impl Arrange {
    pub fn new(is_demo: bool) -> Arrange {
        Arrange { chosen: Part::Times, held: None, is_demo }
    }

    pub fn parts(&self) -> &'static [Part] {
        if self.is_demo { &OF_DEMO } else { &Part::ALL }
    }

    /// The one that is being moved, or would be.
    pub fn chosen(&self) -> Part {
        self.chosen
    }

    fn spot(&self, settings: &Settings, desk: Desk<'_>) -> Spot {
        match settings.present().places(desk.is_in_vr)[self.chosen.index()] {
            Some([across, down, size]) => Spot { across, down, size },
            None => desk.hud.spot_of(self.chosen, desk.size),
        }
    }

    fn put(&self, spot: Option<Spot>, settings: &mut Settings, desk: Desk<'_>) {
        settings.choose_place(desk.is_in_vr, self.chosen.index(), spot.map(|spot| [spot.across, spot.down, spot.size]));
    }

    pub fn page(&self, settings: &Settings, desk: Desk<'_>) -> Page {
        let Spot { across, down, size } = self.spot(settings, desk);
        let places = settings.present().places(desk.is_in_vr);
        let parts = self.parts();
        let slider = |id: Id, label: &str, value: f64, (least, most, step): (f64, f64, f64)| {
            Item::new(id, label, Kind::Slider { value, least, most, step, unit: String::from("%") })
        };
        let only_if = |item: Item, is_moved: bool, why_not: &str| Item { why_not: if is_moved { None } else { Some(String::from(why_not)) }, ..item };
        let options = parts.iter().map(|part| String::from(part.name())).collect();
        let at = parts.iter().position(|part| *part == self.chosen).unwrap_or(0);
        let items = vec![
            Item::new(PART, "Part", Kind::Choice { options, at }).with_help("Its frame is orange. A click on another part chooses that one."),
            slider(ACROSS, "Left to right", across, (0.0, 100.0, STEP)).with_help("50% is exactly in the middle."),
            slider(DOWN, "Up and down", down, (0.0, 100.0, STEP)).with_help("0% is at the top, and 100% at the bottom."),
            Item {
                second: Some(String::from("Default")),
                ..slider(SIZE, "Size", size, (hud::LEAST, hud::MOST, SIZE_STEP)).with_help("Of the size of the whole display.")
            },
            only_if(
                Item::button(BACK, "Back to its place").with_help("Where the game had it. So does a right click on a part."),
                places[self.chosen.index()].is_some(),
                "It is at its usual place.",
            ),
            only_if(
                Item::button(ALL_BACK, "All as they were").with_help("Every part goes back to where the game had it."),
                parts.iter().any(|part| places[part.index()].is_some()),
                "All are at their usual places.",
            ),
        ];
        let title = if desk.is_in_vr { "Arrange the display in VR" } else { "Arrange the display" };
        Page { text: self.text(settings, desk), place: Place::Low, darkness: 0.0, ..side(title, items) }
    }

    /// Always one, so that the page keeps its height while a part is pulled across others.
    fn text(&self, settings: &Settings, desk: Desk<'_>) -> String {
        let values = settings.present();
        let is_on = |part: &Part| {
            values.is_on(match part {
                Part::Times => Setting::Times,
                Part::Table => Setting::Players,
                Part::Map => Setting::Map,
                Part::Tyres => Setting::TyreGauge,
                Part::Speed => Setting::Speed,
                Part::Radar => Setting::Radar,
                Part::Mirror => Setting::Mirror,
                Part::Ping => Setting::Ping,
            })
        };
        if !is_on(&self.chosen) {
            return String::from("This part is switched off on the page before.");
        }
        let shown: Vec<Part> = self.parts().iter().copied().filter(is_on).collect();
        match desk.hud.covering(&shown, self.chosen, desk.size) {
            Some((above, below)) => {
                let (above, below) = (short(above), short(below));
                format!("The {above} {} the {below}.", if above.ends_with('s') { "cover" } else { "covers" })
            }
            None if self.chosen == Part::Mirror => String::from("Any other part can cover the mirror."),
            None => String::from("Pull a part with the mouse, or use the sliders."),
        }
    }

    /// False if the answer is about something else, such as going back.
    pub fn answer(&mut self, answer: &Answer, settings: &mut Settings, desk: Desk<'_>) -> bool {
        self.held = None;
        let spot = self.spot(settings, desk);
        let new = match *answer {
            Answer::Picked(PART, at) => {
                self.chosen = self.parts().get(at).copied().unwrap_or(self.chosen);
                return true;
            }
            Answer::Moved(ACROSS, across) => Some(Spot { across, ..spot }),
            Answer::Moved(DOWN, down) => Some(Spot { down, ..spot }),
            Answer::Moved(SIZE, size) => Some(Spot { size, ..spot }),
            // Its usual size.
            Answer::Second(SIZE) if settings.present().places(desk.is_in_vr)[self.chosen.index()].is_none() => return true,
            Answer::Second(SIZE) => Some(Spot { size: 100.0, ..spot }),
            Answer::Chosen(BACK) => None,
            Answer::Chosen(ALL_BACK) => {
                for part in self.parts() {
                    settings.choose_place(desk.is_in_vr, part.index(), None);
                }
                return true;
            }
            Answer::Back | Answer::Go | Answer::Asked(_) => return false,
            _ => return true,
        };
        self.put(new, settings, desk);
        true
    }

    /// Has to hear of every event first. True if nothing else may. `pointing` is where the mouse is, if the event is about it.
    pub fn handle(&mut self, event: &Event, pointing: Option<Pointing>, settings: &mut Settings, desk: Desk<'_>) -> bool {
        let is_let_go = match event {
            // The part stays where it was last.
            Event::Focus(false) | Event::Minimised(true) => true,
            // Another device has taken over.
            Event::Key { down: true, .. } | Event::PadButton { down: true, .. } | Event::WheelButton { down: true, .. } => true,
            _ => false,
        };
        if is_let_go {
            self.held = None;
            return false;
        }
        // Also after another device has taken over, when the mouse points at nothing.
        if let Event::MouseButton { button: LEFT_BUTTON, down: false, .. } = event {
            return self.held.take().is_some();
        }
        let Some(Pointing { at, is_on_page }) = pointing else {
            if let Event::MouseMove { .. } = event {
                self.held = None;
            }
            return false;
        };
        match *event {
            Event::MouseMove { .. } => {
                let Some(mut held) = self.held else { return false };
                let is_asleep = held.from.is_some_and(|from| (at.0 - from.0).abs().max((at.1 - from.1).abs()) < AWAKE);
                if !is_asleep {
                    held.from = None;
                    self.held = Some(held);
                    let spot = desk.hud.spot_under(self.chosen, held.grip, at, held.size, true, desk.size);
                    self.put(Some(spot), settings, desk);
                }
                true
            }
            Event::MouseButton { button: LEFT_BUTTON, down: true, .. } => {
                self.held = None;
                let Some(part) = self.part_at(at, is_on_page, desk) else { return false };
                self.chosen = part;
                let grip = desk.hud.grip(part, at.0, at.1, desk.size);
                self.held = Some(Held { grip, size: self.spot(settings, desk).size, from: Some(at) });
                true
            }
            Event::MouseButton { button: RIGHT_BUTTON, down: true, .. } => {
                let Some(part) = self.part_at(at, is_on_page, desk) else { return false };
                self.held = None;
                self.chosen = part;
                self.put(None, settings, desk);
                true
            }
            _ => false,
        }
    }

    /// The chosen part is on top of the page, and the others are below it.
    fn part_at(&self, (x, y): (f64, f64), is_on_page: bool, desk: Desk<'_>) -> Option<Part> {
        if desk.hud.is_part_at(self.chosen, x, y, desk.size) {
            Some(self.chosen)
        } else if is_on_page {
            None
        } else {
            desk.hud.part_at(self.parts(), x, y, desk.size)
        }
    }
}

/// Within a sentence.
fn short(part: Part) -> &'static str {
    match part {
        Part::Times => "times",
        Part::Table => "list",
        Part::Map => "map",
        Part::Tyres => "tyres",
        Part::Speed => "speed",
        Part::Radar => "radar",
        Part::Mirror => "mirror",
        Part::Ping => "ping",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::all::player::tests::info;
    use hud::Layout;
    use menu::{Device, Menu};
    use settings::Values;
    use tb_types::{PadId, Texture};

    const SIZE: (u32, u32) = (1920, 1080);
    /// Of the window beside the middle of three monitors.
    const BESIDE: u32 = 1920;

    /// The page as the game has it, in a window over one monitor or three.
    struct Game {
        arrange: Arrange,
        menu: Menu,
        hud: Hud,
        settings: Settings,
        beside: u32,
    }

    impl Game {
        fn new(beside: u32) -> Game {
            let mut menu = Menu::new(Texture(1), Device::Mouse);
            menu.open(None);
            menu.set_beside(beside, beside);
            let mut game = Game {
                arrange: Arrange::new(false),
                menu,
                hud: Hud::new(&info(), Texture(1)),
                settings: Settings::new(Values::standard()),
                beside,
            };
            game.frame();
            game
        }

        fn page(&self) -> Page {
            self.arrange.page(&self.settings, Desk { hud: &self.hud, size: SIZE, is_in_vr: false })
        }

        fn frame(&mut self) {
            let spot = |place: Option<[f64; 3]>| place.map(|[across, down, size]| Spot { across, down, size });
            self.hud.set_layout(Layout { spots: self.settings.present().places(false).map(spot) });
            let page = self.page();
            self.menu.quads(&page, SIZE, 0.0);
        }

        /// True if it went to the parts and not to the page.
        fn event(&mut self, event: Event) -> bool {
            let pointing = self.menu.pointing(&event);
            let desk = Desk { hud: &self.hud, size: SIZE, is_in_vr: false };
            let is_taken = self.arrange.handle(&event, pointing, &mut self.settings, desk);
            if !is_taken {
                let mut answers = Vec::new();
                let page = self.page();
                self.menu.handle(&event, &page, &mut answers);
                for answer in &answers {
                    self.arrange.answer(answer, &mut self.settings, Desk { hud: &self.hud, size: SIZE, is_in_vr: false });
                }
            }
            self.frame();
            is_taken
        }

        fn button(&mut self, button: u32, down: bool, x: i32, y: i32) -> bool {
            let at = [x + self.beside as i32, y];
            self.event(Event::MouseButton { button, down, at })
        }

        fn go(&mut self, x: i32, y: i32) -> bool {
            let at = [x + self.beside as i32, y];
            self.event(Event::MouseMove { x: 0.0, y: 0.0, at })
        }

        fn place(&self, part: Part) -> Option<[f64; 3]> {
            self.settings.saved().places(false)[part.index()]
        }

        /// Left and top.
        fn corner(&self, part: Part) -> (f64, f64) {
            let area = self.hud.area_of(part, SIZE);
            (area.x, area.y)
        }
    }

    /// It is 372 by 188, from 24 and 868.
    #[test]
    fn a_part_is_pulled_by_the_mouse() {
        for beside in [0, BESIDE] {
            let mut game = Game::new(beside);
            assert!(!game.go(100, 900) && game.arrange.chosen() == Part::Times);
            // A click alone chooses it, and so does a hand that shakes.
            assert!(game.button(LEFT_BUTTON, true, 100, 900) && game.go(102, 899) && game.button(LEFT_BUTTON, false, 102, 899));
            assert!(game.arrange.chosen() == Part::Tyres && game.place(Part::Tyres).is_none());
            assert!(!game.go(300, 600) && game.place(Part::Tyres).is_none());
            // It stays below the pointer as it was taken, step by step, also over the page.
            assert!(game.button(LEFT_BUTTON, true, 100, 900));
            for (x, y) in [(110, 890), (400, 700), (960, 800), (1000, 300)] {
                assert!(game.go(x, y));
                let (left, top) = game.corner(Part::Tyres);
                assert!((left - (x as f64 - 76.0)).abs() < 1.6 && (top - (y as f64 - 32.0)).abs() < 1.6, "{x} {y} {left} {top}");
            }
            assert!(game.button(LEFT_BUTTON, false, 1000, 300));
            let there = game.place(Part::Tyres);
            assert!(there.is_some() && !game.go(50, 50) && game.place(Part::Tyres) == there);
            // Beyond the window it stops at the margin.
            game.button(LEFT_BUTTON, true, 1000, 300);
            game.go(-5000, 5000);
            assert!(game.place(Part::Tyres) == Some([0.0, 100.0, 100.0]));
            game.button(LEFT_BUTTON, false, -5000, 5000);
            assert!(game.button(RIGHT_BUTTON, true, 100, 900) && game.place(Part::Tyres).is_none());
            // No other part has moved.
            assert!(Part::ALL.iter().all(|part| game.place(*part).is_none()));
        }
    }

    #[test]
    fn a_held_part_stays_where_it_was_when_something_else_happens() {
        for event in [Event::Focus(false), Event::Minimised(true), Event::Key { scancode: 81, down: true }] {
            let mut game = Game::new(0);
            game.button(LEFT_BUTTON, true, 100, 900);
            game.go(400, 700);
            let there = game.place(Part::Tyres);
            assert!(there.is_some() && !game.event(event) && game.place(Part::Tyres) == there);
            game.go(700, 500);
            assert!(game.place(Part::Tyres) == there);
        }
        // Somebody knocks against a gamepad, and lets the mouse go before it moves again, or after.
        for lets_go_first in [true, false] {
            let mut game = Game::new(0);
            game.button(LEFT_BUTTON, true, 100, 900);
            game.go(400, 700);
            let there = game.place(Part::Tyres);
            game.event(Event::PadAxis { pad: PadId(1), axis: 0, value: 0.9 });
            assert!(game.menu.device() != Device::Mouse);
            if lets_go_first {
                game.button(LEFT_BUTTON, false, 400, 700);
            }
            for x in [401, 500, 600, 700] {
                game.go(x, 500);
            }
            assert!(there.is_some() && game.place(Part::Tyres) == there, "{lets_go_first}");
        }
    }

    /// The page is over all parts but the chosen one.
    #[test]
    fn the_page_is_between_the_chosen_part_and_the_others() {
        let mut game = Game::new(0);
        for part in [Part::Map, Part::Tyres] {
            game.settings.choose_place(false, part.index(), Some([50.0, 90.0, 100.0]));
        }
        game.frame();
        // The page has it, and nothing is pulled.
        assert!(!game.button(LEFT_BUTTON, true, 960, 900) && !game.go(960, 500) && game.place(Part::Tyres) == Some([50.0, 90.0, 100.0]));
        assert!(!game.button(LEFT_BUTTON, false, 960, 500));
        game.arrange.chosen = Part::Tyres;
        game.frame();
        assert!(game.button(LEFT_BUTTON, true, 960, 900) && game.go(960, 500) && game.place(Part::Tyres) != Some([50.0, 90.0, 100.0]));
        assert!(game.place(Part::Map) == Some([50.0, 90.0, 100.0]));
    }

    #[test]
    fn the_sliders_begin_where_the_part_is() {
        let mut game = Game::new(0);
        let answer = |game: &mut Game, answer: Answer, is_in_vr: bool| {
            let done = game.arrange.answer(&answer, &mut game.settings, Desk { hud: &game.hud, size: SIZE, is_in_vr });
            game.frame();
            done
        };
        assert!(answer(&mut game, Answer::Picked(PART, Part::Speed.index()), false) && game.arrange.chosen() == Part::Speed);
        assert!(game.place(Part::Speed).is_none());
        assert!(answer(&mut game, Answer::Second(super::SIZE), false) && game.place(Part::Speed).is_none());
        // It is at the bottom right.
        assert!(answer(&mut game, Answer::Moved(ACROSS, 50.0), false) && game.place(Part::Speed) == Some([50.0, 100.0, 100.0]));
        assert!(answer(&mut game, Answer::Moved(super::SIZE, 120.0), false) && game.place(Part::Speed) == Some([50.0, 100.0, 120.0]));
        // In a headset it has another place.
        assert!(answer(&mut game, Answer::Moved(DOWN, 10.0), true));
        assert!(game.settings.saved().places(true)[Part::Speed.index()].is_some_and(|place| place[1] == 10.0));
        assert!(game.place(Part::Speed) == Some([50.0, 100.0, 120.0]));
        assert!(answer(&mut game, Answer::Chosen(ALL_BACK), false) && game.place(Part::Speed).is_none());
        assert!(game.settings.saved().places(true)[Part::Speed.index()].is_some());
        assert!(!answer(&mut game, Answer::Back, false));
    }

    #[test]
    fn the_page_says_what_covers_what() {
        let mut game = Game::new(0);
        game.settings.choose_place(false, Part::Map.index(), Some([0.0, 0.0, 100.0]));
        game.frame();
        assert!(game.page().text == "The map covers the times.");
        game.settings.choose(Setting::Times, 0.0);
        assert!(game.page().text.contains("switched off"));
        // What is off covers nothing.
        game.arrange.chosen = Part::Map;
        assert!(!game.page().text.contains("cover"));
        // The demo has none of what needs other cars.
        let Kind::Choice { options, .. } = Arrange::new(true).page(&game.settings, Desk { hud: &game.hud, size: SIZE, is_in_vr: false }).items[0].kind.clone() else { panic!() };
        assert!(options.len() == 4);
    }
}
