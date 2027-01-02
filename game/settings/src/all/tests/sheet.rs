use super::super::sheet::{COCKPIT, HEADSET, MONITORS, PAD, SCREEN};
use super::super::{change, cockpit_items, headset_items, leave_out_photo, monitor_items, pad_items, race_items, screen_items, Names, Setting, Settings, Sheet};
use super::standard;
use input::{Control, Controls};
use menu::{Answer, Kind, Page};
use tb_types::{Event, PadId, PadKind};

const ESCAPE: u32 = 41;
const SPACE: u32 = 44;
const T: u32 = 23;
const W: u32 = 26;
const START: u32 = 6;
const CONTROLS_TAB: usize = 3;

fn page(sheet: &Sheet, settings: &Settings) -> Page {
    let names = Names::of(settings.present().controls(), PadKind::PlayStation, |_| None);
    sheet.page(settings, &names)
}

/// Of the item with this label.
fn find(page: &Page, label: &str) -> menu::Item {
    page.items.iter().find(|item| item.label == label).unwrap().clone()
}

fn key(scancode: u32) -> Event {
    Event::Key { scancode, down: true }
}

fn button(button: u32) -> Event {
    Event::PadButton { pad: PadId(1), button, down: true }
}

/// Waits for a new key or button for a control.
fn choose(settings: &mut Settings, label: &str, cell: usize) -> Sheet {
    let mut sheet = Sheet::new();
    assert!(sheet.answer(&Answer::Tab(CONTROLS_TAB), settings, true));
    let id = find(&page(&sheet, settings), label).id;
    assert!(!sheet.is_waiting());
    assert!(sheet.answer(&Answer::Cell(id, cell), settings, true) && sheet.is_waiting());
    sheet
}

fn cells(page: &Page, label: &str) -> Vec<String> {
    match find(page, label).kind {
        Kind::Cells(cells) => cells,
        _ => Vec::new(),
    }
}

/// It would move through the page meanwhile, and the next key would change what is out of sight.
#[test]
fn a_wheel_does_nothing_while_the_page_waits_for_a_key() {
    let mut settings = standard();
    let mut sheet = choose(&mut settings, "Shift up", 0);
    let press = Event::WheelButton { wheel: tb_types::WheelId(1), button: 128, down: true };
    assert!(sheet.handle(&press, &mut settings) && sheet.is_waiting());
    assert!(sheet.handle(&key(41), &mut settings) && !sheet.handle(&press, &mut settings));
}

#[test]
fn every_setting_is_on_a_page_and_can_be_changed_there() {
    let mut settings = standard();
    let mut sheet = Sheet::new();
    let mut seen = 0;
    for tab in 0..4 {
        assert!(sheet.answer(&Answer::Tab(tab), &mut settings, false));
        let now = page(&sheet, &settings);
        assert!(now.tab == tab && now.tabs.len() == 4);
        // Each item has an id of its own.
        for i in 0..now.items.len() {
            for j in 0..i {
                assert!(!now.items[i].is_selectable() || now.items[i].id != now.items[j].id);
            }
        }
        for item in &now.items {
            let before = settings.clone();
            let answer = match &item.kind {
                Kind::Switch(is_on) => Answer::Switched(item.id, !is_on),
                Kind::Choice { options, at } => {
                    assert!(*at < options.len());
                    Answer::Picked(item.id, at + 1)
                }
                Kind::Slider { value, step, .. } => Answer::Moved(item.id, value - step),
                _ => continue,
            };
            seen += 1;
            assert!(sheet.answer(&answer, &mut settings, false));
            assert!(settings.present() != before.present() && settings.saved() == settings.present());
            assert!(page(&sheet, &settings) != now);
            if item.second.is_some() {
                assert!(sheet.answer(&Answer::Second(item.id), &mut settings, false));
                assert!(settings.present() == before.present());
            }
        }
    }
    // Those of a race have a page of their own, and so have the measures of three monitors, the cockpit, the headset, the
    // display and the gamepad.
    let pages = [
        race_items(&settings),
        pad_items(&settings),
        monitor_items(&settings),
        cockpit_items(&settings),
        headset_items(&settings),
        screen_items(&settings, false),
    ];
    for item in pages.into_iter().flatten() {
        let before = settings.clone();
        let answer = match &item.kind {
            Kind::Choice { options, at } => Answer::Picked(item.id, (at + 1) % options.len()),
            Kind::Slider { value, step, least, .. } if value == least => Answer::Moved(item.id, value + step),
            Kind::Slider { value, step, .. } => Answer::Moved(item.id, value - step),
            Kind::Switch(is_on) => Answer::Switched(item.id, !is_on),
            _ => panic!(),
        };
        seen += 1;
        assert!(change(&answer, &mut settings) && settings.present() != before.present());
        assert!(change(&Answer::Second(item.id), &mut settings) && settings.present() == before.present());
    }
    assert!(!change(&Answer::Back, &mut settings) && !change(&Answer::Chosen(1), &mut settings));
    // The start screen has those of the car, its livery, the track, the time of day and the weather. Nobody sets how far the
    // first drive is, or whether somebody has driven.
    assert!(seen == Setting::ALL.len() - 7);
    let hours = [(0, 7.0), (1, 12.0), (2, 15.0), (3, 18.0), (4, 19.25), (5, 23.0)];
    assert!(settings.present().hour() == 15.0);
    for (place, hour) in hours {
        settings.choose(Setting::Hour, place as f64);
        assert!(settings.present().hour() == hour);
    }
    assert!(settings.present().weather() == tb_types::Weather::Dry);
    for (place, weather) in tb_types::Weather::ALL.into_iter().enumerate() {
        settings.choose(Setting::Weather, place as f64);
        assert!(settings.present().weather() == weather && super::super::weathers::FILES[place] == weather.name());
    }
    for answer in [Answer::Back, Answer::Go] {
        assert!(!sheet.answer(&answer, &mut settings, false));
    }
}

