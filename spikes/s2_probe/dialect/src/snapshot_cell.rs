//! A lock-free slot for the newest state, with `UnsafeCell`, as a triple buffer has.
use std::cell::UnsafeCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
struct Triple {
    slots: [UnsafeCell<[f64; 4]>; 3],
    middle: AtomicUsize,
}
unsafe impl Sync for Triple {}
impl Triple {
    /// `back` is the writer's own slot, and it gets another one.
    fn publish(&self, back: usize, value: [f64; 4]) -> usize {
        unsafe { *self.slots[back].get() = value };
        self.middle.swap(back, Ordering::AcqRel)
    }
    fn latest(&self, front: usize) -> (usize, [f64; 4]) {
        let slot = self.middle.swap(front, Ordering::AcqRel);
        (slot, unsafe { *self.slots[slot].get() })
    }
}
fn main() {
    let triple = Arc::new(Triple { slots: [const { UnsafeCell::new([0.0; 4]) }; 3], middle: AtomicUsize::new(1) });
    let back = triple.publish(0, [1.0, 2.0, 3.0, 4.0]);
    let (_, state) = triple.latest(2);
    println!("{back} {state:?}");
}
