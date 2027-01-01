mod pointing;

use super::drawing::readable;
use super::drawing::written;
use super::layout::{layout, View};
use super::navigation::stepped;
use super::{Answer, Device, Entrance, Item, Kind, Menu, Page, Place, Press, WheelHints};
use math::vec3;
use canvas::{Icon, Map, Canvas, Sheet};
use tb_types::{Event, PadId, PadKind, Quad, Texture, WheelId, WHITE};

const LETTERS: Texture = WHITE;
const PAD: PadId = PadId(7);
/// Of windows, from a small one to a tall and to a very wide one.
const SIZES: [(u32, u32); 8] =
    [(640, 360), (800, 600), (1280, 720), (1920, 1080), (2560, 1440), (3440, 1440), (3840, 2160), (1080, 1920)];

fn item(id: u32, kind: Kind) -> Item {
    Item::new(id, "An item", kind).with_help("A line that says what it does.")
}

fn slider(value: f64) -> Kind {
    Kind::Slider { value, least: 0.0, most: 100.0, step: 5.0, unit: String::from("%") }
}

fn page(items: Vec<Item>) -> Page {
    Page {
        title: String::from("A page"),
        subtitle: String::from("Falkenbruch, roadster"),
        text: String::new(),
        tabs: Vec::new(),
        tab: 0,
        items,
        place: Place::Side,
        darkness: 0.5,
        is_sudden: false,
        back: Some(String::from("Back")),
        card: Vec::new(),
        has_sign: false,
    }
}

/// A heading, buttons 1 and 2, a switch, a choice, a slider, a fact and button 6.
fn full() -> Page {
    let options = vec![String::from("km/h"), String::from("mph")];
    page(vec![
        Item::heading("Things"),
        item(1, Kind::Button),
        item(2, Kind::Button),
        item(3, Kind::Switch(false)),
        item(4, Kind::Choice { options, at: 0 }),
        item(5, slider(50.0)),
        Item::fact("Throttle", "Right trigger"),
        item(6, Kind::Button),
    ])
}

fn key(scancode: u32, down: bool) -> Event {
    Event::Key { scancode, down }
}

fn button(button: u32, down: bool) -> Event {
    Event::PadButton { pad: PAD, button, down }
}

fn stick(axis: u32, value: f32) -> Event {
    Event::PadAxis { pad: PAD, axis, value }
}

const UP: u32 = 82;
const DOWN: u32 = 81;
const LEFT: u32 = 80;
const RIGHT: u32 = 79;
const ENTER: u32 = 40;
const ESCAPE: u32 = 41;
const DELETE: u32 = 76;
const W: u32 = 26;

struct Player {
    menu: Menu,
    page: Page,
}

impl Player {
    fn on(page: Page) -> Player {
        let mut menu = Menu::new(LETTERS, Device::Keyboard);
        menu.open(None);
        let mut player = Player { menu, page };
        player.wait(0.0);
        player
    }

    fn does(&mut self, event: Event) -> Vec<Answer> {
        let mut answers = Vec::new();
        self.menu.handle(&event, &self.page, &mut answers);
        answers
    }

    /// Whether the page had a use for it.
    fn uses(&mut self, event: Event) -> bool {
        self.menu.handle(&event, &self.page, &mut Vec::new())
    }

    fn taps(&mut self, scancode: u32) -> Vec<Answer> {
        let mut answers = self.does(key(scancode, true));
        answers.extend(self.does(key(scancode, false)));
        answers
    }

    fn wait(&mut self, seconds: f64) -> Vec<Answer> {
        let mut answers = Vec::new();
        self.menu.pass(seconds, &self.page, &mut answers);
        answers
    }

    fn drawn(&mut self) -> String {
        format!("{:?}", self.menu.quads(&self.page, (1920, 1080), 0.0))
    }

    fn focus(&self) -> u32 {
        self.menu.focus().unwrap()
    }
}

#[test]
fn the_focus_skips_what_cannot_be_chosen_and_goes_round() {
    let mut player = Player::on(full());
    assert!(player.focus() == 1);
    for next in [2, 3, 4, 5, 6, 1] {
        assert!(player.taps(DOWN).is_empty());
        assert!(player.focus() == next);
    }
    player.taps(UP);
    assert!(player.focus() == 6);
}

