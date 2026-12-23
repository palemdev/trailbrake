//! `Rc`, `RefCell` and `Weak`, as a menu or a scene might use.
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
struct Node {
    name: String,
    hits: Cell<u32>,
    parent: RefCell<Weak<Node>>,
    children: RefCell<Vec<Rc<Node>>>,
}
fn node(name: &str) -> Rc<Node> {
    Rc::new(Node { name: name.to_string(), hits: Cell::new(0), parent: RefCell::new(Weak::new()), children: RefCell::new(Vec::new()) })
}
fn attach(parent: &Rc<Node>, child: Rc<Node>) {
    *child.parent.borrow_mut() = Rc::downgrade(parent);
    parent.children.borrow_mut().push(child);
}
fn main() {
    let root = node("root");
    attach(&root, node("hud"));
    let child = root.children.borrow()[0].clone();
    child.hits.set(child.hits.get() + 1);
    let parent = child.parent.borrow().upgrade().map(|p| p.name.clone());
    println!("{} {parent:?} {}", child.hits.get(), Rc::strong_count(&child));
}
