use super::*;
use math::vec3;
use tb_types::WHITE;

const FRAME: f64 = 1.0 / 60.0;

fn facts() -> Facts {
    let around = |i: usize| 2.0 * std::f64::consts::PI * i as f64 / 200.0;
    let outline = (0..200).map(|i| vec3(600.0 * around(i).cos(), 250.0 * around(i).sin(), 0.0)).collect();
    Facts { name: String::from("Möwenkai"), length: 4321.0, corners: Some(14), outline }
}

fn curtain(moves: bool) -> Curtain {
    let mut curtain = Curtain::new(WHITE, moves);
    curtain.show("Möwenkai", Some(&facts()));
    curtain
}

/// One that is through with the start of the game.
fn clear() -> Curtain {
    let mut curtain = curtain(true);
    for _ in 0..200 {
        curtain.pass(FRAME, Goal::Clear, 1.0);
    }
    assert!(curtain.darkness == 0.0 && !curtain.is_first && curtain.growth == 0.0 && curtain.line == 1.0);
    curtain
}

/// Whatever the shares are, the line only goes forwards, and it gets to its end soon after they do.
#[test]
fn the_line_never_goes_back() {
    let mut curtain = clear();
    curtain.show("Rabenkamm", None);
    assert!(curtain.line == 0.0);
    let mut before = 0.0;
    for (i, share) in [0.3, 0.1, f64::NAN, 0.7, -1.0, f64::INFINITY, 0.75, 0.2].into_iter().enumerate() {
        for _ in 0..12 {
            curtain.pass(FRAME * (1 + i % 3) as f64, Goal::Clear, share);
            assert!(curtain.line >= before && curtain.line <= 0.9);
            before = curtain.line;
        }
    }
    assert!(curtain.line > 0.6);
    for _ in 0..30 {
        curtain.pass(FRAME, Goal::Clear, 1.0);
    }
    assert!(curtain.line == 1.0);
    // More of the same track, and then no other track, begin nothing anew.
    curtain.show("Rabenkamm", Some(&facts()));
    curtain.show("Rabenkamm", None);
    assert!(curtain.line == 1.0 && !curtain.wants_facts("Rabenkamm") && curtain.wants_facts("Möwenkai"));
}

/// The work comes in steps with long waits between them, and the eye sees each jerk at 144 images a second.
#[test]
fn the_line_never_jerks_and_never_runs_away() {
    let mut curtain = curtain(true);
    let frame = 1.0 / 144.0;
    let (mut line, mut speed) = (0.0, 0.0);
    for (share, count) in [(0.0, 20), (0.45, 60), (0.46, 100), (0.8, 10), (0.85, 200), (1.0, 60)] {
        for _ in 0..count {
            curtain.pass(frame, Goal::Dark, share);
            let now = (curtain.line - line) / frame;
            // From standing still to its full pace, it takes some ten images. Only its very end is sudden.
            assert!((now - speed).abs() < 0.2 || curtain.line == 1.0);
            assert!(curtain.line <= share + HEADROOM * (1.0 - share) + 0.01);
            (line, speed) = (curtain.line, now);
        }
    }
    assert!(curtain.line == 1.0);
}

/// The images until the world may come, if the track is there at once.
fn images(curtain: &mut Curtain) -> u32 {
    let mut count = 0;
    while !curtain.is_done() {
        curtain.pass(FRAME, Goal::Dark, 1.0);
        count += 1;
        assert!(count < 100 && curtain.is_dark());
    }
    count
}

#[test]
fn the_start_takes_its_time_unless_somebody_presses() {
    let count = images(&mut curtain(true));
    assert!(count >= 42 && count <= 52);
    let mut pressed = curtain(true);
    pressed.pass(FRAME, Goal::Dark, 0.1);
    assert!(!pressed.is_done());
    pressed.skip();
    assert!(images(&mut pressed) == 0);
    // For tests, there is neither the least time nor a fade.
    let mut quick = curtain(false);
    assert!(images(&mut quick) == 0);
    quick.pass(0.0, Goal::Clear, 1.0);
    assert!(quick.darkness == 0.0 && quick.growth == 0.0);
    quick.pass(0.0, Goal::Dark, 0.0);
    assert!(quick.is_dark());
}

