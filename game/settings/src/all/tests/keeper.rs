use super::super::keeper::{begin, Order};
use super::super::{Keeper, Opened, Setting, Settings};
use store::{Answer, Problem};

const FRAME: f64 = 0.25;

fn open(text: &str) -> Opened {
    begin(Ok(Answer::Bytes(text.as_bytes().to_vec())))
}

fn other() -> Problem {
    Problem::Other(String::from("no space left"))
}

/// Which frame gives an order, of the next ten.
fn wait(keeper: &mut Keeper, settings: &Settings) -> Option<(u32, Order)> {
    for frame in 0..10 {
        if let Some(order) = keeper.next(settings, FRAME, false) {
            return Some((frame, order));
        }
    }
    None
}

fn text(order: Order) -> String {
    match order {
        Order::Write(bytes) => String::from_utf8(bytes).unwrap(),
        Order::MoveAway => String::new(),
    }
}

#[test]
fn it_is_saved_a_second_after_the_last_change() {
    let Opened { mut keeper, mut settings, complaint } = begin(Err(Problem::Missing));
    assert!(complaint.is_none() && wait(&mut keeper, &settings).is_none());
    settings.choose(Setting::Rumble, 50.0);
    for _ in 0..3 {
        assert!(keeper.next(&settings, FRAME, false).is_none());
    }
    settings.choose(Setting::Rumble, 55.0);
    let (frame, order) = wait(&mut keeper, &settings).unwrap();
    assert!(frame == 4 && text(order).contains("rumble = 55\n"));
    // Nothing more before the answer, and nothing after it.
    assert!(wait(&mut keeper, &settings).is_none());
    assert!(keeper.answered(&Ok(Answer::Done)).is_none() && wait(&mut keeper, &settings).is_none());
    // What isn't a change by the player isn't saved.
    settings.suppose(Setting::Fullscreen, 0.0);
    settings.choose(Setting::Rumble, 55.0);
    assert!(wait(&mut keeper, &settings).is_none());
}

#[test]
fn a_change_during_a_save_is_saved_after_it() {
    let Opened { mut keeper, mut settings, .. } = open("");
    settings.choose(Setting::Volume, 50.0);
    assert!(wait(&mut keeper, &settings).is_some());
    settings.choose(Setting::Volume, 60.0);
    assert!(wait(&mut keeper, &settings).is_none());
    assert!(keeper.answered(&Ok(Answer::Done)).is_none());
    let (_, order) = wait(&mut keeper, &settings).unwrap();
    assert!(text(order).contains("\nvolume = 60\n"));
    assert!(keeper.answered(&Ok(Answer::Done)).is_none() && wait(&mut keeper, &settings).is_none());
}

#[test]
fn at_the_end_it_doesnt_wait() {
    let Opened { mut keeper, mut settings, .. } = open("");
    assert!(keeper.next(&settings, 0.0, true).is_none());
    settings.toggle(Setting::Abs);
    assert!(matches!(keeper.next(&settings, 0.0, true), Some(Order::Write(_))));
    assert!(keeper.next(&settings, 0.0, true).is_none());
}

#[test]
fn a_damaged_file_moves_away_before_the_first_save() {
    let large = begin(Err(Problem::TooLarge));
    for opened in [open("[controls]\nrumble = loud\n[new]\nfield = 1\n"), large] {
        let Opened { mut keeper, mut settings, complaint } = opened;
        assert!(complaint.is_some());
        // It stays as long as the player changes nothing.
        assert!(wait(&mut keeper, &settings).is_none() && keeper.next(&settings, 0.0, true).is_none());
        settings.choose(Setting::Rumble, 30.0);
        assert!(wait(&mut keeper, &settings).unwrap().1 == Order::MoveAway);
        assert!(wait(&mut keeper, &settings).is_none());
        assert!(keeper.answered(&Ok(Answer::Done)).is_none());
        // The new one follows at once.
        let (frame, order) = wait(&mut keeper, &settings).unwrap();
        assert!(frame == 0 && text(order).contains("rumble = 30\n"));
        assert!(keeper.answered(&Ok(Answer::Done)).is_none());
        settings.choose(Setting::Rumble, 35.0);
        assert!(matches!(wait(&mut keeper, &settings), Some((_, Order::Write(_)))));
    }
}

#[test]
fn a_damaged_file_that_cant_move_is_never_overwritten() {
    let Opened { mut keeper, mut settings, .. } = open("[controls]\nrumble = loud\n");
    settings.choose(Setting::Rumble, 30.0);
    assert!(wait(&mut keeper, &settings).unwrap().1 == Order::MoveAway);
    assert!(keeper.answered(&Err(other())).unwrap().contains("can't be renamed"));
    settings.choose(Setting::Rumble, 35.0);
    assert!(wait(&mut keeper, &settings).is_none() && keeper.next(&settings, 0.0, true).is_none());
}

#[test]
fn a_file_that_cant_be_read_is_never_overwritten() {
    let Opened { mut keeper, mut settings, complaint } = begin(Err(other()));
    assert!(complaint.unwrap().contains("can't be read"));
    settings.toggle(Setting::Abs);
    assert!(wait(&mut keeper, &settings).is_none() && keeper.next(&settings, 0.0, true).is_none());
}

#[test]
fn a_save_that_fails_is_told_once_and_tried_with_the_next_change() {
    // Without a folder, everything is refused.
    for problem in [other(), Problem::Busy] {
        let Opened { mut keeper, mut settings, complaint } = begin(Err(Problem::Missing));
        assert!(complaint.is_none());
        settings.toggle(Setting::Abs);
        assert!(wait(&mut keeper, &settings).is_some());
        assert!(keeper.answered(&Err(problem.clone())).unwrap().contains("can't be saved"));
        assert!(wait(&mut keeper, &settings).is_none());
        settings.toggle(Setting::Automatic);
        assert!(wait(&mut keeper, &settings).is_some());
        assert!(keeper.answered(&Err(problem)).is_none());
        settings.toggle(Setting::Automatic);
        assert!(wait(&mut keeper, &settings).is_some());
        assert!(keeper.answered(&Ok(Answer::Done)).is_none() && wait(&mut keeper, &settings).is_none());
    }
}

#[test]
fn an_idle_one_saves_nothing() {
    let Opened { mut keeper, mut settings, complaint } = Keeper::idle();
    settings.toggle(Setting::Abs);
    assert!(complaint.is_none() && wait(&mut keeper, &settings).is_none());
}
