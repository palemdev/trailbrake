//! The pages of the menu: what is on one, what the player does with it, and how it looks.
//!
//! Everything here is plain data. A `Page` says what there is, `Menu` turns events into `Answer`s and knows which item
//! has the focus, and quads come out. Whoever owns the page makes a new one in each frame, from what is true then, and
//! acts on the answers. So a new page needs no change here.

mod drawing;
mod layout;
mod motion;
mod navigation;
mod page;
#[cfg(test)]
mod tests;

pub use motion::Entrance;
pub use navigation::{wheel_button_name, Device, Menu, Pointing, Press, WheelHints};
pub use page::*;
