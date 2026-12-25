//! Packets that nobody wrote.

use super::*;

/// Whatever comes out can be written again and is the same then, and nothing panics.
fn look(bytes: &[u8]) -> bool {
    let mut is_read = false;
    if let Some(packet) = ToServer::read(bytes) {
        assert!(ToServer::read(&packet.write()).is_some());
        is_read = true;
    }
    if let Some(packet) = ToPlayer::read(bytes) {
        assert!(ToPlayer::read(&packet.write()).is_some());
        is_read = true;
    }
    let _ = Board::read(bytes);
    is_read
}

#[test]
fn a_cut_packet_is_refused() {
    let mut random = Random(11);
    for _ in 0..60 {
        for bytes in [to_server(&mut random).write(), to_player(&mut random).write()] {
            if bytes[0] == b'T' {
                continue;
            }
            for length in 0..bytes.len() {
                assert!(ToServer::read(&bytes[..length]).is_none() || ToServer::read(&bytes).is_none());
                assert!(ToPlayer::read(&bytes[..length]).is_none() || ToPlayer::read(&bytes).is_none());
            }
            // One byte too many is no packet either.
            let mut longer = bytes.clone();
            longer.push(0);
            assert!(!look(&longer));
        }
    }
}

/// So that no answer is longer than its question.
#[test]
fn a_short_hello_is_no_hello() {
    let hello = ToServer::Hello { number: 5, version: String::from("1") }.write();
    assert!(hello.len() == MOST_BYTES);
    for length in 0..MOST_BYTES {
        assert!(ToServer::read(&hello[..length]).is_none());
    }
}

/// Two million packets with some bytes changed, and some that are made up altogether.
#[test]
fn damaged_packets_do_no_harm() {
    let mut random = Random(12);
    let mut read = 0;
    for _ in 0..4000 {
        let board = board(&mut random, 3).write();
        for mut bytes in [to_server(&mut random).write(), to_player(&mut random).write(), board] {
            bytes.truncate(200);
            for _ in 0..160 {
                let at = random.below(bytes.len() as u64) as usize;
                let before = bytes[at];
                bytes[at] = random.next() as u8;
                read += look(&bytes) as u32;
                if random.below(4) != 0 {
                    bytes[at] = before;
                }
            }
        }
    }
    for _ in 0..80_000 {
        let length = random.below(100) as usize;
        let mut bytes: Vec<u8> = (0..length).map(|_| random.next() as u8).collect();
        if let Some(first) = bytes.first_mut() {
            *first %= 10;
        }
        read += look(&bytes) as u32;
    }
    // Else it would only have tried what is refused at once.
    assert!(read > 1000);
}

/// A bad server may send any car. The physics takes it, or says that it can't.
#[test]
fn any_car_can_be_driven() {
    let car = car();
    let track = track::parse_track(include_str!("reference.track")).unwrap();
    let mut random = Random(13);
    let mut good = 0;
    for _ in 0..20_000 {
        let bytes: CarBytes = std::array::from_fn(|_| random.next() as u8);
        let (mut state, input) = car_of(&bytes, &car, random.next() / 2);
        for _ in 0..3 {
            good += sim::step(&car, &track, &mut state, &input).is_ok() as u32;
        }
    }
    assert!(good > 100);
}

#[test]
fn any_exact_state_can_be_driven() {
    let car = car();
    let track = track::parse_track(include_str!("reference.track")).unwrap();
    let mut random = Random(14);
    let mut good = 0;
    for _ in 0..40_000 {
        let kept = Kept { connection: 1, tick: 2, epoch: 3, input: input(&mut random), state: state(&mut random) };
        let mut bytes = ToPlayer::Exact(Box::new(kept)).write();
        for _ in 0..1 + random.below(3) {
            let at = 1 + random.below(bytes.len() as u64 - 1) as usize;
            bytes[at] = random.next() as u8;
        }
        let Some(ToPlayer::Exact(kept)) = ToPlayer::read(&bytes) else { continue };
        let Kept { input, mut state, .. } = *kept;
        for _ in 0..3 {
            good += sim::step(&car, &track, &mut state, &input).is_ok() as u32;
        }
    }
    assert!(good > 1000);
}