#[test]
fn a_held_direction_repeats_and_stops_at_the_end() {
    let mut player = Player::on(full());
    player.does(key(DOWN, true));
    assert!(player.focus() == 2);
    player.wait(0.39);
    assert!(player.focus() == 2);
    player.wait(0.02);
    assert!(player.focus() == 3);
    player.wait(0.1);
    assert!(player.focus() == 4);
    for _ in 0..20 {
        player.wait(0.1);
    }
    assert!(player.focus() == 6);
    player.does(key(DOWN, false));
    player.taps(DOWN);
    assert!(player.focus() == 1);
    player.wait(5.0);
    assert!(player.focus() == 1);
}

#[test]
fn a_long_frame_repeats_only_a_few_times() {
    let mut player = Player::on(page((1..=40).map(|id| item(id, Kind::Button)).collect()));
    player.does(key(DOWN, true));
    player.wait(30.0);
    assert!(player.focus() <= 5);
}

#[test]
fn each_kind_gives_its_answer() {
    let mut player = Player::on(full());
    assert!(player.taps(ENTER) == [Answer::Chosen(1)]);
    assert!(player.taps(RIGHT).is_empty());
    player.menu.open(Some(3));
    assert!(player.taps(ENTER) == [Answer::Switched(3, true)]);
    assert!(player.taps(RIGHT) == [Answer::Switched(3, true)]);
    assert!(player.taps(LEFT).is_empty());
    player.menu.open(Some(4));
    assert!(player.taps(ENTER) == [Answer::Picked(4, 1)]);
    assert!(player.taps(RIGHT) == [Answer::Picked(4, 1)]);
    assert!(player.taps(LEFT).is_empty());
    player.menu.open(Some(5));
    assert!(player.taps(ENTER).is_empty());
    assert!(player.taps(RIGHT) == [Answer::Moved(5, 55.0), Answer::LetGo(5)]);
    assert!(player.taps(LEFT) == [Answer::Moved(5, 45.0), Answer::LetGo(5)]);
    assert!(player.taps(ESCAPE) == [Answer::Back]);
}

#[test]
fn a_slider_is_let_go_whatever_ends_it() {
    let ends = [key(RIGHT, false), key(DOWN, true), Event::Focus(false), Event::Minimised(true)];
    for end in ends {
        let mut player = Player::on(full());
        player.menu.open(Some(5));
        assert!(player.does(key(RIGHT, true)) == [Answer::Moved(5, 55.0)]);
        assert!(player.does(end) == [Answer::LetGo(5)]);
        player.does(key(DOWN, false));
        assert!(player.wait(1.0).is_empty());
    }
    let mut player = Player::on(full());
    player.menu.open(Some(5));
    player.does(button(14, true));
    assert!(player.does(Event::PadRemoved(PadId(8))).is_empty());
    assert!(player.does(Event::PadRemoved(PAD)) == [Answer::LetGo(5)]);
    assert!(player.wait(1.0).is_empty());
}

#[test]
fn a_slider_keeps_to_its_steps_and_ends() {
    assert!(stepped(50.0, 0.0, 100.0, 5.0, true) == 55.0);
    assert!(stepped(52.0, 0.0, 100.0, 5.0, true) == 55.0);
    assert!(stepped(52.0, 0.0, 100.0, 5.0, false) == 50.0);
    assert!(stepped(100.0, 0.0, 100.0, 5.0, true) == 100.0);
    assert!(stepped(0.0, 0.0, 100.0, 5.0, false) == 0.0);
    assert!(stepped(f64::NAN, 0.0, 100.0, 5.0, true).is_finite());
    assert!(stepped(7.0, 0.0, 100.0, 0.0, true) == 7.0);
    // All steps of a tenth, up and down again, without drifting off.
    let mut value = 0.0;
    for _ in 0..10 {
        value = stepped(value, 0.0, 1.0, 0.1, true);
    }
    assert!(value == 1.0);
    for _ in 0..10 {
        value = stepped(value, 0.0, 1.0, 0.1, false);
    }
    assert!(value == 0.0);
}

