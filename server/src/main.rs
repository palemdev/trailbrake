//! The Trailbrake server: one program without a window, which lets up to twelve people drive together.
//!
//! What it does with the packets is in `net/host`. Here are only the files, the port, the clock and the log.

mod address;
mod announce;
mod check;
mod files;
mod list;
mod log;
mod probe;
mod serve;
mod settings;

use std::process::ExitCode;

use log::say;

const USAGE: &str = "usage: trailbrake-server [OPTION]...
  --port NUMBER      another UDP port than server.txt says
  --settings FILE    another file than server.txt beside the program
  --content FOLDER   another folder than content beside the program
  --check            reads everything, says whether this computer drives right and is quick enough, and ends
  --probe ADDRESS    asks a running server for its version and its number of players, and ends

To keep a list of servers for the game's page Multiplayer, in place of running one:
  --keep-list FILE   asks the servers, and writes the list into this file. --port is where others announce themselves, and is
                     47799 if it's left out
  --official ADDRESS one that runs on this computer, as players join it; may be given more than once
  --refuse IP        never lists servers from there, or from the same /48 if it is IPv6; may be given more than once
  --near             also lists servers of this network, for tests";

#[derive(Default)]
struct Wishes {
    port: Option<u16>,
    settings: Option<String>,
    content: Option<String>,
    is_check: bool,
    probe: Option<String>,
    list: list::Wish,
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let wishes = match wishes(words.get(1..).unwrap_or(&[])) {
        Ok(Some(wishes)) => wishes,
        Ok(None) => {
            say(USAGE);
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let folder = files::folder_of(words.first().map_or("", |word| word.as_str()));
    match start(&wishes, &folder) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("trailbrake-server: {message}");
            ExitCode::FAILURE
        }
    }
}

/// `None` if somebody asks for help.
fn wishes(words: &[String]) -> Result<Option<Wishes>, String> {
    let mut wishes = Wishes::default();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        let mut value = || words.next().cloned().ok_or(format!("{word} needs something after it"));
        match word.as_str() {
            "--help" | "-h" => return Ok(None),
            "--check" => wishes.is_check = true,
            "--port" => {
                let text = value()?;
                match text.parse::<u16>() {
                    Ok(port) if port > 0 => wishes.port = Some(port),
                    _ => return Err(format!("a port is a number from 1 to 65535, and not \"{text}\"")),
                }
            }
            "--settings" => wishes.settings = Some(value()?),
            "--content" => wishes.content = Some(value()?),
            "--probe" => wishes.probe = Some(value()?),
            "--keep-list" => wishes.list.file = value()?,
            "--official" => wishes.list.officials.push(value()?),
            "--refuse" => {
                let text = value()?;
                wishes.list.refused.push(text.parse().map_err(|_| format!("--refuse needs an IP address without a port, and not \"{text}\""))?);
            },
            "--near" => wishes.list.is_near = true,
            _ => return Err(format!("\"{word}\" isn't known")),
        }
    }
    if wishes.list.file.is_empty() && wishes.list != list::Wish::default() {
        return Err(String::from("--official, --refuse and --near need --keep-list"));
    }
    Ok(Some(wishes))
}

fn start(wishes: &Wishes, folder: &str) -> Result<(), String> {
    if let Some(address) = &wishes.probe {
        return probe::probe(address);
    }
    if !wishes.list.file.is_empty() {
        return list::keep(wishes.list.clone(), wishes.port.unwrap_or(settings::LIST_PORT));
    }
    let settings = files::read_settings(folder, wishes.settings.as_deref())?;
    let content = wishes.content.clone().unwrap_or(files::beside(folder, "content"));
    let world = files::read_world(folder, &content, &settings.car, &settings.track, &settings.host)?;
    if wishes.is_check {
        return check::check(&world, &settings.host);
    }
    let port = wishes.port.unwrap_or(settings.port);
    serve::serve(settings.host, world, port, settings.list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(line: &str) -> Result<Option<Wishes>, String> {
        let words: Vec<String> = line.split_whitespace().map(String::from).collect();
        wishes(&words)
    }

    #[test]
    fn options_are_understood() {
        let found = of("--port 5000 --check --content a/b --settings c.txt").unwrap().unwrap();
        assert_eq!((found.port, found.is_check), (Some(5000), true));
        assert_eq!((found.content.as_deref(), found.settings.as_deref()), (Some("a/b"), Some("c.txt")));
        assert_eq!(of("--probe a.b:7").unwrap().unwrap().probe.as_deref(), Some("a.b:7"));
        let list = of("--keep-list a/b --official c:1 --official c:2 --refuse 1.2.3.4").unwrap().unwrap().list;
        assert_eq!((list.file.as_str(), list.officials.len(), list.refused.len(), list.is_near), ("a/b", 2, 1, false));
        assert!(of("--port 5000 --help").unwrap().is_none());
    }

    #[test]
    fn other_options_are_refused() {
        for line in ["--port", "--port 0", "--port 65536", "--port x", "--join a", "check", "--probe", "--keep-list", "--official a:1", "--near"] {
            assert!(of(line).is_err(), "{line}");
        }
    }
}
