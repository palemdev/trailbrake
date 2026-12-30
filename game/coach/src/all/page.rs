//! A page that the agent made for the player: text, large numbers, charts, bars and tables.
//!
//! It holds only words and numbers. The agent's program has taken the curves out of the drives already, so the game needn't
//! look for anything. docs/COACH-PAGES.md has the reasons.

use tb_text::{Reader, Writer};

pub const MOST_BLOCKS: usize = 12;
pub const MOST_NUMBERS: usize = 4;
pub const MOST_DRIVES: usize = 4;
pub const MOST_LANES: usize = 3;
/// Of one curve.
pub const MOST_VALUES: usize = 300;
pub const MOST_MARKS: usize = 4;
/// No track has more corners.
pub const MOST_SPANS: usize = 60;
pub const MOST_ROWS: usize = 12;
pub const MOST_COLUMNS: usize = 6;

/// Of a text, as the agent has broken it.
pub const MOST_LINES: usize = 12;

/// In characters.
pub const LONGEST_TITLE: usize = 60;
pub const LONGEST_TEXT: usize = 600;
/// Of a large number or what stands at the end of a bar.
pub const LONGEST_VALUE: usize = 14;
pub const LONGEST_LABEL: usize = 40;
pub const LONGEST_MARK: usize = 24;
/// The longest cells of all columns of a table together, or its letters would get too small.
pub const WIDEST_TABLE: usize = 76;

/// In m.
const FAR: f64 = 100_000.0;
const LARGE: f64 = 1e9;

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub title: String,
    pub blocks: Vec<Block>,
}

/// Below each other, in this order. Titles may be empty.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// Its lines have `\n` between them. Each may still take several on the page.
    Text { title: String, text: String },
    /// Large, beside each other.
    Numbers(Vec<Number>),
    Chart(Chart),
    Bars { title: String, rows: Vec<Bar> },
    Table { title: String, columns: Vec<String>, rows: Vec<Vec<String>> },
}

/// What a colour says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// The player's own.
    You,
    /// Who they are compared with.
    Other,
    Good,
    Bad,
    Quiet,
}

impl Tone {
    pub const ALL: [Tone; 5] = [Tone::You, Tone::Other, Tone::Good, Tone::Bad, Tone::Quiet];
    pub const NAMES: [&str; 5] = ["you", "other", "good", "bad", "quiet"];