#[test]
fn a_press_is_used_only_if_the_page_has_a_use_for_it() {
    let mut player = Player::on(full());
    assert!(player.uses(key(DOWN, true)) && !player.uses(key(DOWN, false)));
    assert!(player.uses(key(ENTER, true)) && player.uses(key(ESCAPE, true)));
    assert!(!player.uses(key(W, true)));
    // On a button, left and right do nothing, and neither does the second action. Without tabs, their keys don't.
    assert!(!player.uses(key(LEFT, true)) && !player.uses(key(DELETE, true)) && !player.uses(button(9, true)));
    assert!(!player.uses(stick(1, 1.0)));
    let mut empty = Player { menu: Menu::new(LETTERS, Device::Keyboard), page: page(Vec::new()) };
    empty.menu.open(None);
    assert!(!empty.uses(key(DOWN, true)) && !empty.uses(key(ENTER, true)) && empty.uses(key(ESCAPE, true)));
}

#[test]
fn the_stick_counts_once_it_was_near_its_middle() {
    let mut player = Player::on(full());
    player.menu.watch(&stick(1, 0.9));
    player.menu.open(None);
    player.wait(0.0);
    player.does(stick(1, 1.0));
    player.wait(1.0);
    assert!(player.focus() == 1);
    player.does(stick(1, 0.3));
    player.does(stick(1, 0.5));
    assert!(player.focus() == 1);
    player.does(stick(1, 0.7));
    assert!(player.focus() == 2);
    // It wobbles, and is still held.
    player.does(stick(1, 0.45));
    player.does(stick(1, 0.7));
    assert!(player.focus() == 2);
    player.wait(0.41);
    assert!(player.focus() == 3);
    player.does(stick(1, 0.2));
    assert!(player.wait(1.0).is_empty() && player.focus() == 3);
    player.does(stick(1, -0.8));
    assert!(player.focus() == 2);
    // Another axis is none of ours, and a wrong number is no direction.
    player.does(stick(5, 1.0));
    player.does(stick(1, f32::NAN));
    assert!(player.focus() == 2);
}

#[test]
fn a_sudden_page_waits_until_it_can_be_read() {
    let mut player = Player::on(Page { is_sudden: true, ..full() });
    assert!(player.uses(key(ENTER, true)));
    assert!(player.taps(ENTER).is_empty() && player.taps(ESCAPE).is_empty());
    player.taps(DOWN);
    assert!(player.focus() == 2);
    player.wait(0.31);
    assert!(player.taps(ENTER) == [Answer::Chosen(2)] && player.taps(ESCAPE) == [Answer::Back]);
}

#[test]
fn what_cannot_be_used_can_be_read_but_not_chosen() {
    let mut items = full().items;
    for one in &mut items {
        one.why_not = Some(String::from("Not on this track"));
        one.second = Some(String::from("Default"));
    }
    let mut player = Player::on(page(items));
    for _ in 0..6 {
        for scancode in [ENTER, LEFT, RIGHT, DELETE] {
            assert!(player.taps(scancode).is_empty());
        }
        player.taps(DOWN);
    }
}

#[test]
fn the_focus_stays_with_its_item_or_near_it() {
    let mut player = Player::on(full());
    player.menu.open(Some(4));
    player.wait(0.0);
    player.page.items.remove(1);
    player.wait(0.0);
    assert!(player.focus() == 4);
    player.page.items.remove(3);
    player.wait(0.0);
    assert!(player.focus() == 5);
    player.page.items.truncate(2);
    player.wait(0.0);
    assert!(player.focus() == 2);
    player.page.items.clear();
    player.wait(0.0);
    assert!(player.taps(ENTER).is_empty() && player.taps(DOWN).is_empty());
}

#[test]
fn tabs_go_round() {
    let tabs = vec![String::from("Driving"), String::from("Display"), String::from("Sound")];
    let mut player = Player::on(Page { tabs, ..full() });
    assert!(player.taps(78) == [Answer::Tab(1)] && player.taps(75) == [Answer::Tab(2)]);
    player.page.tab = 2;
    assert!(player.does(button(10, true)) == [Answer::Tab(0)] && player.does(button(9, true)) == [Answer::Tab(1)]);
}

