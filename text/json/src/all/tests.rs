use super::*;

const WHOLE: &str = r#" {"a": [1, -2.5e3, 0, true, false, null], "ä\n\u00e9\ud83d\ude00": {"": "\"\\\/"}, "a": {}} "#;

#[test]
fn what_is_written_is_read_again() {
    let value = read(WHOLE).unwrap();
    let Json::Object(fields) = &value else { panic!("{value:?}") };
    let numbers = [Json::Number(1.0), Json::Number(-2500.0), Json::Number(0.0), Json::Bool(true), Json::Bool(false), Json::Null];
    assert_eq!(fields[0].1.list().unwrap(), &numbers[..]);
    assert_eq!(fields[1].0, "ä\né😀");
    assert_eq!(fields[1].1.get(""), Some(&Json::of("\"\\/")));
    // The last one of a name counts.
    assert_eq!(value.get("a"), Some(&Json::Object(Vec::new())));
    assert_eq!(read(&value.text()).unwrap(), value);
    let odd = Json::of("line\r\n\u{0}\u{7f}\u{85}\u{2028} end");
    assert_eq!(read(&odd.text()).unwrap(), odd);
    assert_eq!(odd.text().lines().count(), 1);
    assert_eq!(Json::List(vec![Json::Number(f64::NAN), Json::Number(51.44)]).text(), "[null,51.44]");
}

/// Of every damaged text either an error or a value comes out, and never a panic.
#[test]
fn damaged_texts_are_no_harm() {
    for end in 0..WHOLE.trim_end().len() {
        if WHOLE.is_char_boundary(end) {
            assert!(read(&WHOLE[..end]).is_err(), "{end}");
        }
    }
    let bytes = WHOLE.as_bytes();
    for at in 0..bytes.len() {
        for sign in b"\0\"\\u0}],:-e. x" {
            let mut damaged = bytes.to_vec();
            damaged[at] = *sign;
            if let Ok(text) = String::from_utf8(damaged) {
                if let Ok(value) = read(&text) {
                    assert_eq!(read(&value.text()), Ok(value));
                }
            }
        }
    }
}

#[test]
fn what_is_no_json_is_refused() {
    for wrong in ["", " ", "nul", "nulll", "01", "-", "1.", "1e", "+1", ".5", "1e999", "NaN", "'a'", "[1,]", "[1 2]", "{a:1}", "{\"a\" 1}", "{\"a\":1,}",
        "\"\t\"", "\"\\x\"", "\"\\u12g4\"", "1 2", "[", "\"\\"] {
        assert!(read(wrong).is_err(), "{wrong}");
    }
    // Half of a pair, alone and before another sign.
    assert_eq!(read(r#""\ud83d""#), Ok(Json::of("\u{FFFD}")));
    assert_eq!(read(r#""\ud83d\u0041""#), Ok(Json::of("\u{FFFD}A")));
    assert_eq!(read(r#""\ude00!""#), Ok(Json::of("\u{FFFD}!")));
}

#[test]
fn too_much_is_refused() {
    let nested = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    assert!(read(&nested(DEEPEST)).is_ok());
    assert!(read(&nested(DEEPEST + 1)).is_err());
    assert!(read(&"[".repeat(MOST_BYTES)).is_err());
    let words = |bytes: usize| format!("\"{}\"", "a".repeat(bytes - 2));
    assert!(read(&words(MOST_BYTES)).is_ok());
    assert!(read(&words(MOST_BYTES + 1)).is_err());
}
