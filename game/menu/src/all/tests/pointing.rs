//! The mouse, and lists that are too long for the window.

use super::super::layout::{bar_left, column, layout, Layout, Spot, View, BAR, CHIP, PAD as EDGE};
use super::super::navigation::nearest_step;
use super::super::{Answer, Device, Item, Kind, Page, Place, Weight};
use super::*;
use canvas::Sheet;
use tb_types::PadKind;

const SIZE: (u32, u32) = (1920, 1080);

fn moved(at: [i32; 2]) -> Event {
    Event::MouseMove { x: 0.0, y: 0.0, at }
}

fn click(at: [i32; 2], down: bool) -> Event {
    Event::MouseButton { button: 1, down, at }
}

fn wheel(y: f32) -> Event {
    Event::MouseWheel { x: 0.0, y }
}

/// Where things are in the picture that the player sees.
fn seen(player: &Player, size: (u32, u32), top: f64) -> Layout {
    let sheet = Sheet::new();
    let canvas = Canvas::new(&sheet, LETTERS, size.0 as f64, size.1 as f64);
    let mut view: View = player.menu.view(&player.page);
    view.top = top;
    layout(&canvas, &player.page, &view)
}

/// A place of the design in the window's pixels.
fn pixel(place: &Layout, x: f64, y: f64) -> [i32; 2] {
    let grid = place.grid;
    [(grid.x + grid.scale * x).floor() as i32, (grid.y + grid.scale * y).floor() as i32]
}

/// `x` in the row of an item, which has to be in sight.
fn in_row(player: &Player, id: u32, x: f64) -> [i32; 2] {
    let place = seen(player, SIZE, 0.0);
    let row = place.rows.iter().find(|row| player.page.items[row.item].id == id).unwrap();
    pixel(&place, x, row.top + 0.5 * row.height)
}

/// With the mouse in use, and one picture shown.
fn with_mouse(page: Page) -> Player {
    let mut player = Player::on(page);
    player.drawn();
    player.does(moved([0, 0]));
    player.does(moved([0, 9]));
    assert!(player.menu.device() == Device::Mouse);
    player.drawn();
    player
}

fn clicks(player: &mut Player, at: [i32; 2]) -> Vec<Answer> {
    player.does(moved(at));
    let mut answers = player.does(click(at, true));
    answers.extend(player.does(click(at, false)));
    answers
}

fn long(count: u32) -> Page {
    let mut items = vec![Item::heading("First")];
    for id in 1..=count {
        if id == count / 2 {
            items.push(Item::heading("Half"));
        }
        items.push(item(id, Kind::Row(vec![format!("{id}"), String::from("1:23.456")])));
    }
    items.push(Item::fact("The end", "of the list"));
    page(items)
}

#[test]
fn a_click_does_what_the_key_does() {
    let mut player = with_mouse(full());
    for (id, expected) in [(1, Answer::Chosen(1)), (3, Answer::Switched(3, true)), (4, Answer::Picked(4, 1)), (6, Answer::Chosen(6))] {
        let at = in_row(&player, id, EDGE);
        player.does(moved(at));
        assert!(player.focus() == id);
        assert!(clicks(&mut player, at) == [expected]);
    }
    // The heading, beside the panel, and another button.
    let at = in_row(&player, 0, EDGE);
    assert!(clicks(&mut player, at).is_empty() && clicks(&mut player, [1900, 500]).is_empty());
    assert!(!player.uses(Event::MouseButton { button: 2, down: true, at: [500, 500] }));
    // It has no other effect wherever it is, but the end of a press always has.
    assert!(player.uses(click([1900, 500], true)) && !player.uses(click([1900, 500], false)));
}