#[test]
fn hints_go_by_the_device_used_last() {
    let mut player = Player::on(full());
    let by_keys = player.drawn();
    player.does(button(12, true));
    player.does(button(11, true));
    assert!(player.menu.device() == Device::Gamepad(PadKind::Xbox) && player.focus() == 1);
    assert!(player.drawn() != by_keys);
    player.does(Event::PadRemoved(PAD));
    assert!(player.drawn() == by_keys);
}

/// The last item that can be chosen.
fn last_of(page: &Page) -> usize {
    page.items.iter().rposition(|item| item.is_selectable()).unwrap()
}

#[test]
fn everything_is_in_the_window_and_below_a_notice() {
    let mut pages = Vec::new();
    for place in [Place::Side, Place::Wide, Place::Centre, Place::Bar, Place::Low] {
        let mut long = full();
        long.place = place;
        long.darkness = 0.0;
        pages.push(long.clone());
        long.text = "The simulation failed three times in ten seconds. ".repeat(9);
        long.title = "A very long title ".repeat(6);
        long.subtitle = "Of a track with a long name ".repeat(6);
        long.tabs = vec![String::from("Driving"), String::from("A long name for a tab, too long"), String::new()];
        for one in &mut long.items {
            one.label = "A label that is far too long for its place ".repeat(4);
            one.second = Some(String::from("Back to what it was at first"));
        }
        // Of all weights, with a line between each two.
        long.items[1] = long.items[1].clone().large().with_state(&"As it stands ".repeat(9));
        long.items[7] = long.items[7].clone().quiet();
        long.has_sign = true;
        let marks = vec![(Icon::Night, "23:00 ".repeat(9)), (Icon::Person, String::from("2 / 12"))];
        let corners = [vec3(0.0, 0.0, 0.0), vec3(900.0, 0.0, 0.0), vec3(400.0, 300.0, 0.0)];
        long.items.push(item(10, Kind::Tile { map: Map::with_line(&corners, 7.5), about: "A long name of a car ".repeat(9), marks }));
        long.items.push(Item::text(&"Many words. ".repeat(60)));
        let columns = vec!["Left and right ".repeat(6), String::from("D")];
        long.items.push(item(8, Kind::Row(columns.clone())));
        long.items.push(item(9, Kind::Heading(columns)));
        pages.push(long);
    }
    for page in &pages {
        for size in SIZES {
            // The last one is right below the long text.
            for (top, focus) in [0.0, 0.25 * size.1 as f64].into_iter().flat_map(|top| [(top, 5), (top, last_of(page))]) {
                let mut player = Player::on(page.clone());
                player.menu.open(Some(page.items[focus].id));
                let sheet = Sheet::new();
                let canvas = Canvas::new(&sheet, LETTERS, size.0 as f64, size.1 as f64);
                let view = View { top, aside: 0.0, first: 0, focus: Some(focus), follows: true, device: Device::Keyboard };
                // As it is drawn, with its texts tidied.
                let place = layout(&canvas, &readable(page), &view);
                let (left, upper) = (place.grid.across(0.0), place.grid.down(0.0));
                let (right, lower) = (place.grid.across(place.width), place.grid.down(place.height));
                assert!(left >= 0.0 && upper >= top.floor() && right <= size.0 as f64 && lower <= size.1 as f64);
                let quads = player.menu.quads(page, size, top);
                assert!(quads.len() > 50);
                for quad in &quads {
                    let [x, y, w, h] = [quad.x, quad.y, quad.w, quad.h];
                    assert!(x as f64 >= left - 1.0 && y as f64 >= upper - 1.0);
                    assert!((x + w) as f64 <= right + 1.0 && (y + h) as f64 <= lower + 1.0);
                }
                // Rows follow each other, and none reaches into the next.
                for i in 1..place.rows.len() {
                    assert!(place.rows[i].top >= place.rows[i - 1].top + place.rows[i - 1].height);
                }
                let last = &place.rows[place.rows.len() - 1];
                assert!(last.top + last.height <= place.hints_top);
                // Whoever goes there by keys gets to see the text too, however small the window is.
                let has_text = page.items.iter().any(|item| matches!(item.kind, Kind::Text));
                let sees = focus == 5 || !has_text || place.rows.iter().any(|row| !row.lines.is_empty());
                assert!(sees, "{size:?} {top}");
            }
        }
    }
}

