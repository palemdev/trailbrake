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
        let join = ToServer::Join { number: 1, proof: 2, old: 3, name: String::from("Anna"), setup };
        assert!(ToServer::read(&join.write()).is_some() == is_fine);
        let mut board = board(&mut random, 1);
        board.players[0].setup = setup;
        assert!(Board::read(&board.write()).is_some() == is_fine);
    }
}