#[test]
fn the_arrow_of_a_choice_goes_back() {
    let mut player = with_mouse(full());
    player.page.items[4].kind =
        Kind::Choice { options: vec![String::from("Low"), String::from("Medium"), String::from("High")], at: 1 };
    let place = seen(&player, SIZE, 0.0);
    let before = place.rows[4].before;
    let at = in_row(&player, 4, before - 5.0);
    assert!(clicks(&mut player, at) == [Answer::Picked(4, 0)]);
    let at = in_row(&player, 4, before + 20.0);
    assert!(clicks(&mut player, at) == [Answer::Picked(4, 2)]);
}

#[test]
fn a_slider_follows_the_mouse_until_it_is_let_go() {
    let mut player = with_mouse(full());
    let at = |player: &Player, share: f64| in_row(player, 5, bar_left(620.0) + share * BAR);
    let start = at(&player, 0.25);
    player.does(moved(start));
    assert!(player.does(click(start, true)) == [Answer::Moved(5, 25.0)]);
    let next = at(&player, 0.52);
    assert!(player.does(moved(next)) == [Answer::Moved(5, 50.0)] || player.page.items[5].kind == slider(50.0));
    // Up, down and beyond both ends, where it stops.
    assert!(player.does(moved([start[0] - 900, 3])) == [Answer::Moved(5, 0.0)]);
    assert!(player.does(moved([start[0] + 900, 1070])) == [Answer::Moved(5, 100.0)]);
    assert!(player.focus() == 5);
    assert!(player.does(click([0, 0], false)) == [Answer::LetGo(5)]);
    assert!(player.does(moved(start)).is_empty());
    // Beside the bar, a click only selects it.
    let beside = in_row(&player, 5, EDGE);
    assert!(clicks(&mut player, beside).is_empty());
    for end in [Event::Focus(false), Event::Minimised(true), key(DOWN, true), key(ENTER, true)] {
        player.does(moved(start));
        player.does(moved([start[0], start[1] + 1]));
        if player.menu.device() != Device::Mouse {
            player.does(moved([start[0], start[1] + 20]));
        }
        assert!(player.does(click(start, true)) == [Answer::Moved(5, 25.0)]);
        assert!(player.does(end)[0] == Answer::LetGo(5));
        assert!(player.does(moved([0, 0])).is_empty() && player.does(click([0, 0], false)).is_empty());
    }
}

#[test]
fn a_dragged_slider_keeps_to_its_steps() {
    assert!(nearest_step(0.52, 0.0, 100.0, 5.0) == 50.0 && nearest_step(0.53, 0.0, 100.0, 5.0) == 55.0);
    assert!(nearest_step(0.0, 25.0, 400.0, 25.0) == 25.0 && nearest_step(1.0, 25.0, 400.0, 25.0) == 400.0);
    // Its end can be reached, also if no step ends there.
    assert!(nearest_step(1.0, 0.0, 1.0, 0.3) == 1.0 && nearest_step(0.99, 0.0, 1.0, 0.3) <= 1.0);
    assert!(nearest_step(f64::NAN, 0.0, 1.0, 0.1).is_finite() && nearest_step(0.5, 0.0, 1.0, 0.0) == 0.5);
}

#[test]
fn each_cell_can_be_chosen() {
    let cells = |count: usize| Kind::Cells((0..count).map(|i| format!("K{i}")).collect());
    let mut player = Player::on(page(vec![item(1, cells(3)), item(2, cells(3)), item(3, cells(0)), item(4, cells(1))]));
    assert!(player.taps(ENTER) == [Answer::Cell(1, 0)] && player.taps(LEFT).is_empty());
    player.taps(RIGHT);
    player.taps(RIGHT);
    player.taps(RIGHT);
    assert!(player.taps(ENTER) == [Answer::Cell(1, 2)]);
    // The column stays, as far as there is one.
    player.taps(DOWN);
    assert!(player.taps(ENTER) == [Answer::Cell(2, 2)]);
    player.taps(DOWN);
    assert!(player.taps(ENTER).is_empty() && player.uses(key(RIGHT, true)));
    player.taps(DOWN);
    assert!(player.taps(ENTER) == [Answer::Cell(4, 0)]);
    let mut player = with_mouse(player.page.clone());
    for cell in 0..3 {
        let (left, _) = column(620.0, 3, cell);
        let at = in_row(&player, 2, left + 1.0);
        assert!(clicks(&mut player, at) == [Answer::Cell(2, cell)]);
    }
    let at = in_row(&player, 2, EDGE);
    assert!(clicks(&mut player, at).is_empty() && player.focus() == 2);
}