/// Beside the page if there is room, and else below its items. So nobody misses what is on it.
#[test]
fn the_card_is_beside_the_page_or_in_it() {
    let mut with_card = full();
    with_card.card = vec![Item::heading("Controls"), Item::fact("Throttle", &"Right trigger ".repeat(9)), Item::fact("Brake", "S")];
    for size in SIZES {
        for top in [0.0, 0.7 * size.1 as f64] {
            let mut player = Player::on(with_card.clone());
            let without = player.menu.quads(&full(), size, top);
            let quads = player.menu.quads(&with_card, size, top);
            let right = |quads: &[Quad]| quads[1..].iter().map(|quad| quad.x + quad.w).fold(0.0, f32::max);
            let is_beside = player.menu.placed(&with_card).items.len() == full().items.len();
            assert!(is_beside == (right(&quads) > right(&without) + 100.0));
            // The usual windows have the room, but not below a high notice.
            let is_wide = size.0 >= 1280 && top == 0.0;
            assert!(is_beside == is_wide || top > 0.0, "{size:?}");
            for quad in &quads[1..] {
                assert!(quad.y as f64 >= top.floor() - 1.0 && quad.x + quad.w <= size.0 as f32 && quad.y + quad.h <= size.1 as f32);
                assert!(!is_beside || quad.x + quad.w <= right(&without) || quad.x >= right(&without));
            }
        }
    }
}

/// It is known before the page is drawn, and changes nothing of what the pointer hits.
#[test]
fn a_page_has_its_place_without_a_notice() {
    let mut player = Player::on(full());
    player.menu.quads(&full(), (1280, 720), 200.0);
    let below = player.menu.panel();
    let free = player.menu.place(&full(), (1280, 720));
    assert!(free.y < below.y && free.h >= below.h && player.menu.panel() == below);
    let view = player.menu.view(&full());
    assert!(view.top == 200.0);
    player.menu.quads(&full(), (1280, 720), 0.0);
    assert!(player.menu.panel() == free);
}

/// The title doesn't move from page to page, whether a page is short, long, or has tabs.
#[test]
fn all_pages_at_the_side_begin_at_the_same_height() {
    let mut short = full();
    short.items.truncate(2);
    let mut wide = full();
    wide.place = Place::Wide;
    let place = |page: &Page| {
        let sheet = Sheet::new();
        let view = View { top: 0.0, aside: 0.0, first: 0, focus: Some(1), follows: true, device: Device::Keyboard };
        let grid = layout(&Canvas::new(&sheet, LETTERS, 1920.0, 1080.0), page, &view).grid;
        (grid.x, grid.y)
    };
    assert!([short, full(), wide, with_tabs(1)].iter().all(|page| place(page) == (96.0, 48.0)));
}

#[test]
fn a_window_without_a_size_does_no_harm() {
    let mut player = Player::on(full());
    for size in [(0, 0), (1, 1), (1, 4000), (4000, 1)] {
        for quad in player.menu.quads(&player.page, size, 0.0) {
            for number in [quad.x, quad.y, quad.w, quad.h] {
                assert!(number.is_finite());
            }
        }
    }
}

#[test]
fn a_sliders_value_has_the_decimals_that_it_needs() {
    assert!(written(65.0, 5.0, "%") == "65%" && written(12.0, 1.0, "N/mm") == "12 N/mm");
    // Its steps are whole, and it isn't.
    assert!(written(26.5, 1.0, "") == "26.5" && written(4.0, 0.1, "") == "4.0" && written(0.35, 0.05, "") == "0.35");
    assert!(written(-0.5, 0.25, "s") == "-0.50 s" && written(36.800000000000004, 1.0, "") == "36.8");
}

/// Three tabs. The first one has a slider, and the page behind the others begins with a switch.
fn with_tabs(tab: usize) -> Page {
    let tabs = vec![String::from("Sound"), String::from("Display"), String::from("Driving")];
    let items = if tab == 0 {
        vec![item(1, slider(50.0)), item(2, slider(50.0))]
    } else {
        vec![item(3, Kind::Switch(true)), item(4, slider(50.0))]
    };
    Page { tabs, tab, ..page(items) }
}

