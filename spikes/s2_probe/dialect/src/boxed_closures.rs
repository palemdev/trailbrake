//! A list of callbacks, and a function that returns a closure.
fn scaled(by: f64) -> impl Fn(f64) -> f64 {
    move |x| x * by
}
struct Events<'a> {
    handlers: Vec<Box<dyn FnMut(u32) + 'a>>,
}
fn main() {
    let mut log = Vec::new();
    let mut count = 0;
    {
        let mut events = Events { handlers: Vec::new() };
        events.handlers.push(Box::new(|e| log.push(e)));
        events.handlers.push(Box::new(|e| count += e));
        for e in 1..4 {
            for handler in events.handlers.iter_mut() {
                handler(e);
            }
        }
    }
    let curves: [fn(f64) -> f64; 2] = [f64::sqrt, f64::abs];
    println!("{log:?} {count} {} {}", scaled(3.0)(2.0), curves[0](16.0) + curves[1](-1.0));
}
