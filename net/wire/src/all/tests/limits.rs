//! Numbers at the end of what is allowed, and beyond it.

use codec::{Reader, Writer};

use super::super::input::{read_block, write_block};
use super::*;

const MOST_TICK: u64 = u64::MAX / 4;

/// One small packet with the lowest number that there is, which once ended the server.
#[test]
fn the_lowest_bend_is_refused() {
    let packet = "020100000000000000000000000000000010000000000000000000000000000001ffffffffffffffffff01";
    let bytes: Vec<u8> = (0..packet.len() / 2).map(|i| u8::from_str_radix(&packet[2 * i..2 * i + 2], 16).unwrap()).collect();
    assert!(ToServer::read(&bytes).is_none());
    for bend in [u64::MAX, u64::MAX - 1, 1 << 63] {
        let mut to = Writer::new();
        to.write_u8(0);
        [0, 0, 0].into_iter().for_each(|byte| to.write_u8(byte));
        to.write_u16(0);
        to.write_short_u64(1);
        to.write_short_u64(bend);
        let bytes = to.finish();
        assert!(read_block(&mut Reader::new(&bytes)).is_none());
    }
}

/// -32768 would be a little more than all the way.
#[test]
fn steering_ends_at_the_stop() {
    let block = [ControlInput { steering: -1.0, ..ControlInput::NONE }; BLOCK];
    let mut to = Writer::new();
    write_block(&mut to, &block);
    let mut bytes = to.finish();
    assert!(read_block(&mut Reader::new(&bytes)) == Some(block));
    let at = bytes.windows(2).position(|pair| pair == [0x01, 0x80]).unwrap();
    bytes[at] = 0;
    assert!(read_block(&mut Reader::new(&bytes)).is_none());
}

/// So that whoever adds to a tick can't get beyond the largest number.
#[test]
fn ticks_have_an_end() {
    let mut random = Random(21);
    for (tick, is_fine) in [(MOST_TICK, true), (MOST_TICK + 1, false), (u64::MAX, false)] {
        let mut blocks = [None; BLOCKS];
        blocks[0] = Some(block(&mut random));
        let inputs = Inputs { first: tick, blocks };
        let play =
            Play { connection: 1, epoch: 2, board: 3, wants_exact: false, is_ready: false, wish: Wish::None, inputs };
        assert!(ToServer::read(&ToServer::Play(play).write()).is_some() == is_fine);
        let news = News { tick, lap: Lap::None, ..news(&mut random, 2) };
        assert!(ToPlayer::read(&ToPlayer::News(news).write()).is_some() == is_fine);
    }
}

/// A lap can't have begun before the first tick.
#[test]
fn a_lap_is_no_longer_than_the_drive() {
    let mut random = Random(22);
    for (ticks, is_fine) in [(500, true), (501, false)] {
        let lap = Lap::Timed { ticks, sector: 0, is_valid: true };
        let news = News { tick: 500, lap, ..news(&mut random, 1) };
        assert!(ToPlayer::read(&ToPlayer::News(news).write()).is_some() == is_fine);
    }
}

#[test]
fn a_board_has_each_place_once_and_in_order() {
    let mut random = Random(23);
    let with = |places: [u8; 2], random: &mut Random| {
        let mut board = board(random, 2);
        (board.players[0].place, board.players[1].place) = (places[0], places[1]);
        Board::read(&board.write()).is_some()
    };
    assert!(with([3, 4], &mut random) && with([0, 11], &mut random));
    assert!(!with([4, 4], &mut random) && !with([4, 3], &mut random));
}

#[test]
fn a_setup_has_only_finite_numbers() {
    let mut random = Random(24);
    for (number, is_fine) in [(1e300, true), (f64::NAN, false), (f64::INFINITY, false), (f64::NEG_INFINITY, false)] {
        let mut setup = [None; 8];
        setup[5] = Some(number);
        let join = ToServer::Join { number: 1, proof: 2, old: 3, name: String::from("Anna"), role: Role::Driver { setup, livery: 0 } };
        assert!(ToServer::read(&join.write()).is_some() == is_fine);
        let mut board = board(&mut random, 1);
        board.players[0].setup = setup;
        assert!(Board::read(&board.write()).is_some() == is_fine);
    }
}

/// Neither a player nor a server is refused for it.
#[test]
fn an_unknown_livery_is_the_first_one() {
    let mut random = Random(27);
    for (livery, read) in [(0, 0), (LIVERIES - 1, LIVERIES - 1), (LIVERIES, 0), (255, 0)] {
        let role = Role::Driver { setup: [None; 8], livery };
        let join = ToServer::Join { number: 1, proof: 2, old: 3, name: String::from("Anna"), role }.write();
        let Some(ToServer::Join { role, .. }) = ToServer::read(&join) else { panic!("refused") };
        assert!(role == Role::Driver { setup: [None; 8], livery: read });
        let mut board = board(&mut random, 2);
        board.players[1].livery = livery;
        assert!(Board::read(&board.write()).unwrap().players[1].livery == read);
    }
}