#[test]
fn tabs_and_hints_can_be_clicked() {
    let tabs = vec![String::from("Driving"), String::from("Display"), String::from("Sound")];
    let mut with_second = full();
    with_second.items[1].second = Some(String::from("Default"));
    let mut player = with_mouse(Page { tabs, ..with_second });
    player.menu.open(Some(2));
    player.wait(0.0);
    let place = seen(&player, SIZE, 0.0);
    let third = pixel(&place, EDGE + 0.9 * (place.width - 2.0 * EDGE), place.tabs_top + 10.0);
    assert!(clicks(&mut player, third) == [Answer::Tab(2)]);
    // The other tab begins with its first item.
    player.wait(0.0);
    assert!(player.focus() == 1);
    // It is as long as it is, and the tabs stay where they were.
    player.page.items.truncate(3);
    let shorter = seen(&player, SIZE, 0.0);
    assert!(shorter.height < place.height && pixel(&shorter, 0.0, shorter.tabs_top) == pixel(&place, 0.0, place.tabs_top));
    let first = pixel(&place, EDGE + 5.0, place.tabs_top + 10.0);
    assert!(clicks(&mut player, first).is_empty());
    let place = seen(&player, SIZE, 0.0);
    let mut answers = Vec::new();
    for hint in &place.hints {
        let at = pixel(&place, hint.x + 0.5 * hint.width, place.hints_top + 28.0 + 0.4 * CHIP);
        answers.extend(clicks(&mut player, at));
    }
    // The other one only says what the right button does.
    assert!(answers == [Answer::Back] && place.hints[0].button == "Right click" && place.hints[0].what == "Default");
}

fn clicks_right(player: &mut Player, at: [i32; 2]) -> Vec<Answer> {
    player.does(moved(at));
    let mut answers = player.does(Event::MouseButton { button: 3, down: true, at });
    answers.extend(player.does(Event::MouseButton { button: 3, down: false, at }));
    answers
}

/// It counts for what is below the pointer, whichever way it came.
#[test]
fn a_right_click_is_the_second_action() {
    let mut sliders = Vec::new();
    for id in 1..=3 {
        sliders.push(Item { second: Some(String::from("Default")), ..item(id, slider(50.0)) });
    }
    let mut player = with_mouse(page(sliders));
    for id in [3, 1, 2] {
        // Also on the bar, which a left click moves.
        for x in [EDGE, bar_left(seen(&player, SIZE, 0.0).width) + 10.0] {
            let at = in_row(&player, id, x);
            assert!(clicks_right(&mut player, at) == [Answer::Second(id)] && player.focus() == id);
        }
    }
    assert!(clicks_right(&mut player, [1, 1]).is_empty());
    // It has none, and a press by chance on a pointer that isn't there only shows it.
    let mut player = with_mouse(full());
    let at = in_row(&player, 2, EDGE);
    assert!(clicks_right(&mut player, at).is_empty());
    player.taps(DOWN);
    player.does(Event::MouseButton { button: 3, down: true, at });
    assert!(player.menu.device() == Device::Mouse);
}

