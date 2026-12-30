//! What the agent gives a tool. Each wrong argument is refused in words that help it to a right one.

use json::Json;

pub struct Arguments<'j> {
    json: &'j Json,
    /// Where it is, such as `start.`, for the words.
    within: String,
}

impl<'j> Arguments<'j> {
    /// `known` are all that there may be.
    pub fn new(json: &'j Json, within: &str, known: &[&str]) -> Result<Arguments<'j>, String> {
        let Json::Object(fields) = json else { return Err(format!("`{within}` has to be an object.")) };
        let within = if within.is_empty() { String::new() } else { format!("{within}.") };
        if let Some((name, _)) = fields.iter().find(|(name, _)| !known.contains(&name.as_str())) {
            let known = if known.is_empty() { String::from("nothing") } else { known.join(", ") };
            return Err(format!("There is no `{within}{name}`. It may have: {known}."));
        }
        Ok(Arguments { json, within })
    }

    /// An object of these, whose name is `name`.
    pub fn within(&self, name: &str, json: &'j Json, known: &[&str]) -> Result<Arguments<'j>, String> {
        Arguments::new(json, &format!("{}{name}", self.within), known)
    }

    /// `null` is as good as nothing.
    pub fn get(&self, name: &str) -> Option<&'j Json> {
        self.json.get(name).filter(|value| **value != Json::Null)
    }

    /// Its name with where it is, for the words.
    pub fn path(&self, name: &str) -> String {
        format!("{}{name}", self.within)
    }

    /// A list that has to be there, with 1 to `most` entries.
    pub fn list(&self, name: &str, most: usize) -> Result<&'j [Json], String> {
        let list = self.needed(name, self.get(name))?.list().ok_or(format!("`{}{name}` has to be a list.", self.within))?;
        if list.is_empty() || list.len() > most {
            return Err(format!("`{}{name}` has to have 1 to {most} entries, and not {}.", self.within, list.len()));
        }
        Ok(list)
    }

    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn words(&self, name: &str) -> Result<Option<String>, String> {
        let Some(value) = self.get(name) else { return Ok(None) };
        value.words().map(|words| Some(String::from(words))).ok_or(format!("`{}{name}` has to be a text.", self.within))
    }

    pub fn number(&self, name: &str, least: f64, most: f64) -> Result<Option<f64>, String> {
        let Some(value) = self.get(name) else { return Ok(None) };
        match value.number() {
            Some(number) if number >= least && number <= most => Ok(Some(number)),
            _ => Err(format!("`{}{name}` has to be a number from {least} to {most}, and not {}.", self.within, value.text())),
        }
    }

    pub fn whole(&self, name: &str, least: f64, most: f64) -> Result<Option<u32>, String> {
        match self.number(name, least, most)? {
            Some(number) if number.floor() != number => Err(format!("`{}{name}` has to be a whole number.", self.within)),
            number => Ok(number.map(|number| number as u32)),
        }
    }

    pub fn is_on(&self, name: &str) -> Result<Option<bool>, String> {
        let Some(value) = self.get(name) else { return Ok(None) };
        value.bool().map(Some).ok_or(format!("`{}{name}` has to be true or false.", self.within))
    }

    pub fn needed<T>(&self, name: &str, value: Option<T>) -> Result<T, String> {
        value.ok_or(format!("`{}{name}` is missing.", self.within))
    }
}
