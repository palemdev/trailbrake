//! The setup, by a player who does what is asked, and by one who doesn't.

use super::super::*;
use tb_types::{AllWheelAxes, WheelAxes, WheelId};

const HALF_TURN: f64 = 7.853981633974483;

/// A base with the rim on axis 0, and pedals on another device: the brake on 1 and the throttle on 2, turned round.
struct Player {
    finder: RigFinder,
    all: AllWheelAxes,
}

impl Player {
    fn new() -> Player {
        let mut all = AllWheelAxes::NONE;
        all.0[0] = WheelAxes { device: 3, age: 0, axes: [120, 0, 0, 0, 0, 0, 0, 0] };
        // Nobody has touched the pedals, so SDL gives the middle.
        all.0[2] = WheelAxes { device: 8, age: 0, axes: [0; 8] };
        let mut player = Player { finder: RigFinder::new(HALF_TURN), all };
        player.finder.see(&player.all);
        player
    }

    /// Moves an axis there in steps of a frame.
    fn go(&mut self, place: usize, axis: usize, to: i32) {
        let from = self.all.0[place].axes[axis] as i32;
        for i in 1..21 {
            self.all.0[place].axes[axis] = (from + (to - from) * i / 20) as i16;
            self.finder.see(&self.all);
        }
    }

    fn turn(&mut self) {
        self.go(0, 0, -32768);
        assert!(self.finder.confirm() == Ok(Ask::RimRight));
        self.go(0, 0, 32767);
        assert!(self.finder.confirm() == Ok(Ask::Throttle));
    }

    fn press(&mut self, place: usize, axis: usize, rest: i32, ends: &[i32]) {
        for &end in ends {
            self.go(place, axis, end);
            self.go(place, axis, rest);
        }
    }

    /// The brake is done, and the feet are off.
    fn finish(&mut self) {
        assert!(self.finder.confirm() == Ok(Ask::LetGo) && self.finder.rig().is_none());
        assert!(self.finder.confirm() == Ok(Ask::Nothing));
    }

    fn throttle(&mut self) {
        self.press(2, 2, 32767, &[-32768, -32768]);
        assert!(self.finder.confirm() == Ok(Ask::Brake));
    }
}

#[test]
fn it_finds_the_rim_and_both_pedals() {
    let mut player = Player::new();
    assert!(player.finder.ask() == Ask::RimLeft && player.finder.rig().is_none());
    player.turn();
    player.throttle();
    // Not equally hard, and not all of the way.
    player.press(2, 1, -32000, &[20000, 24000]);
    player.finish();
    let rig = player.finder.rig().unwrap();
    let at = |wheel: u32, axis: usize| AxisAt { wheel: WheelId(wheel), axis };
    assert!(rig.rim == RimAxis { at: at(3, 0), left: -32768, right: 32767, half_turn: HALF_TURN });
    assert!(rig.throttle.at == at(8, 2) && rig.throttle.rest == 32767 && rig.throttle.end == -32768);
    assert!(rig.brake.at == at(8, 1) && rig.brake.rest == -32000 && rig.brake.end == 20000);

    let mut reader = RigReader::new(&rig).unwrap();
    assert!(reader.read(&player.all).unwrap() == Hands { angle: -HALF_TURN, throttle: 0.0, brake: 0.0, brake_way: 0.0 });
    player.all.0[2].axes[2] = -32700;
    assert!(reader.read(&player.all).unwrap().throttle == 1.0);
}

#[test]
fn a_rim_that_counts_the_other_way_is_found_too() {
    let mut player = Player::new();
    player.go(0, 0, 32767);
    assert!(player.finder.confirm() == Ok(Ask::RimRight));
    player.go(0, 0, -32768);
    assert!(player.finder.confirm() == Ok(Ask::Throttle));
    player.throttle();
    player.press(2, 1, -32768, &[32767, 32767]);
    player.finish();
    let rim = player.finder.rig().unwrap().rim;
    assert!(rim.left == 32767 && rim.right == -32768);
}

#[test]
fn two_pedals_on_one_axis_are_told_apart() {
    let mut player = Player::new();
    player.turn();
    player.press(0, 1, 0, &[-32768, -32768]);
    assert!(player.finder.confirm() == Ok(Ask::Brake));
    player.press(0, 1, 0, &[32767, 32767]);
    player.finish();
    let rig = player.finder.rig().unwrap();
    assert!(rig.throttle.at == rig.brake.at && rig.throttle.end == -32768 && rig.brake.end == 32767);
}

#[test]
fn a_rim_that_was_not_turned_far_begins_anew() {
    let mut player = Player::new();
    assert!(player.finder.confirm() == Ok(Ask::RimRight));
    player.go(0, 0, 9000);
    assert!(player.finder.confirm() == Err(Again::TooLittle) && player.finder.ask() == Ask::RimLeft);
    player.turn();
}

