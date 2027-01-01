//! What a page consists of, and what comes back from it.

use canvas::{Icon, Map};
use tb_types::Command;

/// Names an item within its page, for the focus and the answers. It has to stay the same from frame to frame.
pub type Id = u32;

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub title: String,
    /// Beside the title, small.
    pub subtitle: String,
    /// Below the title, such as what happened. Empty for nothing.
    pub text: String,
    /// Empty for a page without tabs.
    pub tabs: Vec<String>,
    /// Which of them is open.
    pub tab: usize,
    pub items: Vec<Item>,
    pub place: Place,
    /// How much of the picture behind the page is hidden, from 0 to 1.
    pub darkness: f64,
    /// Whether the page asks something, or opened without being asked for. It then takes no choice for a moment, so that
    /// nobody answers what they haven't read.
    pub is_sudden: bool,
    /// What Back does, for its hint. `None` if it does nothing.
    pub back: Option<String>,
    /// To read beside the page, at the lower right: a heading and facts. In a window without room for it, they come below
    /// the items.
    pub card: Vec<Item>,
    /// Whether the game's sign stands before the title.
    pub has_sign: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// On the left, beside the car.
    Side,
    /// The same with more room, for a table.
    Wide,
    Centre,
    /// At the bottom, for a page that shows something else.
    Bar,
    /// The same, but narrower and for more items: in a wide window, it fits between the gauges also if these are larger.
    Low,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: Id,
    pub label: String,
    /// A line for the item with the focus.
    pub help: String,
    /// What the second action does, for its hint, such as "Default".
    pub second: Option<String>,
    /// Why it can't be used now. It then stays visible and says so.
    pub why_not: Option<String>,
    pub weight: Weight,
    /// How a large button stands, such as a best lap, at its right. Empty for nothing.
    pub state: String,
    /// It is the player's among others, or what the player has picked, and stands out.
    pub is_own: bool,
    pub kind: Kind,
}

/// How much one wants an item. Between two weights, there is a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    /// For one button at most, which is news: beside the page at the upper right, with a glow. In a window without room for
    /// it, it is a large one in the list.
    Banner,
    /// Only for buttons.
    Large,
    Normal,
    /// What one seldom wants, for buttons too.
    Quiet,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Button,
    Switch(bool),
    /// One of several, by its number.
    Choice { options: Vec<String>, at: usize },
    Slider { value: f64, least: f64, most: f64, step: f64, unit: String },
    /// Something that the player writes, at most `most` characters of printable ASCII. `empty` stands there while it is
    /// empty, such as an example. If it is hidden, nobody can read it in the picture.
    Field { text: String, most: usize, empty: String, is_hidden: bool },
    /// A line of a table. Its label is the first column, and these are the others.
    Row(Vec<String>),
    /// The same, but each of these can have the focus and be chosen by itself, such as the keys of a control.
    Cells(Vec<String>),
    /// A large button with more to see: a map before the label, a line below it, and at the right icons with a word each.
    Tile { map: Option<Map>, about: String, marks: Vec<(Icon, String)> },
    /// A heading over the items that follow, with the headings of a table's other columns.
    Heading(Vec<String>),
    /// The label is all there is. It may take several lines.
    Text,
    /// Something to read, with a label on its left.
    Fact(String),
}

impl Item {
    pub fn new(id: Id, label: &str, kind: Kind) -> Item {
        Item { id, label: String::from(label), help: String::new(), second: None, why_not: None, weight: Weight::Normal, state: String::new(), is_own: false, kind }
    }

    pub fn button(id: Id, label: &str) -> Item {
        Item::new(id, label, Kind::Button)
    }

    pub fn heading(label: &str) -> Item {
        Item::new(0, label, Kind::Heading(Vec::new()))
    }

    pub fn text(text: &str) -> Item {
        Item::new(0, text, Kind::Text)
    }

    pub fn fact(label: &str, value: &str) -> Item {
        Item::new(0, label, Kind::Fact(String::from(value)))
    }

    pub fn with_help(self, help: &str) -> Item {
        Item { help: String::from(help), ..self }
    }

    /// Its state is what a press does, such as "Download".
    pub fn banner(self) -> Item {
        Item { weight: Weight::Banner, ..self }
    }

    pub fn large(self) -> Item {
        Item { weight: Weight::Large, ..self }
    }

    pub fn quiet(self) -> Item {
        Item { weight: Weight::Quiet, ..self }
    }

    pub fn with_state(self, state: &str) -> Item {
        Item { state: String::from(state), ..self }
    }

    pub fn own(self, is_own: bool) -> Item {
        Item { is_own, ..self }
    }

    /// Whether it can have the focus.
    pub fn is_selectable(&self) -> bool {
        !matches!(self.kind, Kind::Heading(_) | Kind::Text | Kind::Fact(_))
    }

    /// Whether left and right do something with it.
    pub(super) fn has_value(&self) -> bool {
        matches!(self.kind, Kind::Switch(_) | Kind::Choice { .. } | Kind::Slider { .. } | Kind::Cells(_))
    }
}

/// What the player wants of the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// A button or a row.
    Chosen(Id),
    /// One of the cells of an item, by its number.
    Cell(Id, usize),
    /// The second action.
    Second(Id),
    Switched(Id, bool),
    Picked(Id, usize),
    /// A slider's new value, while it still moves.
    Moved(Id, f64),
    /// What is in a field now.
    Typed(Id, String),
    /// The slider was let go.
    LetGo(Id),
    /// Another tab.
    Tab(usize),
    Back,
    /// Drive, or go on with what waits. The game sends this one, for the control that pauses.
    Go,
    /// One of the player's own controls that the page has no use for. The game sends this one too.
    Asked(Command),
}
