//! The pages that the player's AI agent has made: which one is open, and what is on it.

use canvas::{area, cleaned, Area};
use chart::{Board, Tone};
use coach::page::{Block, Chart, Page as Made};
use coach::{Kept, Shelf};
use menu::{Answer, Id, Item, Page};
use training::Trainer;

use super::{side, Step};

/// Drives into the exercise that waits.
pub const START: Id = 2;
const SHEET: Id = 1;
/// Of the first page, with its number.
const FIRST: Id = 100;

/// Which of them the player looks at, on their own page or beside a review.
#[derive(Clone, Debug, PartialEq)]
pub struct Reader {
    /// By its number. `None` beside a review that shows its own picture.
    page: Option<u32>,
    sheet: usize,
    /// The newest one so far. Beside a review, a newer one opens by itself.
    known: u32,
    is_beside_review: bool,
    /// Whether the window has room for it beside the menu. Until this page was drawn once, nobody knows.
    has_room: Option<bool>,
}

fn newest(shelf: Option<&Shelf>) -> Option<&Kept> {
    shelf.and_then(|shelf| shelf.pages().next())
}

impl Reader {
    /// Begins with the newest one.
    pub fn new(shelf: Option<&Shelf>) -> Reader {
        let newest = newest(shelf).map(|kept| kept.number);
        Reader { page: newest, sheet: 0, known: newest.unwrap_or(0), is_beside_review: false, has_room: None }
    }

    /// Beside a review, only one that the player hasn't seen yet opens by itself.
    pub fn beside_review(shelf: Option<&Shelf>) -> Reader {
        let is_new = newest(shelf).is_some_and(|kept| !kept.is_read);
        let all = Reader::new(shelf);
        Reader { page: all.page.filter(|_| is_new), is_beside_review: true, ..all }
    }

    /// Beside what is said of an exercise before it. A page that comes meanwhile opens by itself, as beside a review.
    pub fn beside_briefing(shelf: Option<&Shelf>, has_page: bool) -> Reader {
        let all = Reader::new(shelf);
        Reader { page: all.page.filter(|_| has_page), is_beside_review: true, ..all }
    }

    /// Once per frame. Gives the page that the player sees now for the first time.
    pub fn follow(&mut self, shelf: Option<&Shelf>) -> Option<u32> {
        if let Some(newest) = newest(shelf).filter(|kept| kept.number > self.known) {
            self.known = newest.number;
            // On their own page, the player may still read another one.
            if self.is_beside_review || self.page.is_none() {
                self.choose(newest.number);
            }
        }
        self.present(shelf).filter(|kept| self.has_room() && !kept.is_read).map(|kept| kept.number)
    }

    /// What is beside the menu, if there is room.
    pub fn present<'s>(&self, shelf: Option<&'s Shelf>) -> Option<&'s Kept> {
        shelf?.page(self.page?)
    }

    pub fn sheet(&self) -> usize {
        self.sheet
    }

    pub fn set_room(&mut self, has_room: bool) {
        self.has_room = Some(has_room);
    }

    pub fn has_room(&self) -> bool {
        self.has_room == Some(true)
    }

    pub fn choose(&mut self, number: u32) {
        self.open(Some(number));
    }

    fn open(&mut self, page: Option<u32>) {
        (self.page, self.sheet, self.has_room) = (page, 0, None);
    }

    /// Beside a review: from its own picture to the newest page, or back.
    pub fn change(&mut self, shelf: Option<&Shelf>) {
        let next = if self.present(shelf).is_some() { None } else { newest(shelf).map(|kept| kept.number) };
        self.open(next);
    }

    /// After the last sheet comes the first one again.
    pub fn turn(&mut self, shelf: Option<&Shelf>) {
        self.sheet = self.present(shelf).map_or(0, |kept| (self.sheet + 1) % kept.sheets.max(1));
    }

    /// The button for the next sheet, if there are several.
    pub(super) fn turning(&self, id: Id, shelf: Option<&Shelf>) -> Option<Item> {
        let kept = self.present(shelf).filter(|kept| kept.sheets > 1)?;
        Some(Item::button(id, &format!("Next sheet   {} of {}", self.sheet + 1, kept.sheets)).with_help("This page has more than one sheet. After the last one comes the first again."))
    }
}