/// Or a held key would go on with whatever the pointer comes across.
#[test]
fn what_is_held_ends_where_the_pointer_takes_the_focus() {
    let mut player = with_mouse(page(vec![item(1, slider(50.0)), item(2, slider(50.0))]));
    player.menu.open(Some(1));
    player.wait(0.0);
    let (same, other) = (in_row(&player, 1, EDGE), in_row(&player, 2, EDGE));
    assert!(player.does(key(RIGHT, true)) == [Answer::Moved(1, 55.0)]);
    player.does(moved(same));
    player.does(moved([same[0] + 20, same[1]]));
    assert!(!player.wait(0.5).is_empty());
    assert!(player.does(moved(other)) == [Answer::LetGo(1)]);
    assert!(player.focus() == 2 && player.wait(1.0).is_empty());
}

#[test]
fn a_dragged_slider_doesnt_count_for_the_next_page() {
    let mut player = with_mouse(page(vec![item(1, slider(50.0))]));
    let at = in_row(&player, 1, bar_left(seen(&player, SIZE, 0.0).width) + 10.0);
    player.does(moved(at));
    assert!(!player.does(click(at, true)).is_empty());
    player.menu.open(None);
    assert!(player.does(moved([at[0] + 100, at[1]])).is_empty() && player.does(click(at, false)).is_empty());
}

#[test]
fn a_sudden_page_takes_no_click_at_first() {
    let mut player = with_mouse(full());
    player.page.is_sudden = true;
    player.menu.open(None);
    player.wait(0.1);
    let at = in_row(&player, 6, EDGE);
    assert!(clicks(&mut player, at).is_empty());
    player.wait(0.3);
    assert!(clicks(&mut player, at) == [Answer::Chosen(6)]);
}

#[test]
fn the_mouse_counts_once_it_has_moved_a_bit() {
    let mut player = Player::on(full());
    player.drawn();
    let at = in_row(&player, 6, EDGE);
    for by in [0, 3, -4, 5] {
        player.does(moved([at[0] + by, at[1]]));
    }
    assert!(player.menu.device() == Device::Keyboard && player.focus() == 1);
    player.does(moved([at[0] + 8, at[1]]));
    assert!(player.menu.device() == Device::Mouse && player.focus() == 6);
    // A key hides the pointer, and the next move begins anew.
    player.taps(UP);
    assert!(player.menu.device() == Device::Keyboard && player.focus() == 5);
    player.does(moved([at[0] + 9, at[1]]));
    assert!(player.menu.device() == Device::Keyboard && player.focus() == 5);
    // A click with a hidden pointer only shows it.
    assert!(player.uses(click(at, true)) && player.menu.device() == Device::Mouse && player.focus() == 5);
    player.does(click(at, false));
    assert!(clicks(&mut player, at) == [Answer::Chosen(6)]);
}

#[test]
fn a_page_that_opens_below_the_pointer_keeps_its_focus() {
    let mut player = with_mouse(full());
    let at = in_row(&player, 6, EDGE);
    player.does(moved(at));
    player.menu.open(Some(2));
    player.drawn();
    player.wait(0.1);
    assert!(player.focus() == 2);
}

#[test]
fn a_long_list_scrolls_with_the_focus() {
    let mut player = Player::on(long(100));
    for step in 0..100 {
        player.drawn();
        let place = seen(&player, SIZE, 0.0);
        assert!(player.focus() == step + 1 && place.part.is_some());
        let row = place.rows.iter().find(|row| player.page.items[row.item].id == step + 1).unwrap();
        assert!(row.top + row.height <= place.list_top + place.list_height + 0.1);
        // The headings are to be seen with what comes first below them.
        if step == 0 || step == 49 {
            assert!(place.rows.iter().any(|other| other.item + 1 == row.item));
        }
        if step == 0 {
            assert!(place.first == 0 && place.part.unwrap().0 == 0.0);
        }
        player.taps(DOWN);
    }
    // Round to the first one, and back to the last, which shows what comes after it.
    player.drawn();
    assert!(player.focus() == 1 && seen(&player, SIZE, 0.0).first == 0);
    player.taps(UP);
    player.drawn();
    let place = seen(&player, SIZE, 0.0);
    assert!(player.focus() == 100 && place.rows[place.rows.len() - 1].item == player.page.items.len() - 1);
    assert!(place.part.unwrap().1 == 1.0);
}