#[test]
fn a_pedal_has_to_be_pressed_twice_and_equally() {
    let mut player = Player::new();
    player.turn();
    assert!(player.finder.confirm() == Err(Again::TooLittle));
    // The first press, from where SDL believed it to be.
    player.press(2, 2, 32767, &[-32768]);
    assert!(player.finder.confirm() == Err(Again::NotTwice) && player.finder.ask() == Ask::Throttle);
    player.press(2, 2, 32767, &[-32768, 5000]);
    assert!(player.finder.confirm() == Err(Again::NotTwice));
    // Barely.
    player.press(2, 2, 32767, &[27000, 27000]);
    assert!(player.finder.confirm() == Err(Again::TooLittle));
    player.throttle();
}

#[test]
fn a_pedal_that_is_still_held_is_not_turned_round() {
    let mut player = Player::new();
    player.turn();
    player.press(2, 2, 32767, &[-32768, -32768]);
    // Down a third time, and it stays there. Seen from there, it was up twice.
    player.go(2, 2, -32768);
    assert!(player.finder.confirm() == Ok(Ask::Brake));
    // The foot goes over to the brake.
    player.go(2, 2, 32767);
    player.press(2, 1, -32768, &[32767, 32767]);
    assert!(player.finder.confirm() == Ok(Ask::LetGo));
    assert!(player.finder.confirm() == Err(Again::StillHeld) && player.finder.ask() == Ask::Throttle);
    assert!(player.finder.rig().is_none());

    // The same with the brake.
    player.throttle();
    player.press(2, 1, -32768, &[32767, 32767]);
    player.go(2, 1, 32767);
    assert!(player.finder.confirm() == Ok(Ask::LetGo));
    player.go(2, 1, -32768);
    assert!(player.finder.confirm() == Err(Again::StillHeld));
    player.throttle();
    player.press(2, 1, -32768, &[32767, 32767]);
    player.finish();
}

#[test]
fn what_moves_along_makes_it_unclear() {
    let mut player = Player::new();
    player.turn();
    for _ in 0..2 {
        player.go(2, 1, 30000);
        player.go(2, 2, -30000);
        player.go(2, 1, 0);
        player.go(2, 2, 0);
    }
    assert!(player.finder.confirm() == Err(Again::Several));
    // Also if the later one moves a bit further.
    player.press(2, 1, 0, &[30000, 30000]);
    player.press(2, 2, 0, &[31000, 31000]);
    assert!(player.finder.confirm() == Err(Again::Several));
    // The rim is no throttle.
    player.go(0, 0, 0);
    player.press(0, 0, 0, &[32767, 32767]);
    assert!(player.finder.confirm() == Err(Again::Taken) && player.finder.ask() == Ask::Throttle);
    player.throttle();
    // The same pedal again is no brake, and neither is the rim.
    player.press(2, 2, 32767, &[-32768, -32768]);
    assert!(player.finder.confirm() == Err(Again::Taken) && player.finder.ask() == Ask::Brake);
    player.go(0, 0, 0);
    player.press(0, 0, 0, &[32767, 32767]);
    assert!(player.finder.confirm() == Err(Again::Taken));
    player.press(2, 1, 0, &[30000, 30000]);
    player.finish();
    assert!(player.finder.rig().is_some());
}

#[test]
fn unplugging_a_device_begins_anew() {
    let mut player = Player::new();
    player.turn();
    player.throttle();
    let pedals = player.all.0[2];
    player.all.0[2] = AllWheelAxes::NONE.0[0];
    player.finder.see(&player.all);
    // Back with another number, and in another place.
    player.all.0[1] = WheelAxes { device: 21, ..pedals };
    player.finder.see(&player.all);
    assert!(player.finder.confirm() == Err(Again::Unplugged) && player.finder.ask() == Ask::RimLeft);
    assert!(player.finder.rig().is_none());
    player.turn();
    player.press(1, 2, 32767, &[-32768, -32768]);
    assert!(player.finder.confirm() == Ok(Ask::Brake));
}

#[test]
fn four_devices_in_any_order_are_kept_apart() {
    let mut player = Player::new();
    player.all.0[1] = WheelAxes { device: 40, age: 0, axes: [5; 8] };
    player.all.0[3] = WheelAxes { device: 41, age: 0, axes: [-5; 8] };
    player.finder.see(&player.all);
    player.turn();
    // The order may change at any time.
    player.all.0.swap(0, 3);
    player.all.0.swap(1, 2);
    player.finder.see(&player.all);
    player.press(1, 2, 32767, &[-32768, -32768]);
    assert!(player.finder.confirm() == Ok(Ask::Brake));
    player.press(0, 6, -32768, &[32767, 32767]);
    player.finish();
    let rig = player.finder.rig().unwrap();
    assert!(rig.rim.at.wheel == WheelId(3) && rig.throttle.at.wheel == WheelId(8) && rig.brake.at.wheel == WheelId(41));
}
