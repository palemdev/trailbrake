//! From a text to a `Json`.

use super::Json;

/// No message is larger.
pub const MOST_BYTES: usize = 1_048_576;
/// Lists and objects in each other.
pub const DEEPEST: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsonError {
    /// In bytes from the beginning.
    pub at: usize,
    pub message: &'static str,
}

/// The whole text has to be one value.
pub fn read(text: &str) -> Result<Json, JsonError> {
    let mut from = From { text, at: 0 };
    if text.len() > MOST_BYTES {
        return from.wrong("the message is larger than 1 MB");
    }
    let value = from.value(0)?;
    from.skip_spaces();
    if from.at < text.len() {
        return from.wrong("there is something after the end");
    }
    Ok(value)
}

struct From<'t> {
    text: &'t str,
    /// Always at the beginning of a character.
    at: usize,
}

impl From<'_> {
    fn wrong<T>(&self, message: &'static str) -> Result<T, JsonError> {
        Err(JsonError { at: self.at, message })
    }

    fn next(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn skip_spaces(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.next() {
            self.at += 1;
        }
    }

    /// Goes past `sign`, one byte, if it is next.
    fn takes(&mut self, sign: u8) -> bool {
        let is_next = self.next() == Some(sign);
        if is_next {
            self.at += 1;
        }
        is_next
    }

    fn value(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.skip_spaces();
        match self.next() {
            Some(b'{' | b'[') if depth >= DEEPEST => self.wrong("this is nested too deeply"),
            Some(b'{') => self.object(depth),
            Some(b'[') => self.list(depth),
            Some(b'"') => Ok(Json::Text(self.words()?)),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b't') => self.name("true", Json::Bool(true)),
            Some(b'f') => self.name("false", Json::Bool(false)),
            Some(b'n') => self.name("null", Json::Null),
            Some(_) => self.wrong("a value was expected here"),
            None => self.wrong("the text ends too early"),
        }
    }

    fn name(&mut self, name: &str, value: Json) -> Result<Json, JsonError> {
        if !self.text.as_bytes()[self.at..].starts_with(name.as_bytes()) {
            return self.wrong("a value was expected here");
        }
        self.at += name.len();
        Ok(value)
    }

    fn list(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.at += 1;
        let mut items = Vec::new();
        self.skip_spaces();
        if self.takes(b']') {
            return Ok(Json::List(items));
        }
        loop {
            items.push(self.value(depth + 1)?);
            self.skip_spaces();
            if self.takes(b']') {
                return Ok(Json::List(items));
            }
            if !self.takes(b',') {
                return self.wrong("a comma or ] was expected here");
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.at += 1;
        let mut fields = Vec::new();
        self.skip_spaces();
        if self.takes(b'}') {
            return Ok(Json::Object(fields));
        }
        loop {
            self.skip_spaces();
            if self.next() != Some(b'"') {
                return self.wrong("a name in quotes was expected here");
            }
            let name = self.words()?;
            self.skip_spaces();
            if !self.takes(b':') {
                return self.wrong("a colon was expected here");
            }
            fields.push((name, self.value(depth + 1)?));
            self.skip_spaces();
            if self.takes(b'}') {
                return Ok(Json::Object(fields));
            }
            if !self.takes(b',') {
                return self.wrong("a comma or } was expected here");
            }
        }
    }

    fn digits(&mut self) -> Result<(), JsonError> {
        let from = self.at;
        while let Some(b'0'..=b'9') = self.next() {
            self.at += 1;
        }
        if self.at == from { self.wrong("a digit was expected here") } else { Ok(()) }
    }

    fn number(&mut self) -> Result<Json, JsonError> {
        let from = self.at;
        self.takes(b'-');
        if self.takes(b'0') {
            if let Some(b'0'..=b'9') = self.next() {
                return self.wrong("a number can't begin with 0");
            }
        } else {
            self.digits()?;
        }
        if self.takes(b'.') {
            self.digits()?;
        }
        if self.takes(b'e') || self.takes(b'E') {
            if !self.takes(b'+') {
                self.takes(b'-');
            }
            self.digits()?;
        }
        match self.text[from..self.at].parse::<f64>() {
            Ok(number) if number.is_finite() => Ok(Json::Number(number)),
            _ => self.wrong("this number is too large"),
        }
    }

    fn words(&mut self) -> Result<String, JsonError> {
        self.at += 1;
        let mut words = String::new();
        loop {
            let from = self.at;
            while let Some(byte) = self.next() {
                if byte == b'"' || byte == b'\\' || byte < 0x20 {
                    break;
                }
                self.at += 1;
            }
            words.push_str(&self.text[from..self.at]);
            if self.takes(b'"') {
                return Ok(words);
            }
            if !self.takes(b'\\') {
                return self.wrong(if self.next().is_some() { "a sign that has to be escaped" } else { "the text ends too early" });
            }
            let Some(sign) = self.next() else { return self.wrong("the text ends too early") };
            let plain = match sign {
                b'"' | b'\\' | b'/' => sign as char,
                b'n' => '\n',
                b't' => '\t',
                b'r' => '\r',
                b'b' => '\u{8}',
                b'f' => '\u{c}',
                b'u' => {
                    self.at += 1;
                    words.push(self.escaped()?);
                    continue;
                }
                _ => return self.wrong("there is no such escape"),
            };
            self.at += 1;
            words.push(plain);
        }
    }

    /// After `\u`. Half of a pair becomes the sign for what can't be read, since a text in UTF-8 can't hold it.
    fn escaped(&mut self) -> Result<char, JsonError> {
        let first = self.four()?;
        if (0xD800..0xDC00).contains(&first) && self.text.as_bytes()[self.at..].starts_with(b"\\u") {
            let back = self.at;
            self.at += 2;
            let second = self.four()?;
            if (0xDC00..0xE000).contains(&second) {
                let code = 0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00);
                return Ok(char::from_u32(code).unwrap_or('\u{FFFD}'));
            }
            // It stands for itself.
            self.at = back;
        }
        Ok(char::from_u32(first).unwrap_or('\u{FFFD}'))
    }

    fn four(&mut self) -> Result<u32, JsonError> {
        let mut code = 0;
        for _ in 0..4 {
            let digit = self.next().and_then(|sign| (sign as char).to_digit(16));
            let Some(digit) = digit else { return self.wrong("four digits from 0 to f were expected here") };
            code = code * 16 + digit;
            self.at += 1;
        }
        Ok(code)
    }
}