#[test]
fn the_wheel_scrolls_to_both_ends() {
    let mut player = with_mouse(long(100));
    assert!(player.uses(wheel(-1.0)));
    player.drawn();
    assert!(seen(&player, SIZE, 0.0).first == 3);
    // A fine wheel.
    player.does(wheel(0.5));
    player.does(wheel(0.5));
    player.drawn();
    assert!(seen(&player, SIZE, 0.0).first == 0);
    for _ in 0..100 {
        player.does(wheel(-1.0));
    }
    player.does(wheel(f32::NAN));
    player.drawn();
    let last = seen(&player, SIZE, 0.0);
    assert!(last.rows[last.rows.len() - 1].item == player.page.items.len() - 1);
    // The first notch back shows at once.
    player.does(wheel(1.0));
    player.drawn();
    assert!(seen(&player, SIZE, 0.0).first == last.first - 3);
    // What is below the pointer has the focus.
    let at = pixel(&last, 100.0, last.list_top + 100.0);
    player.does(moved(at));
    let before = player.focus();
    player.does(wheel(1.0));
    assert!(player.focus() == before - 3);
}

#[test]
fn nobody_chooses_what_is_out_of_sight() {
    let mut player = with_mouse(long(100));
    player.does(wheel(-10.0));
    player.drawn();
    assert!(player.focus() == 1);
    assert!(player.taps(ENTER).is_empty());
    player.drawn();
    assert!(seen(&player, SIZE, 0.0).first == 0 && player.taps(ENTER) == [Answer::Chosen(1)]);
    player.does(wheel(-10.0));
    player.drawn();
    assert!(player.taps(ESCAPE) == [Answer::Back]);
    // Another tab isn't chosen in the list either.
    player.page.tabs = vec![String::from("One"), String::from("Two")];
    assert!(player.taps(78) == [Answer::Tab(1)]);
}

#[test]
fn the_headings_of_a_table_stay() {
    let mut table = long(100);
    table.items[0] = Item::new(0, "Lap", Kind::Heading(vec![String::from("Number"), String::from("Time")]));
    let mut player = with_mouse(table);
    player.does(wheel(-3.0));
    player.drawn();
    let place = seen(&player, SIZE, 0.0);
    assert!(place.rows[0].item == 0 && place.rows[1].item == place.first && place.first == 10);
    assert!(place.rows[1].top == place.list_top && place.rows[0].top < place.list_top);
    let at = in_row(&player, 11, 100.0);
    assert!(clicks(&mut player, at) == [Answer::Chosen(11)]);
    // Back to the first one with the focus.
    player.menu.open(None);
    player.wait(0.0);
    player.drawn();
    assert!(seen(&player, SIZE, 0.0).first == 1 && player.focus() == 1);
}

#[test]
fn a_page_to_read_scrolls_by_keys() {
    let mut player = Player::on(page((0..100).map(|i| Item::fact(&format!("Line {i}"), "is here")).collect()));
    for _ in 0..5 {
        player.taps(DOWN);
        player.drawn();
    }
    assert!(seen(&player, SIZE, 0.0).first == 5);
    player.taps(UP);
    player.drawn();
    assert!(seen(&player, SIZE, 0.0).first == 4);
}