/// The way to them, in the pause, on the start screen and on a review. It has its place there as long as the player has an
/// agent, so that nothing moves when a page comes.
pub fn entry(id: Id, shelf: Option<&Shelf>) -> Option<Item> {
    let Some(newest) = newest(Some(shelf?)) else {
        return Some(Item { why_not: Some(String::from("Your coach hasn't sent a page yet.")), ..Item::button(id, "From your coach") });
    };
    let label = if newest.is_read { "From your coach" } else { "New from your coach" };
    Some(Item::button(id, label).with_help(&clean(&newest.page.title)))
}

/// The button that leads to the coach's exercise, where the player first reads what to do. It keeps its place too, and says why there is nothing to start.
/// Nothing without an agent.
pub fn start(id: Id, trainer: Option<&Trainer>) -> Option<Item> {
    let trainer = trainer.filter(|trainer| trainer.shelf().is_some())?;
    let Some(told) = trainer.agents_exercise() else {
        let why_not = if trainer.is_making_agents() { "It is on its way." } else { "Your coach has none for you and this car now." };
        return Some(Item { why_not: Some(String::from(why_not)), ..Item::button(id, "Go to your coach's exercise") });
    };
    let label = if told.length() > 1 { format!("Go to your coach's {} exercises", told.length()) } else { String::from("Go to your coach's exercise") };
    let help = format!("{}. You first read what to do, and the car waits until you start.", clean(told.title()).trim_end_matches('.'));
    Some(Item::button(id, &label).with_help(&help))
}

/// `start` is the button for the exercise that waits, if one can begin now.
pub fn page(reader: &Reader, shelf: Option<&Shelf>, start: Option<Item>, subtitle: String) -> Page {
    let mut items: Vec<Item> = start.into_iter().map(|item| item.large()).collect();
    let has_sheets = shelf.is_some_and(|shelf| shelf.pages().any(|kept| kept.sheets > 1));
    // It keeps its place while the player goes from page to page.
    let single = || Item { why_not: Some(String::from("This page has only one.")), ..Item::button(SHEET, "Next sheet") };
    items.extend(has_sheets.then(|| reader.turning(SHEET, shelf).unwrap_or_else(single)));
    items.push(Item::heading("Pages to read"));
    let present = reader.present(shelf).map(|kept| kept.number);
    // A new one comes last, so that the others stay where they are.
    let mut pages: Vec<&Kept> = shelf.into_iter().flat_map(|shelf| shelf.pages()).collect();
    pages.reverse();
    for kept in pages {
        let label = clean(&kept.page.title);
        let label = if kept.is_read { label } else { format!("{label}   new") };
        items.push(Item::button(FIRST + kept.number, &label).own(present == Some(kept.number)));
    }
    if newest(shelf).is_none() {
        items.push(Item::text("There is none yet. Ask your coach, which is your own AI agent, for one, such as: show me where I lose time."));
    } else if reader.has_room == Some(false) {
        items.push(Item::text("This window is too narrow for them. Make it wider."));
    } else {
        items.push(Item::text("Your coach, which is your own AI agent, made them. They stay until you close the game."));
    }
    Page { subtitle, ..side("From your coach", items) }
}

pub fn answer(reader: &mut Reader, answer: &Answer, shelf: Option<&Shelf>) -> Step {
    match answer {
        Answer::Chosen(SHEET) => reader.turn(shelf),
        Answer::Chosen(id) if *id > FIRST => reader.choose(id - FIRST),
        Answer::Back => return Step::Back,
        _ => {}
    }
    Step::Stay
}

/// The part of a window that a page of the menu leaves free on its right. `top` is how much of the window a notice takes.
pub fn beside(page: Area, size: (u32, u32), top: f64) -> Area {
    let (left, gap) = (page.x + page.w, 0.03 * size.1 as f64);
    area(left + gap, top + gap, size.0 as f64 - left - 2.0 * gap, size.1 as f64 - top - 2.0 * gap)
}

fn clean(text: &str) -> String {
    cleaned(text).unwrap_or_default()
}

fn tone(tone: coach::page::Tone) -> Tone {
    match tone {
        coach::page::Tone::You => Tone::You,
        coach::page::Tone::Other => Tone::Other,
        coach::page::Tone::Good => Tone::Good,
        coach::page::Tone::Bad => Tone::Bad,
        coach::page::Tone::Quiet => Tone::Quiet,
    }
}

