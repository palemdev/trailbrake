//! Tries out what the server and the game need of UDP: both kinds of addresses, sockets that don't wait, looking up a
//! name, and numbers that nobody can guess. It also measures a real connection.
//!
//!     udp answer PORT SECONDS         sends each packet back, but only to who proves its address
//!     udp ask ADDRESS:PORT SECONDS [FILE]
//!                                     sends as a player does, 62 times a second, and measures the way there and back.
//!                                     The file gets a line for each packet: its time in ms, or `lost`.
//!     udp test                        both on this computer, over IPv4 and IPv6
//!
//! An answer is never longer than its question, and nobody gets more than 200 a second.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hash, Hasher};
use std::io::ErrorKind;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::process::ExitCode;
use std::thread::sleep;
use std::time::{Duration, Instant};

const MAGIC: [u8; 4] = *b"TBu1";
const HELLO: u8 = 1;
const PROOF: u8 = 2;
const PING: u8 = 3;
const PONG: u8 = 4;
/// Kind, proof and number are in front of the filling.
const HEAD: usize = 4 + 1 + 8 + 8;
/// As long as a packet of the game may be.
const FULL: usize = 1200;
/// As long as the inputs of a player are.
const INPUTS: usize = 136;
const MOST_PLAYERS: usize = 64;
const MOST_A_SECOND: u32 = 200;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| words.get(i).and_then(|word| word.parse::<u64>().ok());
    let done = match (words.first().map(String::as_str), number(1), number(2)) {
        (Some("answer"), Some(port), Some(seconds)) if port <= 65535 => {
            Sockets::open(port as u16).map(|sockets| answer(&sockets, Duration::from_secs(seconds)))
        }
        (Some("ask"), _, Some(seconds)) => ask(&words[1], seconds, words.get(3)).map(|report| println!("{report}")),
        (Some("test"), _, _) => test(),
        _ => Err(String::from("usage: udp answer PORT SECONDS | ask ADDRESS:PORT SECONDS [FILE] | test")),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// One or two sockets on the same port, which together hear IPv4 and IPv6.
struct Sockets {
    list: Vec<UdpSocket>,
}

impl Sockets {
    /// Linux and macOS give an IPv6 socket the packets of IPv4 too, and Windows doesn't. Which it is shows by trying.
    fn open(port: u16) -> Result<Sockets, String> {
        let taken = |error: std::io::Error| format!("port {port} can't be used: {error}");
        let mut list = Vec::new();
        let mut port = port;
        if let Ok(six) = UdpSocket::bind(("::", port)) {
            port = six.local_addr().map_err(taken)?.port();
            list.push(six);
        }
        if list.first().is_none_or(|six| !hears_four(six, port)) {
            list.push(UdpSocket::bind(("0.0.0.0", port)).map_err(taken)?);
        }
        for socket in &list {
            socket.set_nonblocking(true).map_err(taken)?;
        }
        Ok(Sockets { list })
    }

    fn port(&self) -> u16 {
        self.list[0].local_addr().map_or(0, |address| address.port())
    }

    /// The next packet that is there, without waiting, and the socket that it came by.
    fn receive(&self, into: &mut [u8]) -> Option<(usize, usize, SocketAddr)> {
        for (i, socket) in self.list.iter().enumerate() {
            // Windows reports here that an earlier packet didn't arrive, and packets that are too long. Neither counts.
            for _ in 0..16 {
                match socket.recv_from(into) {
                    Ok((length, from)) => return Some((i, length, from)),
                    Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                    Err(_) => {}
                }
            }
        }
        None
    }
}

/// Whether a packet to 127.0.0.1 arrives here.
fn hears_four(socket: &UdpSocket, port: u16) -> bool {
    let Ok(other) = UdpSocket::bind(("127.0.0.1", 0)) else { return true };
    let secret = guess_free().to_le_bytes();
    let _ = socket.set_read_timeout(Some(Duration::from_millis(200)));
    if other.send_to(&secret, ("127.0.0.1", port)).is_err() {
        return false;
    }
    let mut bytes = [0; 64];
    // Others may be sending to this port already, so it looks at a few.
    (0..8).any(|_| matches!(socket.recv_from(&mut bytes), Ok((8, _)) if bytes[..8] == secret))
}

/// The library takes the keys of its hash maps from the system's random numbers.
fn guess_free() -> u64 {
    RandomState::new().build_hasher().finish()
}

/// Which counts as one player's place. An IPv6 home has a whole block of addresses.
fn home(address: &SocketAddr) -> IpAddr {
    match address.ip().to_canonical() {
        IpAddr::V6(six) => {
            let s = six.segments();
            IpAddr::from([s[0], s[1], s[2], s[3], 0, 0, 0, 0])
        }
        four => four,
    }
}

fn put(bytes: &mut [u8], kind: u8, proof: u64, number: u64) {
    bytes[..4].copy_from_slice(&MAGIC);
    bytes[4] = kind;
    bytes[5..13].copy_from_slice(&proof.to_le_bytes());
    bytes[13..21].copy_from_slice(&number.to_le_bytes());
}

fn take(bytes: &[u8]) -> Option<(u8, u64, u64)> {
    if bytes.len() < HEAD || bytes[..4] != MAGIC {
        return None;
    }
    let word = |from: usize| bytes[from..from + 8].iter().rev().fold(0, |word, byte| word << 8 | *byte as u64);
    Some((bytes[4], word(5), word(13)))
}

struct Player {
    address: SocketAddr,
    heard: Instant,
    second: u64,
    in_second: u32,
}

fn answer(sockets: &Sockets, time: Duration) {
    let secret = RandomState::new();
    // The proof holds for this half minute and the one after it.
    let proof_of = |address: &SocketAddr, half: u64| {
        let mut hasher = secret.build_hasher();
        (address, half).hash(&mut hasher);
        hasher.finish()
    };
    println!("answering on port {} for {} s, with {} sockets", sockets.port(), time.as_secs(), sockets.list.len());
    let start = Instant::now();
    let mut players: Vec<Player> = Vec::new();
    let (mut answered, mut refused, mut homes) = (0u64, 0u64, Vec::new());
    let mut bytes = [0; FULL + 1];
    while start.elapsed() < time {
        let Some((socket, length, from)) = sockets.receive(&mut bytes) else {
            sleep(Duration::from_millis(1));
            continue;
        };
        let now = Instant::now();
        let seconds = start.elapsed().as_secs();
        let half = seconds / 30;
        let answer = match take(&bytes[..length]) {
            Some((HELLO, _, number)) if length == FULL => {
                put(&mut bytes, PROOF, proof_of(&from, half), number);
                Some(HEAD)
            }
            Some((PING, proof, number)) if length <= FULL => {
                let i = players.iter().position(|player| player.address == from).or_else(|| {
                    let is_proved = proof == proof_of(&from, half) || (half > 0 && proof == proof_of(&from, half - 1));
                    players.retain(|player| now - player.heard < Duration::from_secs(10));
                    (is_proved && players.len() < MOST_PLAYERS).then(|| {
                        if !homes.contains(&home(&from)) && homes.len() < 1000 {
                            homes.push(home(&from));
                        }
                        players.push(Player { address: from, heard: now, second: seconds, in_second: 0 });
                        players.len() - 1
                    })
                });
                i.and_then(|i| {
                    let player = &mut players[i];
                    if player.second != seconds {
                        (player.second, player.in_second) = (seconds, 0);
                    }
                    player.heard = now;
                    player.in_second += 1;
                    put(&mut bytes, PONG, 0, number);
                    (player.in_second <= MOST_A_SECOND).then_some(length)
                })
            }
            _ => None,
        };
        match answer {
            Some(length) => {
                let _ = sockets.list[socket].send_to(&bytes[..length], from);
                answered += 1;
            }
            None => refused += 1,
        }
    }
    println!("answered {answered}, refused {refused}, from {} places", homes.len());
}

/// Every address of a name gets a hello, and the first that answers is taken. So it doesn't matter if only IPv4 works.
fn reach(name: &str) -> Result<(UdpSocket, SocketAddr, u64), String> {
    let found: Vec<SocketAddr> = name.to_socket_addrs().map_err(|error| format!("{name}: {error}"))?.collect();
    let mut tries = Vec::new();
    for address in &found {
        let own: (&str, u16) = if address.is_ipv6() { ("::", 0) } else { ("0.0.0.0", 0) };
        let Ok(socket) = UdpSocket::bind(own) else { continue };
        if socket.set_nonblocking(true).is_ok() {
            tries.push((socket, *address, guess_free()));
        }
    }
    let mut bytes = [0; FULL];
    for _ in 0..10 {
        for (socket, address, number) in &tries {
            put(&mut bytes, HELLO, 0, *number);
            let _ = socket.send_to(&bytes, address);
        }
        for _ in 0..500 {
            for i in 0..tries.len() {
                let (socket, address, number) = &tries[i];
                let Ok((length, from)) = socket.recv_from(&mut bytes) else { continue };
                if let Some((PROOF, proof, echoed)) = take(&bytes[..length]) {
                    if from == *address && echoed == *number {
                        let (socket, address, _) = tries.swap_remove(i);
                        return Ok((socket, address, proof));
                    }
                }
            }
            sleep(Duration::from_millis(1));
        }
    }
    Err(format!("{name}: no answer from any of its {} addresses", found.len()))
}

fn ask(name: &str, seconds: u64, file: Option<&String>) -> Result<String, String> {
    let (socket, address, proof) = reach(name)?;
    let start = Instant::now();
    let mut sent = Vec::new();
    let mut times: Vec<Option<f64>> = Vec::new();
    let mut bytes = [0; FULL];
    let mut out_of_order = 0;
    let mut newest = 0;
    while start.elapsed() < Duration::from_secs(seconds) + Duration::from_millis(500) {
        let count = sent.len();
        if start.elapsed() >= Duration::from_millis(16 * count as u64) && count as u64 * 16 < seconds * 1000 {
            // Every second one is as long as what the server will send.
            bytes.fill(0);
            put(&mut bytes, PING, proof, count as u64);
            let _ = socket.send_to(&bytes[..if count % 2 == 0 { INPUTS } else { FULL }], address);
            sent.push(Instant::now());
            times.push(None);
        }
        while let Ok((length, from)) = socket.recv_from(&mut bytes) {
            let Some((PONG, _, number)) = take(&bytes[..length]) else { continue };
            let number = number as usize;
            if from == address && number < times.len() && times[number].is_none() {
                times[number] = Some(sent[number].elapsed().as_secs_f64() * 1000.0);
                out_of_order += (number < newest) as usize;
                newest = newest.max(number);
            }
        }
        sleep(Duration::from_micros(200));
    }
    if let Some(file) = file {
        let line = |time: &Option<f64>| time.map_or(String::from("lost\n"), |time| format!("{time:.2}\n"));
        std::fs::write(file, times.iter().map(line).collect::<String>()).map_err(|error| format!("{file}: {error}"))?;
    }
    let side = |of: usize| -> String {
        let all: Vec<Option<f64>> = times.iter().skip(of).step_by(2).copied().collect();
        let mut back: Vec<f64> = all.iter().flatten().copied().collect();
        back.sort_by(f64::total_cmp);
        if back.is_empty() {
            return String::from("nothing came back");
        }
        let at = |share: f64| back[((back.len() - 1) as f64 * share) as usize];
        let lost = (all.len() - back.len()) as f64 / all.len() as f64 * 100.0;
        format!("{:.1} / {:.1} / {:.1} / {:.1} / {:.1} ms, {lost:.2}% lost", at(0.0), at(0.5), at(0.99), at(0.999), at(1.0))
    };
    let mut row = 0;
    let mut longest = 0;
    for time in &times {
        row = if time.is_none() { row + 1 } else { 0 };
        longest = longest.max(row);
    }
    if longest == times.len() {
        return Err(String::from("it said hello, and then nothing came back"));
    }
    let kind = if address.is_ipv6() { "IPv6" } else { "IPv4" };
    Ok(format!(
        "over {kind}, there and back, least / 50% / 99% / 99.9% / most:\n  {INPUTS} bytes: {}\n  {FULL} bytes: {}\n  \
         at most {longest} lost in a row, {out_of_order} out of order, {} sent",
        side(0),
        side(1),
        times.len()
    ))
}

fn test() -> Result<(), String> {
    let sockets = Sockets::open(0)?;
    let port = sockets.port();
    if UdpSocket::bind(("0.0.0.0", port)).is_ok() && sockets.list.len() == 2 {
        return Err(String::from("the port could be taken twice"));
    }
    let server = std::thread::spawn(move || answer(&sockets, Duration::from_secs(5)));
    for name in [format!("127.0.0.1:{port}"), format!("[::1]:{port}"), format!("localhost:{port}")] {
        println!("{name} {}", ask(&name, 1, None)?);
    }
    // One that never said hello gets no answer, and neither does a short hello.
    let stranger = UdpSocket::bind(("127.0.0.1", 0)).map_err(|error| error.to_string())?;
    let _ = stranger.set_read_timeout(Some(Duration::from_millis(200)));
    let mut bytes = [0; FULL];
    for (kind, length) in [(PING, FULL), (HELLO, FULL - 1), (HELLO, HEAD), (PING, 3), (9, FULL)] {
        put(&mut bytes, kind, 1, 0);
        let _ = stranger.send_to(&bytes[..length], ("127.0.0.1", port));
    }
    if stranger.recv_from(&mut bytes).is_ok() {
        return Err(String::from("a stranger got an answer"));
    }
    server.join().map_err(|_| String::from("the server ended in a panic"))?;
    println!("strangers got no answer");
    Ok(())
}