#[test]
fn hints_have_the_names_of_the_gamepad() {
    let mut player = Player::on(full());
    let buttons = |player: &Player| {
        let mut names = Vec::new();
        for hint in seen(player, SIZE, 0.0).hints {
            names.push(hint.button);
        }
        names
    };
    assert!(buttons(&player) == ["Enter", "Escape"]);
    player.does(Event::PadAdded { pad: PadId(9), kind: PadKind::PlayStation });
    player.does(Event::PadButton { pad: PadId(9), button: 12, down: true });
    assert!(buttons(&player) == ["Cross", "Circle"]);
    let volume = Item { second: Some(String::from("Default")), ..item(1, slider(50.0)) };
    let tabs = vec![String::from("One"), String::from("Two")];
    let mut rich = Player::on(Page { tabs, place: Place::Wide, ..page(vec![volume]) });
    assert!(buttons(&rich) == ["< >", "Delete", "Escape", "Page up, down"]);
    rich.does(button(0, true));
    assert!(buttons(&rich) == ["< >", "X", "B", "LB RB"]);
    rich.does(Event::PadAdded { pad: PadId(9), kind: PadKind::PlayStation });
    rich.does(Event::PadButton { pad: PadId(9), button: 0, down: true });
    assert!(buttons(&rich) == ["< >", "Square", "Circle", "L1 R1"]);
    player.does(button(12, true));
    assert!(buttons(&player) == ["A", "B"]);
    // While no page is open, too.
    player.menu.watch(&Event::PadButton { pad: PadId(9), button: 12, down: true });
    assert!(buttons(&player) == ["Cross", "Circle"]);
}

/// Whatever the window's size: each item gets the focus by keys and is in sight then, and a click where it is drawn is a
/// click on it.
#[test]
fn every_item_can_be_reached_in_every_window() {
    let tabs = vec![String::from("Driving"), String::from("Display"), String::from("Sound")];
    let mut mixed = full();
    mixed.items.push(item(7, Kind::Cells(vec![String::from("W"), String::from("Up arrow"), String::from("-")])));
    mixed.items.push(Item::text("A line to read at the end of it all."));
    let mut pages = Vec::new();
    for place in [Place::Side, Place::Wide, Place::Centre, Place::Bar, Place::Low] {
        pages.push(Page { place, ..full() });
        pages.push(Page { place, tabs: tabs.clone(), text: String::from("It says something."), ..mixed.clone() });
        pages.push(Page { place, tabs: tabs.clone(), ..long(30) });
    }
    for page in &pages {
        for size in SIZES {
            for top in [0.0, 0.2 * size.1 as f64] {
                let mut player = Player::on(page.clone());
                player.menu.quads(page, size, top);
                let count = page.items.iter().filter(|item| item.is_selectable()).count();
                for _ in 0..count {
                    let id = player.focus();
                    let place = seen(&player, size, top);
                    let row = place.rows.iter().find(|row| page.items[row.item].id == id).unwrap();
                    let at = pixel(&place, 0.4 * place.width, row.top + 0.5 * row.height);
                    assert!(matches!(place.spot(page, at), Some(Spot::Item(item, _)) if item == row.item));
                    // The mark of the focus is around that place.
                    let is_marked = player.menu.quads(page, size, top).iter().any(|quad| {
                        let [x, y, w, h] = [quad.x, quad.y, quad.w, quad.h];
                        let (px, py) = (at[0] as f32 + 0.5, at[1] as f32 + 0.5);
                        w > 200.0 * place.grid.scale as f32
                            && h <= (row.height * place.grid.scale) as f32 + 1.0
                            && x <= px && px <= x + w && y <= py && py <= y + h
                    });
                    assert!(is_marked);
                    player.taps(DOWN);
                    player.menu.quads(page, size, top);
                }
                assert!(player.focus() == 1);
            }
        }
    }
}