    pub fn named(name: &str) -> Option<Tone> {
        Tone::NAMES.iter().position(|other| *other == name).map(|at| Tone::ALL[at])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Number {
    /// Such as `28 m`.
    pub value: String,
    pub label: String,
    /// Small, below the label. It may be empty.
    pub detail: String,
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub label: String,
    /// How long it is. Below 0, it goes the other way.
    pub value: f64,
    /// Such as `+0.12 s`.
    pub text: String,
    pub tone: Tone,
}

/// Curves over a piece of the track. All places are in m from the beginning of the piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub title: String,
    pub length: f64,
    pub drives: Vec<Drive>,
    /// One for each thing that is measured.
    pub lanes: Vec<Lane>,
    /// The corners.
    pub spans: Vec<Span>,
    pub marks: Vec<Mark>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drive {
    /// Such as `Attempt 12, 9.84 s`.
    pub name: String,
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    /// With its unit, such as `Speed, km/h`.
    pub title: String,
    pub curves: Vec<Curve>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    /// Which of the chart's drives it is of, from 0 on.
    pub drive: usize,
    /// Where the first and the last value are. The others are spread evenly between them.
    pub from: f64,
    pub to: f64,
    pub values: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub name: String,
    pub from: f64,
    pub to: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub text: String,
    pub place: f64,
}

const KINDS: [&str; 5] = ["text", "numbers", "chart", "bars", "table"];

/// How the game can show these words. Easy signs that its letters lack become others that it has. `Err` has the first one
/// for which there is none.
pub fn shown(words: &str) -> Result<String, char> {
    let mut shown = String::new();
    for sign in words.chars() {
        match sign {
            ' '..='~' | 'Ä' | 'Ö' | 'Ü' | 'ä' | 'ö' | 'ü' => shown.push(sign),
            '\u{a0}' | '\u{2009}' | '\u{202f}' => shown.push(' '),
            '\u{2018}' | '\u{2019}' | '\u{2032}' => shown.push('\''),
            '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{2033}' => shown.push('"'),
            '\u{2010}'..='\u{2015}' | '\u{2212}' => shown.push('-'),
            '→' => shown.push_str("->"),
            '←' => shown.push_str("<-"),
            '…' => shown.push_str("..."),
            '•' | '·' => shown.push('-'),
            '×' => shown.push('x'),
            '±' => shown.push_str("+/-"),
            '≈' => shown.push('~'),
            '≤' => shown.push_str("<="),
            '≥' => shown.push_str(">="),
            '°' => shown.push_str(" deg"),
            '²' => shown.push('2'),
            'ß' => shown.push_str("ss"),
            'é' | 'è' | 'ê' => shown.push('e'),
            'á' | 'à' | 'â' => shown.push('a'),
            _ => return Err(sign),
        }
    }
    Ok(shown)
}

impl Page {
    pub(super) fn write(&self, to: &mut Writer) {
        to.words("page", "title", &self.title);
        for (at, block) in self.blocks.iter().enumerate() {
            let section = format!("block {}", at + 1);
            let kind = match block {
                Block::Text { .. } => 0,
                Block::Numbers(_) => 1,
                Block::Chart(_) => 2,
                Block::Bars { .. } => 3,
                Block::Table { .. } => 4,
            };
            to.words(&section, "kind", KINDS[kind]);
            // Nothing is written of a title that is empty.
            match block {
                Block::Text { title, text } => {
                    to.words(&section, "title", title);
                    for (i, line) in text.split('\n').enumerate() {
                        to.words(&section, &format!("text_{}", i + 1), line);
                    }
                }
                Block::Numbers(numbers) => {
                    for (i, Number { value, label, detail, tone }) in numbers.iter().enumerate() {
                        let mut put = |name: &str, words: &str| to.words(&section, &format!("{name}_{}", i + 1), words);
                        put("value", value);
                        put("label", label);
                        put("detail", detail);
                        put("tone", Tone::NAMES[*tone as usize]);
                    }
                }
                Block::Chart(chart) => chart.write(to, &section),
                Block::Bars { title, rows } => {
                    to.words(&section, "title", title);
                    for (i, Bar { label, value, text, tone }) in rows.iter().enumerate() {
                        to.words(&section, &format!("label_{}", i + 1), label);
                        to.number(&section, &format!("value_{}", i + 1), *value);
                        to.words(&section, &format!("text_{}", i + 1), text);
                        to.words(&section, &format!("tone_{}", i + 1), Tone::NAMES[*tone as usize]);
                    }
                }
                Block::Table { title, columns, rows } => {
                    to.words(&section, "title", title);
                    to.number(&section, "columns", columns.len() as f64);
                    to.number(&section, "rows", rows.len() as f64);
                    for (i, column) in columns.iter().enumerate() {
                        to.words(&section, &format!("column_{}", i + 1), column);
                    }
                    for (i, row) in rows.iter().enumerate() {
                        for (j, cell) in row.iter().enumerate() {
                            to.words(&section, &format!("cell_{}_{}", i + 1, j + 1), cell);
                        }
                    }
                }
            }
        }
    }

    /// `None` without a page.
    pub(super) fn take(from: &mut Reader<'_>) -> Option<Page> {
        if !from.has_section("page") {
            return None;
        }
        let title = words(from, "page", "title", LONGEST_TITLE);
        let mut blocks = Vec::new();
        for number in 1..=MOST_BLOCKS {
            let section = format!("block {number}");
            if !from.has_section(&section) {
                break;
            }
            blocks.push(block(from, &section));
        }
        if blocks.is_empty() {
            from.refuse(from.line_of("page", "title"), String::from("the page has no [block 1]"));
        }
        Some(Page { title, blocks })
    }
}

impl Chart {
    fn write(&self, to: &mut Writer, section: &str) {
        let list = |numbers: &mut dyn Iterator<Item = f64>| numbers.map(|number| format!("{number}")).collect::<Vec<String>>().join(", ");
        to.words(section, "title", &self.title);
        to.number(section, "length", self.length);
        for (i, drive) in self.drives.iter().enumerate() {
            to.words(section, &format!("drive_{}", i + 1), &drive.name);
            to.words(section, &format!("tone_{}", i + 1), Tone::NAMES[drive.tone as usize]);
        }
        for (i, lane) in self.lanes.iter().enumerate() {
            to.words(section, &format!("lane_{}", i + 1), &lane.title);
            for curve in &lane.curves {
                let name = format!("{}_{}", i + 1, curve.drive + 1);
                to.words(section, &format!("reach_{name}"), &list(&mut [curve.from, curve.to].into_iter()));
                to.words(section, &format!("curve_{name}"), &list(&mut curve.values.iter().copied()));
            }
        }
        for (i, span) in self.spans.iter().enumerate() {
            to.words(section, &format!("corner_{}", i + 1), &span.name);
            to.words(section, &format!("from_to_{}", i + 1), &list(&mut [span.from, span.to].into_iter()));
        }
        for (i, mark) in self.marks.iter().enumerate() {
            to.words(section, &format!("mark_{}", i + 1), &mark.text);
            to.number(section, &format!("place_{}", i + 1), mark.place);
        }
    }

    fn take(from: &mut Reader<'_>, section: &str) -> Chart {
        let title = words_if(from, section, "title", LONGEST_TITLE);
        let length = number(from, section, "length", 1.0, FAR);
        let mut drives = Vec::new();
        for i in numbered(from, section, "drive", MOST_DRIVES) {
            drives.push(Drive { name: words(from, section, &format!("drive_{i}"), LONGEST_LABEL), tone: tone(from, section, i) });
        }
        let mut lanes = Vec::new();
        for i in numbered(from, section, "lane", MOST_LANES) {
            let title = words(from, section, &format!("lane_{i}"), LONGEST_LABEL);
            let mut curves = Vec::new();
            for drive in 0..drives.len() {
                let name = format!("curve_{i}_{}", drive + 1);
                if from.line_of(section, &name) == 0 {
                    continue;
                }
                let values = numbers(from, section, &name, -LARGE, LARGE);
                if values.len() < 2 || values.len() > MOST_VALUES {
                    refuse(from, section, &name, &format!("needs 2 to {MOST_VALUES} numbers, found {}", values.len()));
                }
                let (begin, end) = pair(from, section, &format!("reach_{i}_{}", drive + 1));
                curves.push(Curve { drive, from: begin, to: end, values });
            }
            if curves.is_empty() {
                refuse(from, section, &format!("lane_{i}"), "has no curve");
            }
            lanes.push(Lane { title, curves });
        }
        if lanes.is_empty() {
            refuse(from, section, "kind", "is chart, but there is no `lane_1`");
        }
        let mut spans = Vec::new();
        for i in numbered(from, section, "corner", MOST_SPANS) {
            let name = words(from, section, &format!("corner_{i}"), LONGEST_LABEL);
            let (begin, end) = pair(from, section, &format!("from_to_{i}"));
            spans.push(Span { name, from: begin, to: end });
        }
        let mut marks = Vec::new();
        for i in numbered(from, section, "mark", MOST_MARKS) {
            let text = words(from, section, &format!("mark_{i}"), LONGEST_MARK);
            marks.push(Mark { text, place: number(from, section, &format!("place_{i}"), 0.0, FAR) });
        }
        Chart { title, length, drives, lanes, spans, marks }
    }
}

fn block(from: &mut Reader<'_>, section: &str) -> Block {
    match from.choice(section, "kind", &KINDS) {
        1 => {
            let mut numbers = Vec::new();
            for i in numbered(from, section, "value", MOST_NUMBERS) {
                numbers.push(Number {
                    value: words(from, section, &format!("value_{i}"), LONGEST_VALUE),
                    label: words(from, section, &format!("label_{i}"), LONGEST_LABEL),
                    detail: words_if(from, section, &format!("detail_{i}"), LONGEST_LABEL),
                    tone: tone(from, section, i),
                });
            }
            if numbers.is_empty() {
                refuse(from, section, "kind", "is numbers, but there is no `value_1`");
            }
            Block::Numbers(numbers)
        }
        2 => Block::Chart(Chart::take(from, section)),
        3 => {
            let title = words_if(from, section, "title", LONGEST_TITLE);
            let mut rows = Vec::new();
            for i in numbered(from, section, "label", MOST_ROWS) {
                rows.push(Bar {
                    label: words(from, section, &format!("label_{i}"), LONGEST_LABEL),
                    value: number(from, section, &format!("value_{i}"), -LARGE, LARGE),
                    text: words(from, section, &format!("text_{i}"), LONGEST_VALUE),
                    tone: tone(from, section, i),
                });
            }
            if rows.is_empty() {
                refuse(from, section, "kind", "is bars, but there is no `label_1`");
            }
            Block::Bars { title, rows }
        }
        4 => table(from, section),
        _ => {
            let title = words_if(from, section, "title", LONGEST_TITLE);
            let mut lines = Vec::new();
            for i in numbered(from, section, "text", MOST_LINES) {
                lines.push(words(from, section, &format!("text_{i}"), LONGEST_TEXT));
            }
            let text = lines.join("\n");
            let count = text.chars().count();
            if lines.is_empty() {
                refuse(from, section, "kind", "is text, but there is no `text_1`");
            } else if count > LONGEST_TEXT {
                refuse(from, section, &format!("text_{}", lines.len()), &format!("makes {count} characters together, and {LONGEST_TEXT} have room"));
            }
            Block::Text { title, text }
        }
    }
}

fn table(from: &mut Reader<'_>, section: &str) -> Block {
    let title = words_if(from, section, "title", LONGEST_TITLE);
    // A heading may be empty, such as that of the names on the left.
    let count = number(from, section, "columns", 1.0, MOST_COLUMNS as f64) as usize;
    let mut columns = Vec::new();
    for i in 1..=count.min(MOST_COLUMNS) {
        columns.push(words_if(from, section, &format!("column_{i}"), WIDEST_TABLE));
    }
    let count = number(from, section, "rows", 1.0, MOST_ROWS as f64) as usize;
    let mut rows = Vec::new();
    for i in 1..=count.min(MOST_ROWS) {
        let mut row = Vec::new();
        for j in 1..=columns.len() {
            row.push(words_if(from, section, &format!("cell_{i}_{j}"), WIDEST_TABLE));
        }
        rows.push(row);
    }
    let long = |text: &String| text.chars().count();
    let widest = |at: usize| rows.iter().map(|row| long(&row[at])).fold(long(&columns[at]), usize::max);
    let wide: usize = (0..columns.len()).map(widest).sum();
    if wide > WIDEST_TABLE {
        let why = format!("is a table whose longest cells of each column have {wide} characters together, and {WIDEST_TABLE} have room");
        refuse(from, section, "kind", &why);
    }
    Block::Table { title, columns, rows }
}

/// Of `NAME_1`, `NAME_2` and so on, those that there are without a gap. What comes after one stays unknown, which refuses it.
fn numbered(from: &Reader<'_>, section: &str, name: &str, most: usize) -> std::ops::RangeInclusive<usize> {
    let count = (1..=most).take_while(|i| from.line_of(section, &format!("{name}_{i}")) > 0).count();
    1..=count
}

/// The agent hears which block it is.
fn refuse(from: &mut Reader<'_>, section: &str, name: &str, why: &str) {
    from.refuse(from.line_of(section, name), format!("in [{section}], `{name}` {why}"));
}

fn words(from: &mut Reader<'_>, section: &str, name: &str, most: usize) -> String {
    let words = from.words(section, name);
    let words = match shown(&words) {
        Ok(shown) => shown,
        Err(sign) => {
            refuse(from, section, name, &format!("has the sign {sign:?}, which the game's letters lack"));
            words
        }
    };
    let count = words.chars().count();
    if count > most {
        refuse(from, section, name, &format!("has {count} characters, and {most} have room"));
    }
    words
}

/// Empty without the field.
fn words_if(from: &mut Reader<'_>, section: &str, name: &str, most: usize) -> String {
    if from.line_of(section, name) == 0 { String::new() } else { words(from, section, name, most) }
}

fn number(from: &mut Reader<'_>, section: &str, name: &str, least: f64, most: f64) -> f64 {
    let number = from.number(section, name);
    if !(number >= least && number <= most) {
        refuse(from, section, name, &format!("has to be from {least} to {most}, and not {number}"));
    }
    number
}

fn numbers(from: &mut Reader<'_>, section: &str, name: &str, least: f64, most: f64) -> Vec<f64> {
    let numbers = from.list(section, name);
    if let Some(number) = numbers.iter().find(|number| !(**number >= least && **number <= most)) {
        refuse(from, section, name, &format!("has the number {number}, and may have those from {least} to {most}"));
    }
    numbers
}

/// Where something begins and ends.
fn pair(from: &mut Reader<'_>, section: &str, name: &str) -> (f64, f64) {
    match numbers(from, section, name, -FAR, FAR)[..] {
        [begin, end] if begin <= end => (begin, end),
        _ => {
            refuse(from, section, name, "needs where it begins and where it ends");
            (0.0, 0.0)
        }
    }
}

fn tone(from: &mut Reader<'_>, section: &str, number: usize) -> Tone {
    Tone::ALL[from.choice(section, &format!("tone_{number}"), &Tone::NAMES).min(4)]
}