/// Or the volume that is being turned down would go on as fullscreen that is switched off.
#[test]
fn what_is_held_ends_with_its_tab() {
    for by_stick in [false, true] {
        let mut player = Player::on(with_tabs(0));
        let left = if by_stick { stick(0, -1.0) } else { button(13, true) };
        assert!(player.does(left) == [Answer::Moved(1, 45.0)]);
        assert!(player.does(button(9, true)) == [Answer::LetGo(1), Answer::Tab(2)]);
        player.page = with_tabs(2);
        assert!(player.wait(1.0).is_empty() && player.focus() == 3);
        // The stick trembles, and is still the same push.
        assert!(player.does(stick(0, -0.9)).is_empty() || !by_stick);
        assert!(player.wait(1.0).is_empty());
        player.does(stick(0, 0.0));
        assert!(player.does(stick(0, -1.0)) == [Answer::Switched(3, false)]);
    }
}

#[test]
fn a_held_direction_never_flips_a_switch() {
    let mut player = Player::on(with_tabs(1));
    assert!(player.does(key(LEFT, true)) == [Answer::Switched(3, false)]);
    // Something else switches it on again.
    assert!(player.wait(1.0).is_empty());
}

#[test]
fn what_is_held_doesnt_count_for_the_next_page() {
    let mut player = Player::on(with_tabs(0));
    assert!(player.does(key(LEFT, true)) == [Answer::Moved(1, 45.0)]);
    player.menu.open(None);
    assert!(player.wait(1.0).is_empty());
    assert!(player.does(key(LEFT, false)).is_empty());
}

#[test]
fn each_sudden_page_waits_anew() {
    let mut player = Player::on(full());
    player.wait(1.0);
    player.page.is_sudden = true;
    player.menu.open(None);
    player.wait(0.1);
    assert!(player.taps(ENTER).is_empty() && player.taps(ESCAPE).is_empty());
    player.wait(0.21);
    assert!(player.taps(ENTER) == [Answer::Chosen(1)]);
}

/// Another one that lies on the desk may run out of power.
#[test]
fn the_hints_go_by_the_gamepad_in_use() {
    let mut player = Player::on(full());
    let other = PadId(9);
    player.does(Event::PadAdded { pad: PAD, kind: PadKind::Xbox });
    player.does(Event::PadAdded { pad: other, kind: PadKind::PlayStation });
    player.does(button(12, true));
    player.does(Event::PadRemoved(other));
    assert!(player.menu.device() == Device::Gamepad(PadKind::Xbox));
    player.does(Event::PadRemoved(PAD));
    assert!(player.menu.device() == Device::Keyboard);
}

const FIELD: u32 = 9;
const BACKSPACE: u32 = 42;

fn with_field(text: &str) -> Page {
    let field = Kind::Field { text: String::from(text), most: 5, empty: String::from("example.org"), is_hidden: false };
    page(vec![Item { second: Some(String::from("Clear")), ..item(FIELD, field) }, item(1, Kind::Button)])
}

/// The page gets what was written, as its owner would do it.
fn write(player: &mut Player, answers: Vec<Answer>) {
    for answer in answers {
        if let Answer::Typed(FIELD, text) = answer {
            player.page = with_field(&text);
        }
    }
}

fn written_in(player: &Player) -> &str {
    if let Kind::Field { text, .. } = &player.page.items[0].kind { text } else { "no field" }
}

/// The window may be in a stream.
#[test]
fn nobody_can_read_a_hidden_field() {
    let page = |text: &str, is_hidden: bool| {
        let mut page = with_field(text);
        if let Kind::Field { is_hidden: hides, .. } = &mut page.items[0].kind {
            *hides = is_hidden;
        }
        page
    };
    let drawn = |page: Page| Player::on(page).drawn();
    assert!(drawn(page("abcd", true)) == drawn(page("****", false)) && drawn(page("abcd", true)) == drawn(page("wxyz", true)));
    assert!(drawn(page("abcd", false)) != drawn(page("****", false)) && drawn(page("", true)) == drawn(page("", false)));
}