#[test]
fn only_three_monitors_have_measures() {
    let mut settings = standard();
    let mut sheet = Sheet::new();
    sheet.answer(&Answer::Tab(1), &mut settings, false);
    let has_button = |sheet: &Sheet, settings: &Settings| page(sheet, settings).items.iter().any(|item| item.id == MONITORS);
    assert!(!has_button(&sheet, &settings));
    settings.choose(Setting::Monitors, 1.0);
    assert!(has_button(&sheet, &settings));
    // The caller opens that page.
    assert!(!sheet.answer(&Answer::Chosen(MONITORS), &mut settings, false));
    let kinds: Vec<Kind> = monitor_items(&settings).into_iter().map(|item| item.kind).collect();
    let unit = |unit: &str| kinds.iter().any(|kind| matches!(kind, Kind::Slider { unit: own, .. } if own == unit));
    assert!(kinds.len() == 5 && unit("cm") && unit("mm") && unit("%"));
}

#[test]
fn the_demo_has_only_what_works_on_a_page() {
    let settings = standard();
    let (mut whole, mut demo) = (Sheet::new(), Sheet::of_demo());
    let mut counts = Vec::new();
    for tab in 0..page(&whole, &settings).tabs.len() {
        for sheet in [&mut whole, &mut demo] {
            sheet.answer(&Answer::Tab(tab), &mut standard(), false);
        }
        let own = page(&demo, &settings).items;
        for word in ["Fullscreen", "AI agent", "Look for", "Monitors", "VR headset", "Steering wheel", "Quit from a page", "Practise"] {
            assert!(own.iter().all(|item| !item.label.starts_with(word)));
        }
        counts.push(page(&whole, &settings).items.len() - own.len());
    }
    assert!(counts == [2, 5, 0, 6]);
    // The page of the display goes by the same.
    let labels: Vec<String> = screen_items(&settings, true).into_iter().map(|item| item.label).collect();
    assert!(labels == ["Size", "Times and places", "Gap to the ghost", "Map", "Speed, gear and pedals", "Tyres and load", "Frame rate"]);
    // The caller opens it.
    assert!(!demo.answer(&Answer::Chosen(SCREEN), &mut standard(), false));
}

/// Whoever touches nothing drives as before these settings, to the last bit.
#[test]
fn a_gamepad_is_as_usual_until_somebody_changes_it() {
    let mut settings = standard();
    assert!(settings.present().pad_tuning() == input::PadTuning::USUAL);
    let mut sheet = Sheet::new();
    sheet.answer(&Answer::Tab(CONTROLS_TAB), &mut settings, false);
    // The caller opens its page.
    let id = find(&page(&sheet, &settings), "Gamepad").id;
    assert!(id == PAD && !sheet.answer(&Answer::Chosen(PAD), &mut settings, false));
    let new = [Setting::StickCentre, Setting::StickSpeed, Setting::StickDead, Setting::TriggerDead, Setting::PadBrake];
    for (setting, value) in new.into_iter().zip([50.0, 150.0, 20.0, 10.0, 30.0]) {
        settings.choose(setting, value);
    }
    let stick = tb_types::StickFeel { linear: 0.5, speed: 1.5 };
    assert!(settings.present().pad_tuning() == input::PadTuning { stick_from: 0.2, trigger_from: 0.1, soft_brake: 0.3, stick });
}