/// With three monitors, the page is on the middle one, and the pointer comes with its place in the window.
#[test]
fn between_two_other_monitors_all_is_as_on_one() {
    let size = (1921, 1080);
    let alone = |page: &Page| Player::on(page.clone()).menu.quads(page, size, 0.0);
    let mut player = Player::on(full());
    player.menu.set_beside(1920, 1919);
    let quads = player.menu.quads(&full(), size, 0.0);
    assert!((quads[0].x, quads[0].y, quads[0].w, quads[0].h) == (-1920.0, 0.0, 5760.0, 1080.0));
    assert!(format!("{:?}", &quads[1..]) == format!("{:?}", &alone(&full())[1..]));
    for quad in &quads[1..] {
        assert!(quad.x >= 0.0 && quad.x + quad.w <= size.0 as f32);
    }
    let light = Page { darkness: 0.0, ..full() };
    assert!(format!("{:?}", player.menu.quads(&light, size, 0.0)) == format!("{:?}", alone(&light)));

    // The same place on the left monitor is another one.
    let at = |id: u32| {
        let place = seen(&player, size, 0.0);
        let row = place.rows.iter().find(|row| full().items[row.item].id == id).unwrap();
        let [x, y] = pixel(&place, bar_left(place.width) + 0.25 * BAR, row.top + 0.5 * row.height);
        [x + 1920, y]
    };
    let (button, bar) = (at(6), at(5));
    player.does(moved([9, 9]));
    player.does(moved([99, 9]));
    assert!(clicks(&mut player, [button[0] - 1920, button[1]]).is_empty());
    assert!(clicks(&mut player, button) == [Answer::Chosen(6)]);
    player.does(moved(bar));
    assert!(player.does(click(bar, true)) == [Answer::Moved(5, 25.0)]);
    // Dragged on to both other monitors.
    assert!(player.does(moved([5, 700])) == [Answer::Moved(5, 0.0)]);
    assert!(player.does(moved([5700, 3])) == [Answer::Moved(5, 100.0)]);
    assert!(player.does(click([5700, 3], false)) == [Answer::LetGo(5)]);
    // Back to one monitor below a pointer that stays: the wheel then goes by where it is in the window.
    player.does(moved(bar));
    assert!(player.focus() == 5);
    player.menu.set_beside(0, 0);
    player.does(key(DOWN, true));
    player.does(key(DOWN, false));
    player.does(wheel(0.1));
    assert!(player.focus() == 6);
}

/// Any events in any order, on pages that change below them. Movement changes no answer.
#[test]
fn survives_anything() {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut any = move |below: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % below
    };
    let tabs = vec![String::from("One"), String::from("Two")];
    let pages = [full(), long(60), page(Vec::new()), Page { tabs, tab: 5, ..long(3) }, page(vec![Item::text("Only words")])];
    let keys = [UP, DOWN, LEFT, RIGHT, ENTER, ESCAPE, DELETE, 75, 78, W];
    let mut player = Player::on(full());
    let mut moving = Player::on(full());
    moving.menu.begin_motion();
    let mut answered = 0;
    for _ in 0..30_000 {
        let at = [any(2200) as i32 - 100, any(1300) as i32 - 100];
        let event = match any(12) {
            0..=2 => moved(at),
            3 | 4 => click(at, any(2) == 0),
            5 => wheel(any(40) as f32 - 20.0),
            6 | 7 => key(keys[any(10) as usize], any(3) > 0),
            8 => button(any(16) as u32, any(3) > 0),
            9 => stick(any(3) as u32, any(200) as f32 / 100.0 - 1.0),
            10 => [Event::PadRemoved(PAD), Event::Focus(false), Event::Minimised(true)][any(3) as usize],
            _ => {
                // Often while something still moves.
                let seconds = any(100) as f64 / [100.0, 1000.0][any(2) as usize];
                assert!(player.wait(seconds) == moving.wait(seconds));
                continue;
            }
        };
        let answers = player.does(event);
        assert!(moving.does(event) == answers && moving.menu.focus() == player.menu.focus());
        answered += answers.len();
        for answer in &answers {
            if let Answer::Moved(_, value) = answer {
                assert!(*value >= 0.0 && *value <= 100.0);
            }
        }
        match any(60) {
            0 => {
                player.page = pages[any(5) as usize].clone();
                moving.page = player.page.clone();
            }
            1 => {
                player.menu.open(None);
                moving.menu.open(None);
                moving.menu.enter([Entrance::First, Entrance::Deeper, Entrance::Back][any(3) as usize]);
            }
            2..=20 => {
                let size = [SIZES[any(8) as usize], (1, 1)][(any(9) / 8) as usize];
                let beside = [0, 1, 1920, u32::MAX][any(4) as usize];
                let top = any(200) as f64;
                for one in [&mut player, &mut moving] {
                    one.menu.set_beside(beside, beside);
                    one.menu.quads(&one.page, size, top);
                }
            }
            _ => {}
        }
    }
    assert!(answered > 300);
}