/// What a caster sends for a code, and a server for a place.
#[test]
fn a_code_and_a_place_have_an_end() {
    let role = Role::Caster("x".repeat(MOST_CODE));
    let mut bytes = ToServer::Join { number: 1, proof: 2, old: 3, name: String::from("Anna"), role }.write();
    assert!(ToServer::read(&bytes).is_some());
    let at = bytes.windows(MOST_CODE).position(|part| part.iter().all(|byte| *byte == b'x')).unwrap();
    // Its length comes before it, the lowest byte first.
    assert!(bytes[at - 4] as usize == MOST_CODE);
    bytes[at - 4] += 1;
    bytes.insert(at, b'x');
    assert!(ToServer::read(&bytes).is_none());
    for (place, is_fine) in [(None, true), (Some(11), true), (Some(12), false), (Some(254), false)] {
        let accepted = ToPlayer::Accepted { number: 1, connection: 2, place, tick: 3 };
        assert!(ToPlayer::read(&accepted.write()).is_some() == is_fine);
    }
}

/// Each count and number at its end, and one beyond it.
#[test]
fn a_board_has_so_many_casters_and_sectors() {
    let mut random = Random(25);
    for (casters, is_fine) in [(MOST_CASTERS as u8, true), (MOST_CASTERS as u8 + 1, false), (255, false)] {
        let board = Board { casters, ..board(&mut random, 1) };
        assert!(Board::read(&board.write()).is_some() == is_fine);
    }
    for (ticks, is_fine) in [(u64::MAX / 64, true), (u64::MAX / 64 + 1, false), (u64::MAX, false)] {
        let mut board = board(&mut random, 1);
        board.players[0].best_sectors = Splits::of(&[ticks; 8]);
        assert!(Board::read(&board.write()).is_some() == is_fine);
    }
    // Nine sectors, which no writer writes. They are the last but for the count of laps.
    let mut one = board(&mut random, 1);
    let entry = &mut one.players[0];
    (entry.fate, entry.timed, entry.best_sectors) = (Fate::None, 0, Splits::of(&[7; 8]));
    let mut bytes = one.write();
    let at = bytes.len() - 10;
    assert!(bytes[at] == 8 && Board::read(&bytes).is_some());
    bytes[at] = 9;
    bytes.insert(at + 1, 7);
    assert!(Board::read(&bytes).is_none());
}

/// A contact with nobody, which a game would look for.
#[test]
fn a_contact_is_with_a_place() {
    let mut random = Random(28);
    for (other, is_fine) in [(MOST_PLAYERS as u8 - 1, true), (MOST_PLAYERS as u8, false), (255, false)] {
        let mut board = board(&mut random, 1);
        board.players[0].contact = Some(Contact { tick: 7, other, points: 4 });
        assert!(Board::read(&board.write()).is_some() == is_fine);
    }
}

/// Or else nobody would ever have it. Twelve with all values and eight sectors, on a server that has run for a year.
#[test]
fn the_longest_board_fits_into_its_parts() {
    let mut random = Random(26);
    let year = 365 * 24 * 3600 * 1000;
    let mut board = board(&mut random, MOST_PLAYERS);
    board.name = "n".repeat(MOST_TEXT);
    (board.ends, board.go_at, board.laps) = (Some(year), year, 1000);
    for entry in &mut board.players {
        entry.name = String::from("sixteen letters!");
        entry.setup = [Some(1.0); 8];
        (entry.setup_number, entry.timed) = (u32::MAX, u32::MAX);
        (entry.best, entry.last) = (Some(year), Some(LapTime { ticks: year, is_valid: true }));
        entry.drive = Drive::Timed { since: year, sector: 7, is_valid: true, is_whole: true };
        (entry.sectors, entry.last_sectors, entry.best_sectors) =
            (Splits::of(&[year; 8]), Splits::of(&[year; 8]), Splits::of(&[year; 8]));
        entry.fate = Fate::Finished { ticks: year, laps: 1000 };
        entry.ruling = Some(Ruling { tick: year, gained: u32::MAX });
        (entry.penalty, entry.points) = (u32::MAX, u32::MAX);
        entry.contact = Some(Contact { tick: year, other: 11, points: 255 });
    }
    let bytes = board.write();
    let parts = Parts::cut(&bytes);
    let mut found = Parts::new();
    let mut whole = None;
    for (i, part) in parts.iter().enumerate() {
        whole = found.add(1, i as u8, parts.len() as u8, part);
    }
    assert!(whole.is_some_and(|whole| Board::read(&whole) == Some(board)));
}

/// So that nobody can have the server send more than they do, with somebody else's address on it.
#[test]
fn no_answer_is_longer_than_its_question() {
    let unknown = ToPlayer::Unknown { connection: u64::MAX }.write();
    assert!(ToServer::Watch { connection: 0, board: 0 }.write().len() >= unknown.len());
    let refused = ToPlayer::Refused { number: u64::MAX, why: Refusal::TooManyCodes }.write();
    let accepted = ToPlayer::Accepted { number: u64::MAX, connection: u64::MAX, place: None, tick: u64::MAX }.write();
    for role in [Role::Driver { setup: [None; 8], livery: 0 }, Role::Caster(String::new())] {
        let join = ToServer::Join { number: 0, proof: 0, old: 0, name: String::new(), role }.write();
        assert!(join.len() >= refused.len() && join.len() >= accepted.len());
    }
}