/// A player who chooses again while it gets dark sees the old world come back.
#[test]
fn the_dark_comes_and_goes_without_a_jump() {
    let mut curtain = clear();
    let mut before = 0.0;
    for goal in [Goal::Dark, Goal::Dark, Goal::Dark, Goal::Clear, Goal::Clear, Goal::Dark, Goal::Dark, Goal::Dark, Goal::Dark] {
        curtain.pass(FRAME, goal, 1.0);
        assert!((curtain.darkness - before).abs() <= FRAME / FALL + 1e-9);
        assert!((curtain.darkness > before) == (goal == Goal::Dark));
        before = curtain.darkness;
    }
    for _ in 0..4 {
        curtain.pass(FRAME, Goal::Dark, 1.0);
    }
    assert!(curtain.is_dark() && curtain.growth == 0.0);
    // Only a long wait brings the large outline.
    for _ in 0..60 {
        curtain.pass(FRAME, Goal::Dark, 1.0);
    }
    assert!(curtain.growth == 1.0);
}

fn is_inside(quads: &[Quad], size: (u32, u32)) -> bool {
    quads.iter().all(|quad| {
        quad.x >= 0.0 && quad.y >= 0.0 && quad.x + quad.w <= size.0 as f32 + 0.01 && quad.y + quad.h <= size.1 as f32 + 0.01
    })
}

/// In all windows and at all times, it stays in the window and leaves the page alone.
#[test]
fn nothing_leaves_the_window_or_covers_the_page() {
    for size in [(1280, 720), (1920, 1080), (3840, 2160), (3440, 1440), (1024, 768), (640, 480), (560, 480), (300, 200), (1, 1)] {
        let mut curtain = clear();
        curtain.show("Rabenkamm", Some(&Facts { name: String::from("Rabenkamm"), ..facts() }));
        // As wide as the start screen's.
        let right = (0.66 * size.1 as f32).min(size.0 as f32);
        // Behind a page above a pause, the whole window is darker, also on the monitors beside it.
        let shade = Quad::plain(-50.0, 0.0, size.0 as f32 + 100.0, size.1 as f32, [0.0, 0.0, 0.0, 0.5]);
        let page = [shade, Quad::plain(0.0, 0.0, right, size.1 as f32, [1.0; 4])];
        let mut seen = 0;
        for i in 0..90 {
            curtain.pass(FRAME, if i < 60 { Goal::Dark } else { Goal::Clear }, i as f64 / 50.0);
            for has_card in [false, true] {
                let quads = curtain.front(size, &page, has_card);
                assert!(is_inside(&quads, size) && quads.iter().all(|quad| quad.x >= right - 0.01));
                seen += quads.len().min(1);
                // News that stands apart at the right takes nothing away.
                let left = size.0 as f32 - 8.0;
                let with_news = [page[0], page[1], Quad::plain(left, 0.0, 8.0, 8.0, [1.0; 4])];
                curtain.set_apart(Some(left as f64));
                assert!(right > left || format!("{:?}", curtain.front(size, &with_news, has_card)) == format!("{quads:?}"));
                curtain.set_apart(None);
            }
        }
        // There is room in all windows of a usual shape.
        assert!(size.0 < 1100 || seen > 90);
        let start = self::curtain(true);
        let quads = start.quads(size);
        assert!(is_inside(&quads, size) && (size.0 < 600 || quads.len() > 100));
    }
}

/// With three monitors, the middle one's corner is the origin, and it gets dark on all of them.
#[test]
fn it_gets_dark_on_all_monitors_and_behind_the_page() {
    let mut curtain = clear();
    assert!(curtain.behind((1920, 1080), (1900, 1910)).is_none());
    for _ in 0..10 {
        curtain.pass(FRAME, Goal::Dark, 1.0);
    }
    let quad = curtain.behind((1920, 1080), (1900, 1910)).unwrap();
    assert!((quad.x, quad.y, quad.w, quad.h) == (-1900.0, 0.0, 5730.0, 1080.0) && quad.colour == DARK);
    let page = [Quad::plain(10.0, 10.0, 50.0, 50.0, [1.0; 4])];
    curtain.keep(&page, false);
    let same = |quads: Vec<Quad>| quads.len() == 1 && (quads[0].x, quads[0].w) == (10.0, 50.0) && quads[0].colour[3] == 1.0;
    assert!(same(curtain.quads((1920, 1080))) && same(curtain.page(page.to_vec())));
    // At the start of the game, the page comes with the world.
    let mut start = self::curtain(true);
    assert!(start.page(page.to_vec())[0].colour[3] == 0.0);
    start.pass(0.2, Goal::Clear, 1.0);
    let part = start.page(page.to_vec())[0].colour[3];
    assert!(part > 0.1 && part < 0.9);
}