/// News at the upper right is chosen like any other button, and has its place in the list if there is no room beside that.
#[test]
fn a_banner_is_beside_the_page_or_in_it() {
    let news = Item::button(77, "News").banner().with_state("Look");
    let mut with_news = full();
    with_news.items.insert(0, news);
    let mut player = with_mouse(with_news.clone());
    let place = seen(&player, SIZE, 0.0);
    assert!(place.rows.iter().all(|row| row.item != 0) && place.banner.is_some_and(|(item, _)| item == 0));
    // All else stays where it is without one.
    let without = seen(&with_mouse(full()), SIZE, 0.0);
    assert!(place.height == without.height && place.rows[1].top == without.rows[1].top);
    let at = [1700, 100];
    assert!(clicks(&mut player, at) == [Answer::Chosen(77)] && player.focus() == 77);
    // Its left edge is the last that counts.
    assert!(clicks(&mut player, [1400, 100]).is_empty());
    player.does(key(LEFT, true));
    assert!(player.focus() == 1);
    player.does(key(LEFT, false));
    player.does(key(RIGHT, true));
    assert!(player.focus() == 77 && player.does(key(40, true)) == [Answer::Chosen(77)]);
    // Narrow windows.
    for size in [(900, 900), (800, 600)] {
        let mut player = Player::on(with_news.clone());
        player.menu.quads(&with_news, size, 0.0);
        let placed = player.menu.placed(&with_news);
        assert!(placed.items[0].weight == Weight::Large && placed.items.len() == with_news.items.len());
        // There, it is above the others and not at their right.
        player.does(key(DOWN, true));
        let before = player.focus();
        player.does(key(RIGHT, true));
        assert!(player.focus() == before);
    }
    // It makes room for a notice beside the page.
    let mut player = with_mouse(with_news);
    player.menu.set_aside(120.0);
    player.drawn();
    assert!(clicks(&mut player, [1700, 100]).is_empty() && clicks(&mut player, [1700, 200]) == [Answer::Chosen(77)]);
    // In a list that scrolls, a notch of the wheel goes as far as without one.
    let first = |has_news: bool| {
        let mut page = long(60);
        if has_news {
            page.items.insert(0, Item::button(77, "News").banner());
        }
        let mut player = with_mouse(page);
        player.does(wheel(-1.0));
        player.drawn();
        let place = seen(&player, SIZE, 0.0);
        player.page.items[place.rows[0].item].id
    };
    assert!(first(true) == first(false));
}

/// In a small window the card's lines are below the items, where a finger or the mouse gets to them too.
#[test]
fn nothing_happens_on_the_lines_of_a_card_in_the_page() {
    let size = (640, 360);
    let mut with_card = page(vec![item(1, Kind::Button)]);
    with_card.card = vec![Item::heading("Controls"), Item::fact("Throttle", "W"), Item::fact("Brake", "S")];
    let mut player = with_mouse(with_card.clone());
    player.menu.quads(&with_card, size, 0.0);
    let sheet = Sheet::new();
    let canvas = Canvas::new(&sheet, LETTERS, size.0 as f64, size.1 as f64);
    let place = layout(&canvas, &player.menu.placed(&with_card), &player.menu.view(&with_card));
    let found: Vec<_> = place.rows.iter().map(|row| clicks(&mut player, pixel(&place, 200.0, row.top + 0.5 * row.height))).collect();
    assert!(found == [vec![Answer::Chosen(1)], vec![], vec![], vec![]], "{found:?}");
}