#[test]
fn the_view_from_the_cockpit_has_a_page() {
    let mut settings = standard();
    let mut sheet = Sheet::new();
    sheet.answer(&Answer::Tab(1), &mut settings, false);
    assert!(page(&sheet, &settings).items.iter().any(|item| item.id == COCKPIT));
    // The caller opens that page.
    assert!(!sheet.answer(&Answer::Chosen(COCKPIT), &mut settings, false));
    // The seats on a monitor and in a headset have the same names, but are two.
    let height = cockpit_items(&settings).into_iter().find(|item| item.label == "Seat, up and down").unwrap();
    assert!(change(&Answer::Moved(height.id, 5.0), &mut settings));
    assert!(settings.present().number(Setting::CockpitHeight) == 5.0 && settings.present().number(Setting::SeatHeight) == 0.0);
    let forward = cockpit_items(&settings).into_iter().find(|item| item.label == "Seat, forward and back").unwrap();
    assert!(change(&Answer::Moved(forward.id, -20.0), &mut settings));
    assert!(settings.present().cockpit() == (-0.2, 0.05, 56.0));
}

#[test]
fn only_a_headset_has_a_seat() {
    let mut settings = standard();
    let mut sheet = Sheet::new();
    sheet.answer(&Answer::Tab(1), &mut settings, false);
    let has_button = |sheet: &Sheet, settings: &Settings| page(sheet, settings).items.iter().any(|item| item.id == HEADSET);
    assert!(!has_button(&sheet, &settings));
    settings.choose(Setting::Headset, 1.0);
    assert!(has_button(&sheet, &settings));
    // The caller opens that page.
    assert!(!sheet.answer(&Answer::Chosen(HEADSET), &mut settings, false));
    assert!(headset_items(&settings).len() == 6);
}

#[test]
fn a_new_key_takes_the_place() {
    let mut settings = standard();
    let mut sheet = choose(&mut settings, "Throttle", 0);
    let waiting = page(&sheet, &settings);
    assert!(cells(&waiting, "Throttle")[0] == "...");
    assert!(find(&waiting, "Brake").help == "Press the new key for \"Throttle\", or Escape to leave it. 5 s");
    // The end of the press that chose the place, and the stick, are for others.
    assert!(!sheet.handle(&Event::Key { scancode: 40, down: false }, &mut settings));
    assert!(!sheet.handle(&Event::PadAxis { pad: PadId(1), axis: 0, value: 0.5 }, &mut settings));
    assert!(sheet.handle(&key(SPACE), &mut settings) && !sheet.is_waiting());
    assert!(settings.present().controls().of_key(SPACE) == Some(Control::Throttle));
    assert!(settings.present().controls().of_key(W).is_none() && settings.saved() == settings.present());
    assert!(find(&page(&sheet, &settings), "Throttle").help == "\"Throttle\" has a new key.");
    // Now the same key is for the page again.
    assert!(!sheet.handle(&key(SPACE), &mut settings));
}

#[test]
fn two_controls_swap_and_an_empty_place_takes_the_key() {
    let mut settings = standard();
    let mut sheet = choose(&mut settings, "Throttle", 0);
    assert!(sheet.handle(&key(T), &mut settings));
    let controls = *settings.present().controls();
    assert!(controls.of_key(T) == Some(Control::Throttle) && controls.of_key(W) == Some(Control::Recover));
    assert!(find(&page(&sheet, &settings), "Pause").help.contains("have swapped their keys"));

    // Up is one of two keys, so it can go, but P is the only one of its control.
    let mut sheet = choose(&mut settings, "Next camera", 1);
    assert!(sheet.handle(&key(82), &mut settings));
    assert!(settings.present().controls().on(Control::Throttle).keys == [Some(T), None]);
    assert!(find(&page(&sheet, &settings), "Pause").help == "\"Next camera\" has that key now, and \"Throttle\" doesn't.");
    let before = settings.clone();
    let mut sheet = choose(&mut settings, "Shift up", 1);
    assert!(sheet.handle(&key(19), &mut settings) && settings == before);
    assert!(find(&page(&sheet, &settings), "Pause").help == "That is the only key of \"Pause\", so nothing has changed.");
    for fixed in [62, 67, 68, 227] {
        let mut sheet = choose(&mut settings, "Shift up", 0);
        assert!(sheet.handle(&key(fixed), &mut settings) && settings == before && !sheet.is_waiting());
        assert!(find(&page(&sheet, &settings), "Pause").help.starts_with("That key always does the same"));
    }

    let id = find(&page(&sheet, &settings), "All keys and buttons as they were").id;
    assert!(sheet.answer(&Answer::Chosen(id), &mut settings, false));
    assert!(*settings.present().controls() == Controls::standard());
}