#[test]
fn a_field_takes_what_is_typed() {
    let mut player = Player::on(with_field(""));
    assert!(player.menu.wants_text(&player.page));
    for character in ['a', ' ', '\n', '\u{e4}', '\u{7f}', '~', ':', '1', '2'] {
        let answers = player.does(Event::Typed(character));
        write(&mut player, answers);
    }
    assert!(written_in(&player) == "a ~:1");
    // One goes at once, and the others only while the key is held.
    let answers = player.does(key(BACKSPACE, true));
    write(&mut player, answers);
    assert!(written_in(&player) == "a ~:");
    for _ in 0..20 {
        let answers = player.wait(0.1);
        write(&mut player, answers);
    }
    assert!(written_in(&player) == "");
    player.does(key(BACKSPACE, false));
    player.page = with_field("ab");
    assert!(player.wait(5.0).is_empty());
    assert!(player.taps(ENTER) == [Answer::Chosen(FIELD)] && player.taps(DELETE) == [Answer::Second(FIELD)]);
}

/// Or a T in a name would put the car back on the track.
#[test]
fn letters_have_no_other_use_while_one_writes() {
    let mut player = Player::on(with_field("ab"));
    for scancode in [4, W, 39, BACKSPACE, 44, 55, 99] {
        assert!(player.uses(key(scancode, true)) && !player.uses(key(scancode, false)));
    }
    // F11 and the shift key mean what they always do.
    assert!(!player.uses(key(68, true)) && !player.uses(key(225, true)));
    player.taps(DOWN);
    player.wait(0.0);
    assert!(player.focus() == 1 && !player.menu.wants_text(&player.page));
    assert!(!player.uses(key(W, true)) && !player.uses(key(BACKSPACE, true)));
    assert!(player.does(Event::Typed('a')).is_empty());
    player.taps(UP);
    player.page.items[0].why_not = Some(String::from("Not now."));
    assert!(!player.menu.wants_text(&player.page) && player.does(Event::Typed('a')).is_empty());
}

#[test]
fn a_field_shows_its_text_or_what_could_be_there() {
    let mut player = Player::on(with_field(""));
    let empty = player.drawn();
    player.page = with_field("WWWWW");
    let full = player.drawn();
    player.page = with_field("WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW");
    let longer = player.drawn();
    assert!(empty != full && full != longer);
    for size in SIZES {
        for quad in player.menu.quads(&player.page, size, 0.0) {
            assert!(quad.x >= 0.0 && quad.x + quad.w <= size.0 as f32 + 0.01 && quad.y + quad.h <= size.1 as f32 + 0.01);
        }
    }
}

/// As far as the page knows, the buttons of a wheel are like any others. What is held ends with its own button, or with the
/// wheel.
#[test]
fn a_wheel_moves_through_a_page() {
    let wheel = WheelId(3);
    let hints = WheelHints { choose: Some(4), second: None, back: Some(128), tabs: [None; 2] };
    let mut player = Player::on(full());
    let mut press = |player: &mut Player, button: u32, press: Press| {
        let mut answers = Vec::new();
        player.menu.press_on_wheel((wheel, button), press, hints, &player.page, &mut answers);
        answers
    };
    let up = |button| Event::WheelButton { wheel, button, down: false };
    assert!(press(&mut player, 9, Press::Down).is_empty() && player.focus() == 2);
    // Another button that goes up ends nothing, and its own one does.
    player.uses(up(8));
    player.wait(0.45);
    assert!(player.focus() == 3);
    player.uses(up(9));
    player.wait(0.45);
    assert!(player.focus() == 3);
    assert!(press(&mut player, 4, Press::Choose) == [Answer::Switched(3, true)]);
    assert!(press(&mut player, 128, Press::Back) == [Answer::Back]);
    assert!(player.menu.device() == Device::Wheel(hints));
    let others = WheelHints { choose: Some(5), ..hints };
    player.menu.set_wheel_hints(others);
    assert!(player.menu.device() == Device::Wheel(others));

    press(&mut player, 9, Press::Down);
    let focus = player.focus();
    player.uses(Event::WheelRemoved(wheel));
    player.wait(0.45);
    player.menu.set_wheel_hints(others);
    assert!(player.focus() == focus && player.menu.device() == Device::Keyboard);
}

