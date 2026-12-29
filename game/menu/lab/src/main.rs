//! Draws a page with every kind of item, without a window, and writes images for a person to look at. Then it measures how
//! long a page takes.
//!
//!   tools/rbuild build //game/menu/lab //backend:shaders
//!   tools/offscreen bazel-bin/game/menu/lab/lab bazel-bin/backend/shaders FOLDER
//!
//! FOLDER has to exist. The images are PPM files, which `magick a.ppm a.png` converts.

use menu::{Device, Entrance, Item, Kind, Menu, Page, Place};
use std::process::ExitCode;
use std::time::Instant;
use tb_backend::{Backend, Config};
use tb_types::{Camera, Event, Headset, PadId, PadKind, Quad};

const SIZES: [(u32, u32); 4] = [(1920, 1080), (1280, 720), (640, 360), (3440, 1440)];
/// What the main thread may spend on a page, in microseconds.
const MOST_TIME: u128 = 300;
const DOWN: u32 = 81;
const RIGHT: u32 = 79;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: lab SHADERS FOLDER");
        return ExitCode::FAILURE;
    }
    match run(&args[1], &args[2]) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("lab: {message}");
            ExitCode::FAILURE
        }
    }
}

fn page(title: &str, items: Vec<Item>) -> Page {
    Page {
        title: String::from(title),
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

/// As the start screen: rows of three weights, the sign and a card.
fn weights() -> Page {
    let options = vec![String::from("Morning"), String::from("Evening")];
    let mut mine = Item::new(6, "2", Kind::Row(["You", "Roadster", "+0.412"].iter().map(|word| String::from(*word)).collect())).own(true);
    mine.help = String::from("Your own line in a table.");
    let items = vec![
        Item::button(1, "Drive").large().with_help("Alone on the track, for as long as you like."),
        Item::button(2, "Qualifying").large().with_state("3rd of 8"),
        Item::new(3, "Time of day", Kind::Choice { options, at: 0 }),
        mine,
        Item::button(4, "Settings").quiet(),
        Item::button(5, "Quit").quiet(),
    ];
    let card = vec![Item::heading("Controls"), Item::fact("Steer", "Left stick"), Item::fact("Throttle", "Right trigger")];
    Page { card, has_sign: true, ..page("Trailbrake", items) }
}

/// Every kind of item but cells.
fn kinds() -> Page {
    let slider = Kind::Slider { value: 65.0, least: 0.0, most: 100.0, step: 5.0, unit: String::from("%") };
    let options = vec![String::from("Low"), String::from("Medium"), String::from("High")];
    let mut second = Item::new(5, "Rumble", slider.clone()).with_help("How strongly the gamepad shakes.");
    second.second = Some(String::from("Default"));
    let mut off = Item::new(6, "Ghost", Kind::Switch(false));
    off.why_not = Some(String::from("There is no lap to race against yet."));
    let mut items = vec![
        Item::heading("Every kind of item"),
        Item::button(1, "A button").with_help("One line about what it does."),
        Item::new(2, "ABS", Kind::Switch(true)).with_help("Keeps braked wheels from locking."),
        Item::new(3, "Traction control", Kind::Switch(false)),
        Item::new(4, "Picture quality", Kind::Choice { options, at: 1 }).with_help("Lower ones are for slower graphics cards."),
        second,
        off,
        Item::heading("To read"),
        Item::fact("Throttle", "Right trigger"),
        Item::fact("Brake", "Left trigger"),
    ];
    items.push(Item::text("The car starts in first gear. For reverse, stop and shift down twice."));
    let tabs = ["Driving", "Display", "Sound", "Controls"];
    Page { tabs: tabs.iter().map(|tab| String::from(*tab)).collect(), tab: 1, ..page("Settings", items) }
}

fn keys() -> Page {
    let rows = [
        ["Steer left", "A", "Left arrow", "-"],
        ["Steer right", "D", "Right arrow", "-"],
        ["Throttle", "W", "Up arrow", "-"],
        ["Brake", "S", "Down arrow", "-"],
        ["Shift up", "E", "-", "Right shoulder"],
        ["Shift down", "Q", "-", "Left shoulder"],
        ["Back on the track", "T", "-", "X"],
        ["Back to the start", "R", "-", "Back (view)"],
    ];
    let names = |cells: &[&str]| cells.iter().map(|cell| String::from(*cell)).collect();
    let mut items = vec![Item::new(0, "", Kind::Heading(names(&["Key", "Second key", "Gamepad"])))];
    for (i, row) in rows.iter().enumerate() {
        items.push(Item::new(i as u32 + 1, row[0], Kind::Cells(names(&row[1..]))));
    }
    items.push(Item::button(99, "All as they were"));
    Page { place: Place::Centre, ..page("Keys and buttons", items) }
}

fn laps(count: u32) -> Page {
    let columns = |a: &str, b: &str, c: &str| Kind::Row(vec![String::from(a), String::from(b), String::from(c)]);
    let mut items = vec![Item::new(0, "Lap", Kind::Heading(vec![String::from("Behind"), String::from("Car"), String::from("Day")]))];
    for i in 0..count {
        let time = format!("1:{:02}.{:03}", 23 + i / 9, (i * 137) % 1000);
        let row = columns(&format!("+{}.{:03}", i / 9, (i * 137) % 1000), "Roadster", "23 December 2026");
        items.push(Item::new(i + 1, &time, row).with_help("Race against it, watch it, or delete it."));
    }
    Page { place: Place::Centre, ..page("Laps", items) }
}

fn run(shaders: &str, folder: &str) -> Result<(), String> {
    let letters = canvas::letters();
    let config = Config {
        width: 64,
        height: 64,
        audio_rate: 48000,
        validation: false,
        headless: true,
        audio: false,
        vsync: false,
        fullscreen: false,
        headset: false,
    };
    let mut backend = Backend::start(&config, "menu lab", shaders).map_err(|error| format!("start: {error:?}"))?;
    let texture = backend
        .create_texture(letters.width, letters.height, &letters.rgba)
        .map_err(|error| format!("texture: {error:?}"))?;
    let mut menu = Menu::new(texture, Device::Keyboard);

    let bar = Page { place: Place::Bar, darkness: 0.0, items: kinds().items.split_off(2), ..page("Watching", Vec::new()) };
    let pages = [("kinds", kinds(), 4), ("keys", keys(), 4), ("laps", laps(100), 30), ("bar", bar, 0), ("weights", weights(), 1)];
    let devices = [(1, PadKind::Xbox), (2, PadKind::PlayStation)];
    for (pad, kind) in devices {
        menu.meet(PadId(pad), kind);
    }
    for (name, page, steps) in &pages {
        for (i, size) in SIZES.iter().enumerate() {
            menu.open(None);
            for _ in 0..*steps {
                tap(&mut menu, page, *size, DOWN);
            }
            tap(&mut menu, page, *size, RIGHT);
            // A picture for each device.
            match i {
                1 => menu.watch(&Event::PadButton { pad: PadId(2), button: 0, down: true }),
                2 => menu.watch(&Event::PadButton { pad: PadId(1), button: 0, down: true }),
                3 => {
                    menu.handle(&Event::MouseMove { x: 0.0, y: 0.0, at: [0, 0] }, page, &mut Vec::new());
                    menu.handle(&Event::MouseMove { x: 0.0, y: 0.0, at: [9, 0] }, page, &mut Vec::new());
                }
                _ => {}
            }
            let mut quads = background(*size);
            quads.append(&mut menu.quads(page, *size, 0.0));
            draw(&mut backend, &quads, *size, &format!("{folder}/{name}-{}x{}.ppm", size.0, size.1))?;
        }
    }
    // From the end of one page to the next, and two rows down on it.
    menu.begin_motion();
    let size = SIZES[0];
    let ways = [("deeper", kinds(), weights(), Entrance::Deeper), ("first", weights(), kinds(), Entrance::First)];
    for (name, before, page, entrance) in &ways {
        menu.open(None);
        menu.quads(before, size, 0.0);
        menu.open(None);
        menu.enter(*entrance);
        for i in 0..6 {
            if i == 3 {
                menu.pass(1.0, page, &mut Vec::new());
                menu.quads(page, size, 0.0);
                tap(&mut menu, page, size, DOWN);
                tap(&mut menu, page, size, RIGHT);
            }
            menu.pass(0.015, page, &mut Vec::new());
            let mut quads = background(size);
            quads.append(&mut menu.quads(page, size, 0.0));
            draw(&mut backend, &quads, size, &format!("{folder}/{name}-{i}.ppm"))?;
        }
    }
    let mut is_slow = false;
    for (name, page) in [("kinds", kinds()), ("100 laps", laps(100))] {
        is_slow = time(&mut menu, name, &page) || is_slow;
    }
    if is_slow { Err(format!("a page takes more than {MOST_TIME} us")) } else { Ok(()) }
}

fn tap(menu: &mut Menu, page: &Page, size: (u32, u32), scancode: u32) {
    menu.quads(page, size, 0.0);
    for down in [true, false] {
        menu.handle(&Event::Key { scancode, down }, page, &mut Vec::new());
    }
}

/// What a frame costs in which the mouse moves, which is the most. True if 1 in 100 is over the limit.
fn time(menu: &mut Menu, name: &str, page: &Page) -> bool {
    let mut times = Vec::new();
    menu.open(None);
    for i in 0..2000 {
        let at = [400 + i % 500, 300 + i % 300];
        let begin = Instant::now();
        // As in a frame of the game, which makes the page three times.
        let made = page.clone();
        menu.handle(&Event::MouseMove { x: 1.0, y: 1.0, at }, &made, &mut Vec::new());
        let made = page.clone();
        menu.pass(0.007, &made, &mut Vec::new());
        let made = page.clone();
        let quads = menu.quads(&made, (1920, 1080), 0.0);
        times.push(begin.elapsed().as_micros());
        assert!(!quads.is_empty());
    }
    times.sort();
    let slow = times[times.len() * 99 / 100];
    println!("{name}: {} us in the middle, {slow} us in 1 of 100 frames", times[times.len() / 2]);
    slow > MOST_TIME
}

/// Sky, ground and a white line, as behind the page in the game.
fn background(size: (u32, u32)) -> Vec<Quad> {
    let (width, height) = (size.0 as f32, size.1 as f32);
    let horizon = (height * 0.45).round();
    vec![
        Quad::plain(0.0, 0.0, width, horizon, [0.20, 0.42, 0.80, 1.0]),
        Quad::plain(0.0, horizon, width, height - horizon, [0.09, 0.10, 0.09, 1.0]),
        Quad::plain(0.0, (height * 0.7).round(), width, (height * 0.01).round(), [0.8, 0.8, 0.8, 1.0]),
    ]
}

fn draw(backend: &mut Backend, quads: &[Quad], size: (u32, u32), path: &str) -> Result<(), String> {
    let camera = Camera::blank([0.0, 0.0, 0.0, 1.0]);
    let mut rgba = vec![0; size.0 as usize * size.1 as usize * 4];
    let (mirror, mirror_draws) = (&tb_types::Mirror::NONE, &[]);
    let scene = tb_types::Scene { camera: &camera, draws: &[], lines: &[], quads, mirror, mirror_draws, sides: &[], side_draws: &[], headset: &Headset::NONE };
    backend.draw_offscreen(size.0, size.1, &scene, &mut rgba).map_err(|error| format!("{path}: {error:?}"))?;
    let mut bytes = format!("P6\n{} {}\n255\n", size.0, size.1).into_bytes();
    for i in 0..rgba.len() / 4 {
        for j in 0..3 {
            bytes.push(rgba[4 * i + j]);
        }
    }
    std::fs::write(path, &bytes).map_err(|error| format!("{path}: {error}"))
}
