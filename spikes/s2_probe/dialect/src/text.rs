//! Reading a settings file.
fn main() {
    let text = "# car\nmass = 1050\nratios = 3.2, 2.1 ,1.5\n\nname = \"Räder\"";
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let numbers: Result<Vec<f64>, _> = value.split(',').map(|v| v.trim().parse::<f64>()).collect();
        println!("{number} {:?} {:?} {}", key.trim(), numbers.ok(), value.trim().trim_matches('"').chars().count());
    }
    let upper: String = "apex".chars().rev().map(|c| c.to_ascii_uppercase()).collect();
    println!("{upper} {:?} {}", "a,b,,c".split(',').collect::<Vec<_>>(), ["x", "y"].join("-"));
}
