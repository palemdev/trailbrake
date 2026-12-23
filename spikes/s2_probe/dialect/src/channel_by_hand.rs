//! The same with a mutex, a queue and a condition variable.
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
struct Queue<T> {
    items: Mutex<(VecDeque<T>, bool)>,
    changed: Condvar,
}
impl<T> Queue<T> {
    fn send(&self, item: T) {
        self.items.lock().unwrap().0.push_back(item);
        self.changed.notify_one();
    }
    fn close(&self) {
        self.items.lock().unwrap().1 = true;
        self.changed.notify_all();
    }
    fn receive(&self) -> Option<T> {
        let mut held = self.items.lock().unwrap();
        loop {
            if let Some(item) = held.0.pop_front() {
                return Some(item);
            }
            if held.1 {
                return None;
            }
            held = self.changed.wait(held).unwrap();
        }
    }
}
fn main() {
    let queue = Arc::new(Queue { items: Mutex::new((VecDeque::new(), false)), changed: Condvar::new() });
    let its = queue.clone();
    let other = thread::spawn(move || {
        for i in 0..100u32 {
            its.send(i);
        }
        its.close();
    });
    let mut sum = 0;
    while let Some(item) = queue.receive() {
        sum += item;
    }
    other.join().unwrap();
    println!("{sum}");
}