#[test]
fn a_new_button_goes_by_the_gamepad() {
    let mut settings = standard();
    let mut sheet = choose(&mut settings, "Shift up", 2);
    assert!(find(&page(&sheet, &settings), "Pause").help.contains("or Options to leave it"));
    // A key doesn't count, and what goes back elsewhere does.
    assert!(sheet.handle(&key(SPACE), &mut settings) && sheet.is_waiting());
    assert!(sheet.handle(&button(1), &mut settings) && !sheet.is_waiting());
    assert!(cells(&page(&sheet, &settings), "Shift up") == ["E", "-", "Circle"]);
    // For a key, buttons don't count.
    let mut sheet = choose(&mut settings, "Shift up", 0);
    assert!(sheet.handle(&button(0), &mut settings) && sheet.is_waiting());
    // Without a gamepad there is nothing to press.
    let mut sheet = Sheet::new();
    sheet.answer(&Answer::Tab(CONTROLS_TAB), &mut settings, false);
    let id = find(&page(&sheet, &settings), "Brake").id;
    assert!(sheet.answer(&Answer::Cell(id, 2), &mut settings, false) && !sheet.is_waiting());
    assert!(find(&page(&sheet, &settings), "Brake").help == "Connect a gamepad to change its buttons.");
}

#[test]
fn waiting_stops() {
    let click = Event::MouseButton { button: 1, down: true, at: [5, 5] };
    let mut settings = standard();
    let before = settings.clone();
    for (cell, event) in [(0, key(ESCAPE)), (2, key(ESCAPE)), (0, button(START)), (2, button(START)), (1, button(1)), (0, click)] {
        let mut sheet = choose(&mut settings, "Back to the start", cell);
        assert!(sheet.handle(&event, &mut settings) && !sheet.is_waiting() && settings == before);
        assert!(!sheet.handle(&event, &mut settings));
    }
    // The rest of the game hears of these too.
    for event in [Event::Focus(false), Event::Minimised(true), Event::PadRemoved(PadId(1))] {
        let mut sheet = choose(&mut settings, "Back to the start", 0);
        assert!(!sheet.handle(&event, &mut settings) && !sheet.is_waiting() && settings == before);
    }
    let mut sheet = choose(&mut settings, "Back to the start", 0);
    sheet.pass(4.9);
    assert!(sheet.is_waiting() && find(&page(&sheet, &settings), "Pause").help.ends_with(" 1 s"));
    sheet.pass(0.2);
    assert!(!sheet.is_waiting() && !sheet.handle(&key(SPACE), &mut settings) && settings == before);
}

#[test]
fn names_go_by_the_layout() {
    // A French keyboard has a Z where others have the W.
    let french = |scancode: u32| if scancode == W { Some(String::from("Z")) } else { None };
    let names = Names::of(&Controls::standard(), PadKind::Xbox, french);
    assert!(names.keys(Control::Throttle) == "Z or Up arrow" && names.key(Control::Throttle) == "Z");
    assert!(names.keys(Control::Recover) == "T" && names.button(Control::Recover) == "X");
    assert!(names.button(Control::Mouse) == "-" && names.start() == "Start (menu)");
    let mut controls = Controls::standard();
    assert!(controls.assign_key(Control::Recover, true, W).is_ok());
    let names = Names::of(&controls, PadKind::Xbox, french);
    assert!(names.keys(Control::Throttle) == "Up arrow" && names.keys(Control::Recover) == "T or Z");
}

#[test]
fn only_a_game_with_its_files_offers_photo() {
    let mut settings = standard();
    let mut sheet = Sheet::new();
    sheet.answer(&Answer::Tab(1), &mut settings, false);
    let offers = |settings: &Settings| {
        let mut items = page(&sheet, settings).items;
        leave_out_photo(&mut items);
        let quality = items.into_iter().find(|item| item.label == "Quality").unwrap();
        matches!(quality.kind, Kind::Choice { options, .. } if options.iter().any(|name| name == "Photo") && options.len() == 5)
    };
    assert!(!offers(&settings));
    settings.choose(Setting::Quality, 4.0);
    assert!(offers(&settings));
}
