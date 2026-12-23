//! An error enum with `?`, `From`, `Display` and `Error`.
use std::fmt;
use std::num::ParseFloatError;
#[derive(Debug)]
enum LoadError {
    Io(std::io::Error),
    Number(ParseFloatError),
    Missing { key: String, line: usize },
}
impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Io(_) => write!(f, "can't read"),
            LoadError::Number(error) => write!(f, "bad number: {error}"),
            LoadError::Missing { key, line } => write!(f, "line {line}: no {key}"),
        }
    }
}
impl std::error::Error for LoadError {}
impl From<std::io::Error> for LoadError {
    fn from(error: std::io::Error) -> Self {
        LoadError::Io(error)
    }
}
impl From<ParseFloatError> for LoadError {
    fn from(error: ParseFloatError) -> Self {
        LoadError::Number(error)
    }
}
fn mass(text: &str) -> Result<f64, LoadError> {
    let (_, value) = text.split_once('=').ok_or(LoadError::Missing { key: "mass".into(), line: 1 })?;
    Ok(value.trim().parse::<f64>()?)
}
fn load(path: &str) -> Result<f64, LoadError> {
    let text = std::fs::read_to_string(path)?;
    mass(&text)
}
fn any(text: &str) -> Result<f64, Box<dyn std::error::Error>> {
    let value = mass(text)?;
    if value < 0.0 {
        return Err("negative".into());
    }
    Ok(value)
}
fn main() {
    println!("{:?}", mass("mass = 1050.5").ok());
    for error in [mass("mass"), mass("mass = x"), load("/nowhere/at/all")] {
        if let Err(error) = error {
            println!("{error}");
        }
    }
    if let Err(error) = any("mass = -1") {
        println!("{error}");
    }
}
