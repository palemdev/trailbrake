//! From the text to sections, fields and rows. What a value means comes later.

use super::reader::Reader;

/// The field that names the columns, below which rows may stand.
pub(super) const COLUMNS: &str = "columns";

pub(super) struct Section<'a> {
    pub(super) line: usize,
    pub(super) name: &'a str,
    pub(super) fields: Vec<Field<'a>>,
    /// The rows below `columns`.
    pub(super) rows: Vec<Line<'a>>,
    /// The reader asked for it.
    pub(super) is_known: bool,
}

pub(super) struct Field<'a> {
    pub(super) line: usize,
    pub(super) name: &'a str,
    pub(super) value: &'a str,
    /// The reader asked for it.
    pub(super) is_known: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Line<'a> {
    pub(super) number: usize,
    pub(super) content: &'a str,
}

/// Goes on after a mistake, since the reader keeps the first one.
pub(super) fn parse<'a>(text: &'a str, reader: &mut Reader<'a>) {
    let mut number = 0;
    for whole in text.lines() {
        number += 1;
        let content = match whole.split_once('#') {
            Some((before, _)) => before.trim(),
            None => whole.trim(),
        };
        if content.is_empty() {
            continue;
        }
        let line = Line { number, content };
        if let Some(rest) = content.strip_prefix('[') {
            header(line, rest, reader);
        } else if let Some((name, value)) = content.split_once('=') {
            field(Field { line: number, name: name.trim(), value: value.trim(), is_known: false }, reader);
        } else {
            row(line, reader);
        }
    }
}

fn header<'a>(line: Line<'a>, rest: &'a str, reader: &mut Reader<'a>) {
    let Some(inside) = rest.strip_suffix(']') else {
        reader.refuse(line.number, format!("`{}` lacks its closing bracket", line.content));
        return;
    };
    let name = inside.trim();
    for i in 0..reader.sections.len() {
        if reader.sections[i].name == name {
            reader.refuse(line.number, format!("[{name}] repeats line {}", reader.sections[i].line));
            // Once is enough, or a file of nothing but the same section would take minutes.
            break;
        }
    }
    reader.sections.push(Section { line: line.number, name, fields: Vec::new(), rows: Vec::new(), is_known: false });
}

fn field<'a>(field: Field<'a>, reader: &mut Reader<'a>) {
    let name = field.name;
    if reader.sections.is_empty() {
        reader.refuse(field.line, format!("`{name}` comes before the first section"));
        return;
    }
    let last = reader.sections.len() - 1;
    let section = &mut reader.sections[last];
    let mut earlier = 0;
    for other in &section.fields {
        if other.name == name {
            earlier = other.line;
        }
    }
    if earlier > 0 {
        let message = format!("`{name}` in [{}] repeats line {earlier}", section.name);
        reader.refuse(field.line, message);
        return;
    }
    section.fields.push(field);
}

fn row<'a>(line: Line<'a>, reader: &mut Reader<'a>) {
    if !reader.sections.is_empty() {
        let last = reader.sections.len() - 1;
        let section = &mut reader.sections[last];
        // Only the last field may have rows, so that a line that lacks its `=` isn't taken for one.
        if let Some(field) = section.fields.last() {
            if field.name == COLUMNS {
                section.rows.push(line);
                return;
            }
        }
    }
    reader.refuse(line.number, format!("expected `name = value` or `[section]`, found `{}`", line.content));
}