/// A page as the display draws it.
pub fn board(page: &Made) -> Board {
    let has_curves = page.blocks.iter().any(|block| matches!(block, Block::Chart(_)));
    let author = if has_curves { "By your coach. The curves are measured, from recorded drives." } else { "By your coach." };
    Board { title: clean(&page.title), author: String::from(author), blocks: page.blocks.iter().map(block).collect() }
}

fn block(block: &Block) -> chart::Block {
    match block {
        Block::Text { title, text } => chart::Block::Text { title: clean(title), text: clean(text) },
        Block::Numbers(numbers) => {
            let number = |one: &coach::page::Number| {
                chart::Number { value: clean(&one.value), label: clean(&one.label), detail: clean(&one.detail), tone: tone(one.tone) }
            };
            chart::Block::Numbers(numbers.iter().map(number).collect())
        }
        Block::Chart(chart) => chart::Block::Chart(curves(chart)),
        Block::Bars { title, rows } => {
            let bar = |one: &coach::page::Bar| chart::Bar { label: clean(&one.label), value: one.value, text: clean(&one.text), tone: tone(one.tone) };
            chart::Block::Bars(chart::Bars { title: clean(title), rows: rows.iter().map(bar).collect() })
        }
        Block::Table { title, columns, rows } => {
            let all = |texts: &Vec<String>| texts.iter().map(|text| clean(text)).collect::<Vec<String>>();
            chart::Block::Table(chart::Table { title: clean(title), columns: all(columns), rows: rows.iter().map(all).collect() })
        }
    }
}

