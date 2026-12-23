//! What a file's fields mean.

use math::{Lut, Vec3};

use super::parse::{parse, Section, COLUMNS};
use super::TextError;

/// Reads a file. `take` asks the reader for all that the file may have, and makes something of it.
///
/// It fails if anything is malformed, repeated, missing or never asked for, and tells of the first such line. A field
/// that is missing has no line and comes last. It takes any text without panicking, if `take` does.
pub fn read<T>(text: &str, take: impl FnOnce(&mut Reader<'_>) -> T) -> Result<T, TextError> {
    let mut reader = Reader { sections: Vec::new(), error: None };
    parse(text, &mut reader);
    let result = take(&mut reader);
    reader.refuse_unknown();
    match reader.error {
        Some(error) => Err(error),
        None => Ok(result),
    }
}

/// Gives the values of a file by section and name.
///
/// No call fails. What can't be read is 0, no words or an empty list, and `read` refuses the file in the end. So the
/// code between has to take such values without panicking: it must not index a list that may be empty.
pub struct Reader<'a> {
    pub(super) sections: Vec<Section<'a>>,
    error: Option<TextError>,
}

/// One line of a table with columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row<const N: usize> {
    /// For `Reader::refuse`.
    pub line: usize,
    /// All finite, in the order of the columns.
    pub values: [f64; N],
}

#[derive(Clone, Copy)]
struct Value<'a> {
    line: usize,
    text: &'a str,
}

impl<'a> Reader<'a> {
    /// Adds a mistake that only the caller can see, such as a value out of its range. `line` is 0 if it isn't about one
    /// line. The first line in the file wins.
    pub fn refuse(&mut self, line: usize, message: String) {
        let is_first = match &self.error {
            Some(error) => line > 0 && (error.line == 0 || line < error.line),
            None => true,
        };
        if is_first {
            self.error = Some(TextError { line, message });
        }
    }

    /// For a section that a file may leave out.
    pub fn has_section(&self, section: &str) -> bool {
        self.place_of(section).is_some()
    }

    /// The line of a field for `refuse`, or 0 without it.
    pub fn line_of(&self, section: &str, name: &str) -> usize {
        let Some(place) = self.place_of(section) else { return 0 };
        for field in &self.sections[place].fields {
            if field.name == name {
                return field.line;
            }
        }
        0
    }

    /// A finite number.
    pub fn number(&mut self, section: &str, name: &str) -> f64 {
        match self.find(section, name) {
            Some(value) => self.number_in(value.line, name, value.text),
            None => 0.0,
        }
    }

    /// At least one number, separated by commas.
    pub fn list(&mut self, section: &str, name: &str) -> Vec<f64> {
        let mut numbers = Vec::new();
        if let Some(value) = self.find(section, name) {
            for part in value.text.split(',') {
                numbers.push(self.number_in(value.line, name, part));
            }
        }
        numbers
    }

    /// Three numbers.
    pub fn vector(&mut self, section: &str, name: &str) -> Vec3 {
        let numbers = self.list(section, name);
        if numbers.len() == 3 {
            return Vec3 { x: numbers[0], y: numbers[1], z: numbers[2] };
        }
        // An empty list was refused before.
        if !numbers.is_empty() {
            let line = self.line_of(section, name);
            self.refuse(line, format!("`{name}` needs 3 numbers, found {}", numbers.len()));
        }
        math::ZERO
    }

    /// Pairs `x : y`, separated by commas.
    pub fn table(&mut self, section: &str, name: &str) -> Lut {
        let Some(value) = self.find(section, name) else { return Lut::default() };
        let mut points = Vec::new();
        for part in value.text.split(',') {
            let Some((x, y)) = part.split_once(':') else {
                self.refuse(value.line, format!("`{name}` needs pairs `x : y`, found `{}`", part.trim()));
                return Lut::default();
            };
            points.push((self.number_in(value.line, name, x), self.number_in(value.line, name, y)));
        }
        match Lut::new(points) {
            Some(table) => table,
            None => {
                self.refuse(value.line, format!("the first numbers of `{name}` have to increase"));
                Lut::default()
            }
        }
    }

