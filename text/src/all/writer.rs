//! From fields to the text of a file.

use super::reader::{Unknown, UnknownLine};

/// Makes a file that `read` and `read_leniently` read back as it was given.
///
/// Sections stand in the order in which they come first. Names of sections and fields come from the program, so nothing
/// checks that they are fit for a file.
#[derive(Default)]
pub struct Writer {
    sections: Vec<Section>,
}

struct Section {
    name: String,
    fields: Vec<Field>,
}

struct Field {
    name: String,
    /// The rest of its line, and any rows below it.
    text: String,
}

impl Writer {
    pub fn new() -> Writer {
        Writer::default()
    }

    /// Nothing if it isn't finite, since no file can have such a number.
    pub fn number(&mut self, section: &str, name: &str, value: f64) {
        if value.is_finite() {
            self.put(section, name, format!("{value}"));
        }
    }

    /// `#` and what ends a line become spaces, and spaces around the words go, since a file can't have them. Nothing if no
    /// words are left.
    pub fn words(&mut self, section: &str, name: &str, words: &str) {
        let mut text = String::new();
        for letter in words.chars() {
            text.push(if letter == '#' || letter.is_control() { ' ' } else { letter });
        }
        let text = text.trim();
        if !text.is_empty() {
            self.put(section, name, String::from(text));
        }
    }

    /// Adds what the reader didn't know, after all that the program knows. A field that is there already stays.
    pub fn keep(&mut self, unknown: &[Unknown]) {
        for part in unknown {
            let place = self.place_of(&part.section);
            let fields = &mut self.sections[place].fields;
            let mut is_new = false;
            for line in &part.lines {
                match line {
                    UnknownLine::Field { name, value } => {
                        is_new = true;
                        for field in fields.iter() {
                            is_new = is_new && field.name != *name;
                        }
                        if is_new {
                            fields.push(Field { name: name.clone(), text: value.clone() });
                        }
                    }
                    // Rows belong to the field above them.
                    UnknownLine::Row(row) => {
                        if let Some(field) = fields.last_mut() {
                            if is_new {
                                field.text.push('\n');
                                field.text.push_str(row);
                            }
                        }
                    }
                }
            }
        }
    }

    /// The text of the file. Each line of `comment` stands above it.
    pub fn finish(self, comment: &str) -> String {
        let mut text = String::new();
        for line in comment.lines() {
            text.push_str(&format!("# {line}\n"));
        }
        for section in &self.sections {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&format!("[{}]\n", section.name));
            for field in &section.fields {
                text.push_str(&format!("{} = {}\n", field.name, field.text));
            }
        }
        text
    }

    /// The last value of a field counts.
    fn put(&mut self, section: &str, name: &str, text: String) {
        let place = self.place_of(section);
        let fields = &mut self.sections[place].fields;
        for field in fields.iter_mut() {
            if field.name == name {
                field.text = text;
                return;
            }
        }
        fields.push(Field { name: String::from(name), text });
    }

    /// Of a section, which is new if it has to be.
    fn place_of(&mut self, name: &str) -> usize {
        for i in 0..self.sections.len() {
            if self.sections[i].name == name {
                return i;
            }
        }
        self.sections.push(Section { name: String::from(name), fields: Vec::new() });
        self.sections.len() - 1
    }
}
