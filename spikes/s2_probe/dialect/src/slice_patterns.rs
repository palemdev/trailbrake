//! A command line and a record, taken apart by patterns.
fn describe(words: &[&str]) -> String {
    match words {
        [] => "nothing".to_string(),
        ["drive", car] => format!("drive {car}"),
        ["csv", file, rest @ ..] => format!("csv {file} and {} more", rest.len()),
        [only] => format!("one: {only}"),
        [first, .., last] => format!("{first} to {last}"),
    }
}
fn span(points: &[(f64, f64)]) -> Option<f64> {
    if let [(from, _), .., (to, _)] = points { Some(to - from) } else { None }
}
fn main() {
    let [a, b, ..] = [1, 2, 3, 4];
    println!("{} | {} | {} | {}", describe(&["drive", "roadster"]), describe(&["csv", "a", "b"]), describe(&["x", "y", "z"]), describe(&[]));
    println!("{:?} {a} {b}", span(&[(1.0, 0.0), (2.0, 0.0), (4.5, 0.0)]));
}