    /// Words, which may be a name for people. They can't have a `#`.
    pub fn words(&mut self, section: &str, name: &str) -> String {
        let Some(value) = self.find(section, name) else { return String::new() };
        if value.text.is_empty() {
            self.refuse(value.line, format!("`{name}` lacks its words"));
        }
        String::from(value.text)
    }

    /// One of a few names, by its place in `names`.
    pub fn choice(&mut self, section: &str, name: &str, names: &[&str]) -> usize {
        let Some(value) = self.find(section, name) else { return 0 };
        for i in 0..names.len() {
            if names[i] == value.text {
                return i;
            }
        }
        self.refuse(value.line, format!("`{name}` has to be one of {}, found `{}`", joined(names), value.text));
        0
    }

    /// The rows below the field `columns`, which has to be exactly `columns`. There may be none.
    pub fn rows<const N: usize>(&mut self, section: &str, columns: [&str; N]) -> Vec<Row<N>> {
        let mut rows = Vec::new();
        let Some(value) = self.find(section, COLUMNS) else { return rows };
        let mut count = 0;
        let mut is_same = true;
        for part in value.text.split(',') {
            is_same = is_same && count < N && columns[count] == part.trim();
            count += 1;
        }
        if !is_same || count != N {
            let expected = joined(&columns);
            self.refuse(value.line, format!("the columns of [{section}] have to be {expected}, found `{}`", value.text));
            return rows;
        }
        let Some(place) = self.place_of(section) else { return rows };
        for i in 0..self.sections[place].rows.len() {
            let line = self.sections[place].rows[i];
            let mut values = [0.0; N];
            let mut found = 0;
            for part in line.content.split(',') {
                if found < N {
                    values[found] = self.number_in(line.number, columns[found], part);
                }
                found += 1;
            }
            if found != N {
                self.refuse(line.number, format!("a row of [{section}] has {N} numbers, found {found}"));
            }
            rows.push(Row { line: line.number, values });
        }
        rows
    }

    fn place_of(&self, section: &str) -> Option<usize> {
        for i in 0..self.sections.len() {
            if self.sections[i].name == section {
                return Some(i);
            }
        }
        None
    }

    fn find(&mut self, section: &str, name: &str) -> Option<Value<'a>> {
        if let Some(place) = self.place_of(section) {
            let found = &mut self.sections[place];
            found.is_known = true;
            for field in &mut found.fields {
                if field.name == name {
                    field.is_known = true;
                    return Some(Value { line: field.line, text: field.value });
                }
            }
        }
        self.refuse(0, format!("[{section}] lacks `{name}`"));
        None
    }

    /// `parse` also takes `inf`, `nan` and numbers that are too large.
    fn number_in(&mut self, line: usize, name: &str, text: &str) -> f64 {
        let text = text.trim();
        if text.is_empty() {
            self.refuse(line, format!("`{name}` lacks a number"));
            return 0.0;
        }
        let number = text.parse::<f64>().unwrap_or(f64::NAN);
        if !number.is_finite() {
            self.refuse(line, format!("`{name}` needs a finite number, found `{text}`"));
            return 0.0;
        }
        number
    }

    fn refuse_unknown(&mut self) {
        for i in 0..self.sections.len() {
            let section = &self.sections[i];
            if !section.is_known {
                let message = format!("unknown section [{}]", section.name);
                self.refuse(section.line, message);
                continue;
            }
            let mut unknown = None;
            for field in &section.fields {
                if !field.is_known && unknown.is_none() {
                    unknown = Some((field.line, format!("unknown field `{}` in [{}]", field.name, section.name)));
                }
            }
            if let Some((line, message)) = unknown {
                self.refuse(line, message);
            }
        }
    }
}

fn joined(names: &[&str]) -> String {
    let mut all = String::new();
    for i in 0..names.len() {
        if i > 0 {
            all.push_str(", ");
        }
        all.push_str(names[i]);
    }
    all
}
