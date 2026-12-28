//! JSON, for the messages between the agent's program and the player's agent.
//!
//! `read` takes any text without panicking. It is strict, as RFC 8259 says, and refuses what is larger or deeper than any
//! message has to be. `Json::text` gives one line, whatever is in the strings.

mod parse;
#[cfg(test)]
mod tests;

pub use parse::{read, JsonError, DEEPEST, MOST_BYTES};

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// Whole numbers beyond 2^53 aren't exact.
    Number(f64),
    Text(String),
    List(Vec<Json>),
    /// In the order in which they were written.
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn of(words: &str) -> Json {
        Json::Text(String::from(words))
    }

    pub fn object(fields: Vec<(&str, Json)>) -> Json {
        Json::Object(fields.into_iter().map(|(name, value)| (String::from(name), value)).collect())
    }

    /// The field of an object. Of two with the same name the last one counts, as in most programs.
    pub fn get(&self, name: &str) -> Option<&Json> {
        match self {
            Json::Object(fields) => fields.iter().rev().find(|(other, _)| other == name).map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn words(&self) -> Option<&str> {
        match self {
            Json::Text(words) => Some(words),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Json::Number(number) => Some(*number),
            _ => None,
        }
    }

    pub fn bool(&self) -> Option<bool> {
        match self {
            Json::Bool(is_so) => Some(*is_so),
            _ => None,
        }
    }

    pub fn list(&self) -> Option<&[Json]> {
        match self {
            Json::List(items) => Some(items),
            _ => None,
        }
    }

    /// On one line.
    pub fn text(&self) -> String {
        let mut text = String::new();
        self.write(&mut text);
        text
    }

    fn write(&self, to: &mut String) {
        match self {
            Json::Null => to.push_str("null"),
            Json::Bool(is_so) => to.push_str(if *is_so { "true" } else { "false" }),
            // JSON has no other numbers.
            Json::Number(number) if !number.is_finite() => to.push_str("null"),
            Json::Number(number) => to.push_str(&format!("{number}")),
            Json::Text(words) => write_words(to, words),
            Json::List(items) => {
                to.push('[');
                for (at, item) in items.iter().enumerate() {
                    if at > 0 {
                        to.push(',');
                    }
                    item.write(to);
                }
                to.push(']');
            }
            Json::Object(fields) => {
                to.push('{');
                for (at, (name, value)) in fields.iter().enumerate() {
                    if at > 0 {
                        to.push(',');
                    }
                    write_words(to, name);
                    to.push(':');
                    value.write(to);
                }
                to.push('}');
            }
        }
    }
}

fn write_words(to: &mut String, words: &str) {
    to.push('"');
    for sign in words.chars() {
        match sign {
            '"' => to.push_str("\\\""),
            '\\' => to.push_str("\\\\"),
            '\n' => to.push_str("\\n"),
            // The last two end a line for some programs.
            sign if sign.is_control() || sign == '\u{2028}' || sign == '\u{2029}' => to.push_str(&format!("\\u{:04x}", sign as u32)),
            sign => to.push(sign),
        }
    }
    to.push('"');
}