fn curves(of: &Chart) -> chart::Chart {
    let curve = |one: &coach::page::Curve| chart::Curve { name: one.drive, from: one.from, to: one.to, values: one.values.clone() };
    let lane = |one: &coach::page::Lane| chart::Lane { title: clean(&one.title), curves: one.curves.iter().map(curve).collect() };
    chart::Chart {
        title: clean(&of.title),
        length: of.length,
        names: of.drives.iter().map(|drive| chart::Name { text: clean(&drive.name), tone: tone(drive.tone) }).collect(),
        lanes: of.lanes.iter().map(lane).collect(),
        spans: of.spans.iter().map(|span| chart::Span { text: clean(&span.name), from: span.from, to: span.to }).collect(),
        marks: of.marks.iter().map(|mark| chart::Mark { text: clean(&mark.text), place: mark.place }).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use coach::page::{Bar, Curve, Drive, Lane, Mark, Number, Span};

    fn made(title: &str) -> Made {
        Made { title: String::from(title), blocks: vec![Block::Text { title: String::new(), text: String::from("A text.") }] }
    }

    fn shelf(titles: &[(&str, usize)]) -> Shelf {
        let mut shelf = Shelf::default();
        for (title, sheets) in titles {
            shelf.put("plan", made(title), *sheets);
        }
        shelf
    }

    fn title(reader: &Reader, shelf: &Shelf) -> Option<String> {
        reader.present(Some(shelf)).map(|kept| kept.page.title.clone())
    }

    #[test]
    fn beside_a_review_a_new_page_opens_by_itself() {
        let mut shelf = shelf(&[("Old", 1)]);
        shelf.read(1);
        let mut reader = Reader::beside_review(Some(&shelf));
        reader.set_room(true);
        assert!(title(&reader, &shelf).is_none() && reader.follow(Some(&shelf)).is_none());
        shelf.put("plan", made("New"), 2);
        // It has to be drawn once before the player has seen it.
        assert!(reader.follow(Some(&shelf)).is_none() && title(&reader, &shelf) == Some(String::from("New")));
        reader.set_room(true);
        assert!(reader.follow(Some(&shelf)) == Some(2));
        shelf.read(2);
        assert!(reader.follow(Some(&shelf)).is_none());
        // To its own picture and back, and through the sheets.
        reader.change(Some(&shelf));
        assert!(title(&reader, &shelf).is_none() && reader.follow(Some(&shelf)).is_none());
        reader.change(Some(&shelf));
        reader.turn(Some(&shelf));
        assert!(reader.sheet() == 1 && reader.turning(1, Some(&shelf)).unwrap().label.ends_with("2 of 2"));
        reader.turn(Some(&shelf));
        assert!(reader.sheet() == 0);
        // One that came while they drove is there at once, and without room nobody has seen it.
        shelf.put("plan", made("Newer"), 1);
        let mut later = Reader::beside_review(Some(&shelf));
        assert!(title(&later, &shelf) == Some(String::from("Newer")) && later.follow(Some(&shelf)).is_none());
        later.set_room(false);
        assert!(later.follow(Some(&shelf)).is_none());
    }

    /// Nothing takes away what the player reads.
    #[test]
    fn on_their_own_page_a_new_one_waits() {
        let mut shelf = shelf(&[("One", 1), ("Two", 1)]);
        let mut reader = Reader::new(Some(&shelf));
        reader.set_room(true);
        assert!(reader.follow(Some(&shelf)) == Some(2));
        assert!(matches!(answer(&mut reader, &Answer::Chosen(FIRST + 1), Some(&shelf)), Step::Stay));
        shelf.put("plan", made("Three"), 1);
        reader.set_room(true);
        assert!(reader.follow(Some(&shelf)) == Some(1) && title(&reader, &shelf) == Some(String::from("One")));
        shelf.read(1);
        let shown = page(&reader, Some(&shelf), None, String::new());
        let labels: Vec<(&str, bool)> = shown.items.iter().map(|item| (item.label.as_str(), item.is_own)).collect();
        assert!(labels[1..4] == [("One", true), ("Two   new", false), ("Three   new", false)], "{labels:?}");
        assert!(matches!(answer(&mut reader, &Answer::Back, Some(&shelf)), Step::Back));
        // The first one that there is at all opens.
        let mut empty = Reader::new(None);
        empty.set_room(true);
        assert!(page(&empty, None, None, String::new()).items[1].label.contains("none yet") && entry(9, None).is_none());
        assert!(empty.follow(Some(&shelf)).is_none() && title(&empty, &shelf).is_some() && entry(9, Some(&shelf)).unwrap().label == "New from your coach");
        // The entry is there before the first page is, so nothing moves as that comes.
        assert!(entry(9, Some(&Shelf::default())).unwrap().why_not.is_some());
    }

    /// Only a page with curves says that something is measured.
    #[test]
    fn a_page_becomes_a_board_block_by_block() {
        let text = |words: &str| String::from(words);
        let tone = coach::page::Tone::Bad;
        let chart = Chart {
            title: text("Speed"),
            length: 100.0,
            drives: vec![Drive { name: text("Attempt 1"), tone }],
            lanes: vec![Lane { title: text("Speed, km/h"), curves: vec![Curve { drive: 0, from: 5.0, to: 90.0, values: vec![1.0, 2.0] }] }],
            spans: vec![Span { name: text("Kanzel"), from: -5.0, to: 40.0 }],
            marks: vec![Mark { text: text("Brake"), place: 20.0 }],
        };
        let blocks = vec![
            Block::Numbers(vec![Number { value: text("28 m"), label: text("early"), detail: text("too"), tone }]),
            Block::Bars { title: text("Lost"), rows: vec![Bar { label: text("A"), value: -1.0, text: text("-1"), tone }] },
            Block::Table { title: text("All"), columns: vec![text("A")], rows: vec![vec![text("1")]] },
        ];
        let without = board(&Made { title: text("One"), blocks: blocks.clone() });
        let with = board(&Made { title: text("One"), blocks: [blocks, vec![Block::Chart(chart)]].concat() });
        assert!(without.author == "By your coach." && with.author.contains("measured"));
        let [chart::Block::Numbers(numbers), chart::Block::Bars(bars), chart::Block::Table(table), chart::Block::Chart(curves)] = &with.blocks[..] else { panic!("{with:?}") };
        assert!(numbers[0].value == "28 m" && numbers[0].label == "early" && numbers[0].detail == "too" && numbers[0].tone == Tone::Bad);
        assert!(bars.rows[0].value == -1.0 && bars.rows[0].text == "-1" && table.rows[0][0] == "1" && table.columns[0] == "A");
        assert!(curves.lanes[0].curves[0].to == 90.0 && curves.spans[0].from == -5.0 && curves.marks[0].place == 20.0 && curves.names[0].tone == Tone::Bad);
    }
}