/// A hint without a button would only puzzle.
#[test]
fn the_hints_name_the_buttons_of_the_wheel_that_have_a_job() {
    let sheet = Sheet::new();
    let canvas = Canvas::new(&sheet, LETTERS, 1920.0, 1080.0);
    let mut page = full();
    page.tabs = vec![String::from("One"), String::from("Two")];
    let shown = |hints| {
        let view = View { top: 0.0, aside: 0.0, first: 0, focus: Some(1), follows: true, device: Device::Wheel(hints) };
        layout(&canvas, &page, &view).hints.iter().map(|hint| (hint.button.clone(), hint.what.clone())).collect::<Vec<_>>()
    };
    let own = |button: &str, what: &str| (String::from(button), String::from(what));
    let all = WheelHints { choose: Some(4), second: Some(5), back: Some(130), tabs: [Some(0), Some(1)] };
    assert!(shown(all) == [own("5", "Choose"), own("D-pad down", "Back"), own("1, 2", "Tabs")]);
    assert!(shown(WheelHints { choose: None, second: None, back: Some(6), tabs: [None; 2] }) == [own("7", "Back")]);
}

/// A page with a press just behind it, and `seconds` later.
fn moving(page: Page, scancode: u32, seconds: f64) -> Player {
    let mut player = Player::on(page);
    player.menu.begin_motion();
    player.menu.enter(Entrance::First);
    player.wait(1.0);
    player.drawn();
    player.taps(scancode);
    player.wait(seconds);
    player
}

/// Or the page would never rest, or end somewhere else than one without movement.
#[test]
fn what_moves_ends_where_it_rests() {
    let mut still = Player::on(full());
    still.taps(DOWN);
    let rest = still.drawn();
    for entrance in [Entrance::First, Entrance::Deeper, Entrance::Back] {
        let mut player = moving(full(), DOWN, 0.02);
        assert!(player.focus() == 2 && player.drawn() != rest);
        player.wait(0.08);
        assert!(player.drawn() == rest);
        player.menu.enter(entrance);
        player.wait(0.05);
        assert!(player.drawn() != rest);
        player.wait(0.12);
        assert!(player.drawn() == rest);
    }
}

/// How dark it is behind the page, and how opaque the page's panel.
fn depth(player: &mut Player) -> (f32, f32) {
    let quads = player.menu.quads(&player.page, (1920, 1080), 0.0);
    assert!(quads.iter().all(|quad| quad.colour[3].is_finite() && quad.x.is_finite()));
    let panel = quads.iter().skip(1).find(|quad| quad.w > 300.0 && quad.h > 100.0).unwrap();
    (quads[0].colour[3], panel.colour[3])
}

/// Or the world would flash through between two pages.
#[test]
fn from_page_to_page_the_panel_stays_and_from_the_car_it_fades_in() {
    let mut player = moving(full(), DOWN, 1.0);
    let (dark, panel) = depth(&mut player);
    player.menu.open(None);
    player.menu.enter(Entrance::Deeper);
    assert!(depth(&mut player) == (dark, panel));
    // One that is too long for the window is smaller, and so its corner is elsewhere.
    player.wait(1.0);
    player.drawn();
    let corner = player.menu.panel;
    player.page.items = (0..20).map(|id| item(id, Kind::Button)).collect();
    player.menu.open(None);
    player.menu.enter(Entrance::Deeper);
    assert!(depth(&mut player) == (dark, panel) && (player.menu.panel.x, player.menu.panel.y) != (corner.x, corner.y));
    player.menu.open(None);
    player.menu.enter(Entrance::First);
    player.wait(0.03);
    let (some_dark, some_panel) = depth(&mut player);
    assert!(some_dark > 0.0 && some_dark < dark && some_panel > 0.0 && some_panel < panel);
}

#[test]
fn a_knob_glides_after_a_press_and_stays_below_the_mouse() {
    let knob = |is_held: bool| {
        let mut motion = super::motion::Motion::none();
        motion.begin();
        motion.knob(1, 0.0, false);
        let now = motion.knob(1, 1.0, is_held);
        motion.pass(1.0);
        motion.step();
        assert!(motion.knob(1, 1.0, is_held) == 1.0);
        now
    };
    assert!(knob(false) == 0.0 && knob(true) == 1.0);
}
