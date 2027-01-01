//! Pages as an AI agent makes them, on a page of the menu's size beside it.

use canvas::{area, Area, Canvas, Sheet};
use chart::{Bar, Bars, Block, Board, Chart, Curve, Lane, Mark, Name, Number, Span, Table, Tone};
use tb_backend::Backend;
use tb_types::{Quad, Texture};

fn text(text: &str) -> String {
    String::from(text)
}

fn number(value: &str, label: &str, detail: &str, tone: Tone) -> Number {
    Number { value: text(value), label: text(label), detail: text(detail), tone }
}

/// Braking from `fast` at `braking` down to `slow` at `lowest`, and out of the corner again, in km/h.
fn speed(place: f64, braking: f64, lowest: f64, fast: f64, slow: f64) -> f64 {
    let way_in = ((place - braking) / (lowest - braking)).clamp(0.0, 1.0);
    let way_out = ((place - lowest) / 260.0).clamp(0.0, 1.0);
    let before = fast + 0.03 * place.min(braking);
    before - (before - slow) * (way_in * way_in * (3.0 - 2.0 * way_in)).powf(0.8) + 95.0 * way_out.powf(0.75)
}

fn curve(name: usize, of: impl Fn(f64) -> f64) -> Curve {
    Curve { name, from: 0.0, to: 400.0, values: (0..300).map(|i| of(400.0 * i as f64 / 299.0)).collect() }
}

fn names() -> Vec<Name> {
    vec![Name { text: text("Attempt 12, 9.84 s"), tone: Tone::You }, Name { text: text("The computer, 9.53 s"), tone: Tone::Other }]
}

fn chart(title: &str, lanes: Vec<Lane>, marks: &[(&str, f64)]) -> Block {
    let marks = marks.iter().map(|(words, place)| Mark { text: text(words), place: *place }).collect();
    let spans = vec![Span { text: text("Kanzel"), from: 90.0, to: 170.0 }, Span { text: text("Heimkehr"), from: 280.0, to: 390.0 }];
    Block::Chart(Chart { title: text(title), length: 400.0, names: names(), lanes, spans, marks })
}

fn speeds() -> Lane {
    Lane { title: text("Speed, km/h"), curves: vec![curve(0, |x| speed(x, 60.0, 130.0, 196.0, 88.0)), curve(1, |x| speed(x, 88.0, 135.0, 197.0, 97.0))] }
}

fn brakes() -> Lane {
    let push = |x: f64, from: f64, to: f64| if x < from || x > to { 0.0 } else { (100.0 * (x - from) / 4.0).min(92.0).min(100.0 * (to - x) / 30.0) };
    Lane { title: text("Brake, %"), curves: vec![curve(0, |x| push(x, 60.0, 128.0)), curve(1, |x| push(x, 88.0, 133.0))] }
}

fn throttles() -> Lane {
    let foot = |x: f64, off: f64, on: f64| if x < off { 100.0 } else if x < on { 0.0 } else { (4.0 * (x - on)).min(100.0) };
    Lane { title: text("Throttle, %"), curves: vec![curve(0, |x| foot(x, 58.0, 158.0)), curve(1, |x| foot(x, 87.0, 141.0))] }
}

fn gap() -> Lane {
    Lane { title: text("Time lost, s"), curves: vec![curve(0, |x| 0.31 * ((x - 50.0) / 200.0).clamp(0.0, 1.0) - 0.02 * (x / 25.0).sin())] }
}

fn advice() -> Block {
    let words = "Stay off the brake until the second board. One hard push, then let go slowly as you turn in. You brake 28 m too early and then roll into the corner, so the throttle comes late as well.";
    Block::Text { title: text("What to try"), text: text(words) }
}

fn board(title: &str, blocks: Vec<Block>) -> Board {
    Board { title: text(title), author: text("By your coach. The curves are from your recorded drives."), blocks }
}

fn bars() -> Block {
    let row = |label: &str, value: f64| Bar { label: text(label), value, text: format!("{value:+.2} s"), tone: if value > 0.0 { Tone::Bad } else { Tone::Good } };
    Block::Bars(Bars { title: text("Time lost in each corner"), rows: vec![row("Kanzel", 0.31), row("Heimkehr", 0.12), row("Steinbruch", -0.05), row("Way to the line", 0.02)] })
}

fn table() -> Block {
    let columns = ["Attempt", "Time", "Braked at", "Lowest", "At the exit"].map(text).into();
    let rows = [["9", "9.91 s", "3960 m", "88 km/h", "176 km/h"], ["10", "9.88 s", "3962 m", "90 km/h", "177 km/h"], ["11", "off the track", "3990 m", "104 km/h", "-"], ["12", "9.84 s", "3966 m", "88 km/h", "179 km/h"]];
    Block::Table(Table { title: text("Your last attempts"), columns, rows: rows.map(|row| row.map(text).into()).into() })
}

fn boards() -> Vec<(&'static str, Board)> {
    let numbers = || Block::Numbers(vec![
        number("28 m", "too early on the brake", "", Tone::Bad),
        number("0.31 s", "lost by the exit", "of 0.33 s in all", Tone::Bad),
        number("+9 km/h", "possible at the slowest point", "", Tone::Good),
    ]);
    let long = "This is a long paragraph with as many words as one may have, so that there is something to break into lines. ".repeat(6);
    vec![
        ("one-chart", board("Kanzel: brake later, leave faster", vec![numbers(), chart("Speed", vec![speeds()], &[("Brake here", 88.0)]), advice()])),
        ("lanes", board("Where you brake, and what it costs", vec![chart("", vec![speeds(), brakes(), throttles()], &[("Brake here", 88.0), ("Off the brake", 133.0), ("Full throttle", 166.0)]), advice()])),
        ("gap", board("Where the time goes", vec![chart("Against the computer", vec![gap()], &[]), bars(), table()])),
        ("words", board("A page of words alone", vec![advice(), Block::Text { title: String::new(), text: String::from(long.trim_end()) }, table()])),
        ("full", board("Everything on one page, which goes on to another", vec![numbers(), chart("Speed", vec![speeds()], &[]), bars(), table(), chart("Pedals", vec![brakes(), throttles()], &[("Brake here", 88.0)]), advice()])),
    ]
}

/// Beside the review's page, or beside a narrower one.
fn place(size: (u32, u32), page: f64) -> Area {
    let (w, h) = (size.0 as f64, size.1 as f64);
    let (left, gap) = ((96.0 + page) * h / 1080.0, 0.03 * h);
    area(left + gap, gap, w - left - 2.0 * gap, h - 2.0 * gap)
}

pub fn save(backend: &mut Backend, letters: Texture, folder: &str) -> Result<(), String> {
    let sheet = Sheet::new();
    for (name, board) in boards() {
        for size in super::SIZES {
            let place = place(size, if name == "words" { 620.0 } else { 860.0 });
            let count = chart::sheets(&Canvas::new(&sheet, letters, size.0 as f64, size.1 as f64), &board);
            for number in 0..count {
                let mut canvas = Canvas::new(&sheet, letters, size.0 as f64, size.1 as f64);
                chart::draw(&mut canvas, &board, place, number);
                let mut quads: Vec<Quad> = super::background(size, false);
                let board = canvas.into_quads();
                let path = format!("{folder}/board-{name}-{}-{}x{}.ppm", number + 1, size.0, size.1);
                println!("{path}: {} quads, sheet {} of {count}", board.len(), number + 1);
                quads.extend(board);
                super::draw(backend, &quads, size, &path)?;
            }
        }
    }
    Ok(())
}
