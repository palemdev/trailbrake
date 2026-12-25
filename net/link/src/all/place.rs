//! The address of a server, as people write it.

/// A computer's name or address, and a port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub host: String,
    pub port: u16,
}

/// The longest name that there can be.
const MOST: usize = 253;

/// `host`, `host:port`, `1.2.3.4:port`, `[::1]:port`, or `::1` without a port, which is `usual` then.
pub fn place_of(text: &str, usual: u16) -> Result<Place, String> {
    let text = text.trim();
    let (host, port) = if let Some(rest) = text.strip_prefix('[') {
        let Some((host, after)) = rest.split_once(']') else { return Err(wrong(text)) };
        match after.strip_prefix(':') {
            Some(port) => (host, Some(port)),
            None if after.is_empty() => (host, None),
            None => return Err(wrong(text)),
        }
    } else {
        match text.split_once(':') {
            // Several colons are an IPv6 address without brackets.
            Some((_, after)) if after.contains(':') => (text, None),
            Some((host, port)) => (host, Some(port)),
            None => (text, None),
        }
    };
    let is_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '%');
    if host.is_empty() || host.len() > MOST || !host.chars().all(is_name) {
        return Err(wrong(text));
    }
    let port = match port {
        None => usual,
        Some(port) => match port.parse::<u16>() {
            Ok(port) if port > 0 => port,
            _ => return Err(format!("a port is a number from 1 to 65535, and not \"{port}\"")),
        },
    };
    Ok(Place { host: String::from(host), port })
}

fn wrong(text: &str) -> String {
    if text.is_empty() { String::from("the address is missing") } else { format!("\"{text}\" is no address of a server") }
}
