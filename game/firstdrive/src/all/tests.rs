use super::*;
use exercise::Keys;

fn mark(ticks: u64, braking: f64, lowest: f64) -> Mark {
    Mark { ticks, keys: Keys { braking: Braking::At(braking), lowest_speed: lowest / KMH_PER_M_S, last_speed: 25.0 } }
}

/// Against a ghost that takes 18 s, brakes after 110 m and has 34 km/h in the corner.
fn attempt(end: End, ticks: u64, braking: f64, lowest: f64) -> Outcome {
    Outcome { number: 1, end, mark: mark(ticks, braking, lowest), against: Some(mark(18_000, 110.0, 34.0)), is_best: false }
}

fn off() -> Outcome {
    attempt(End::Failed(Reason::OffTrack), 9_000, 150.0, 80.0)
}

/// Drives until it is over, and gives the parts, starts and steps on the way.
fn drive(first: &mut FirstDrive, mut outcome: impl FnMut(&FirstDrive) -> Outcome) -> Vec<(Part, Wanted, Step)> {
    let mut all = Vec::new();
    while !first.is_over() {
        assert!(all.len() < 40, "it never ends: {all:?}");
        let (part, from) = (first.part(), first.wanted());
        while first.read_card() {}
        let step = if part == Part::Lap { first.end_lap(190.0) } else { first.hear(from, &outcome(first), Hands::Pad) };
        // The lap has no start, and that of the corner is ready by then.
        assert!((step == Step::Other) == (first.wanted() != from) || part == Part::Lap);
        all.push((part, from, step));
    }
    all
}

const DRIVES: Seen = Seen { number: 1, is_driving: true, brake: 0.0 };

/// The note of a start comes before the session's present says that an exercise is on, for a frame or more. That isn't the end.
#[test]
fn a_note_that_is_ahead_ends_nothing() {
    let mut follow = Follow::default();
    let first = FirstDrive::new(Part::Corner).wanted();
    let second = FirstDrive::new(Part::Ghosts).wanted();
    assert!(follow.see(None));
    assert_eq!(follow.give(first), 1);
    follow.made(1);
    assert_eq!(follow.present(), Some(first));
    assert!(follow.see(None) && follow.see(None));
    assert!(follow.see(Some(DRIVES)));
    // The next one takes its place, and the present is still that of the one before.
    assert_eq!(follow.give(second), 2);
    follow.made(2);
    assert!(follow.see(Some(DRIVES)) && follow.see(None));
    assert_eq!(follow.present(), Some(second));
    // Only after it was there itself, it can be over.
    assert!(follow.see(Some(Seen { number: 2, ..DRIVES })));
    assert!(!follow.see(None));
}

#[test]
fn the_brake_counts_in_the_same_attempt_only() {
    let mut follow = Follow::default();
    follow.see(Some(Seen { brake: 0.5, ..DRIVES }));
    assert!(follow.has_braked());
    follow.see(Some(DRIVES));
    assert!(follow.has_braked());
    // The computer's own brake in the lead-in is none of the player's.
    follow.see(Some(Seen { brake: 0.5, is_driving: false, ..DRIVES }));
    assert!(!follow.has_braked());
}

fn count(all: &[(Part, Wanted, Step)], part: Part) -> usize {
    all.iter().filter(|(other, ..)| *other == part).count()
}

#[test]
fn whoever_always_fails_gets_slower_starts_and_an_end() {
    let mut first = FirstDrive::new(Part::Lap);
    let all = drive(&mut first, |_| off());
    assert_eq!([Part::Lap, Part::Corner, Part::Ghosts].map(|part| count(&all, part)), [1, 8, 0]);
    let speeds: Vec<f64> = all.iter().filter(|(part, ..)| *part == Part::Corner).map(|(_, from, _)| (from.speed * KMH_PER_M_S).round()).collect();
    assert_eq!(speeds, [100.0, 100.0, 100.0, 80.0, 80.0, 80.0, 60.0, 60.0]);
    assert!(first.summary().contains("hard corner"));
}

#[test]
fn whoever_is_always_quick_climbs_and_ends_after_five_tries() {
    let mut first = FirstDrive::new(Part::Lap);
    let quick = attempt(End::Done, 12_000, 160.0, 60.0);
    let all = drive(&mut first, |_| quick);
    assert_eq!([Part::Lap, Part::Corner, Part::Ghosts].map(|part| count(&all, part)), [1, 1, 5]);
    let paces: Vec<usize> = all.iter().filter(|(part, ..)| *part == Part::Ghosts).map(|(_, from, _)| from.pace).collect();
    // From the quickest first ghost on, never more than three further, and the last one stays.
    assert_eq!(paces, [4, 7, 8, 8, 8]);
    assert_eq!(first.summary(), "You beat 5 ghosts in the Köhlerkehre.");
    // Then for as long as they like, from where they were.
    assert_eq!(first.go_on(), Step::Again);
    for _ in 0..30 {
        let from = first.wanted();
        first.hear(from, &quick, Hands::Pad);
        assert!(!first.is_over() && first.wanted().pace == 8);
    }
}

#[test]
fn whoever_only_just_gets_round_gets_the_next_ghost() {
    let mut first = FirstDrive::new(Part::Corner);
    let from = first.wanted();
    assert_eq!(first.hear(from, &attempt(End::Done, 19_000, 90.0, 33.0), Hands::Keys), Step::Other);
    // Its lowest speed is the first above the player's.
    assert_eq!((first.part(), first.wanted().pace), (Part::Ghosts, 1));
    let from = first.wanted();
    assert_eq!(first.hear(from, &attempt(End::Done, 18_500, 90.0, 34.0), Hands::Keys), Step::Again);
    assert_eq!(first.hear(from, &attempt(End::Done, 17_900, 90.0, 34.0), Hands::Keys), Step::Other);
    assert!(first.wanted().pace == 2 && first.wanted().speed > from.speed);
}

/// A start that took too long to make leaves the player with the one before for another attempt.
#[test]
fn attempts_from_an_older_start_and_given_up_ones_count_for_nothing() {
    let mut first = FirstDrive::new(Part::Lap);
    assert_eq!(first.hear(first.wanted(), &off(), Hands::Pad), Step::Again);
    assert_eq!(first.part(), Part::Lap);
    first.end_lap(190.0);
    assert_eq!(first.part(), Part::Corner);
    let other = FirstDrive::new(Part::Ghosts).wanted();
    for _ in 0..20 {
        assert_eq!(first.hear(other, &off(), Hands::Pad), Step::Again);
        assert_eq!(first.hear(first.wanted(), &Outcome { end: End::Restarted, ..off() }, Hands::Pad), Step::Again);
    }
    assert_eq!((first.part(), first.tries, first.cuts), (Part::Corner, 0, 0));
}

#[test]
fn each_part_can_be_skipped() {
    let mut first = FirstDrive::new(Part::Lap);
    assert_eq!([first.skip(), first.skip(), first.skip()], [Step::Other, Step::Other, Step::Over]);
    assert!(first.is_over());
    // Also whoever never got round goes on against the slowest one.
    let mut first = FirstDrive::new(Part::Corner);
    drive(&mut first, |_| off());
    assert_eq!(first.go_on(), Step::Other);
    assert!(first.part() == Part::Ghosts && first.wanted().pace == 0 && !first.is_over());
}

/// The start that is made ahead has to be the one that is wanted then, or the player waits.
#[test]
fn the_likely_start_is_the_one_that_comes() {
    let mut first = FirstDrive::new(Part::Lap);
    let ahead = first.wanted();
    first.end_lap(190.0);
    assert_eq!(first.wanted(), ahead);
    let likely = first.likely();
    first.hear(first.wanted(), &attempt(End::Done, 19_000, 90.0, 33.0), Hands::Pad);
    assert_eq!(Some(first.wanted()), likely);
    let likely = first.likely();
    first.hear(first.wanted(), &attempt(End::Done, 17_000, 110.0, 35.0), Hands::Pad);
    assert_eq!(Some(first.wanted()), likely);
    let last = FirstDrive { pace: 8, ..FirstDrive::new(Part::Ghosts) };
    assert!(last.likely().is_none());
}

#[test]
fn one_sentence_says_what_matters_most() {
    let of = |part: Part, outcome: &Outcome, hands: Hands| FirstDrive::new(part).judge(outcome, hands);
    let failed = |braking: f64, lowest: f64| attempt(End::Failed(Reason::OffTrack), 9_000, braking, lowest);
    assert_eq!(of(Part::Corner, &failed(150.0, 80.0), Hands::Pad), "Brake at the start of the orange.");
    assert_eq!(of(Part::Corner, &failed(100.0, 80.0), Hands::Pad), "Brake harder: pull the trigger all the way.");
    assert_eq!(of(Part::Corner, &failed(100.0, 80.0), Hands::Wheel), "Brake harder: push the pedal all the way.");
    assert_eq!(of(Part::Corner, &failed(100.0, 36.0), Hands::Pad), "Slow enough. Now easier on the throttle as you turn.");
    let mut never = failed(0.0, 100.0);
    never.mark.keys.braking = Braking::Never;
    assert_eq!(of(Part::Ghosts, &never, Hands::Keys), "Brake at the start of the orange.");
    let done = |ticks: u64, braking: f64, lowest: f64| attempt(End::Done, ticks, braking, lowest);
    assert_eq!(of(Part::Ghosts, &done(17_400, 110.0, 34.0), Hands::Pad), "0.60 s quicker.");
    assert_eq!(of(Part::Ghosts, &done(19_400, 60.0, 25.0), Hands::Pad), "You can carry more speed through the middle.");
    let mut late = done(18_600, 110.0, 34.0);
    late.mark.keys.last_speed = 20.0;
    assert_eq!(of(Part::Ghosts, &late, Hands::Pad), "On the throttle as soon as you see the exit.");
    assert_eq!(of(Part::Ghosts, &done(18_600, 60.0, 34.0), Hands::Pad), "You can brake a little later.");
    assert_eq!(of(Part::Ghosts, &done(18_050, 105.0, 34.0), Hands::Pad), "Only 0.05 s behind.");
}

fn controls() -> Controls {
    let [steer, throttle, brake, pause, recover] = ["S", "T", "B", "P", "R"].map(String::from);
    Controls { hands: Hands::Pad, steer, throttle, brake, pause, recover }
}

const ROUND: f64 = 4376.0;

/// In the middle of the road at 30 m/s.
fn at(place: f64) -> Road {
    Road { place, speed: 30.0, is_off: false, brake: 0.0, time: place / 30.0 }
}

/// Once round, a metre at a time, with this done to each frame. Gives the titles in their order.
fn go_round(mut change: impl FnMut(Road) -> Road) -> (Lap, Vec<&'static str>) {
    let (mut lap, mut titles) = (Lap::new(ROUND), Vec::new());
    for step in 0..=ROUND as usize {
        let place = LAP_START + step as f64;
        let is_round = lap.see(change(Road { place: place % ROUND, ..at(place) }));
        assert_eq!(is_round, place >= ROUND, "at {place}");
        let title = lap.hint(&controls()).map_or("", |hint| hint.0);
        if titles.last() != Some(&title) {
            titles.push(title);
        }
        if is_round {
            break;
        }
    }
    (lap, titles)
}

/// Each hint comes once, with quiet between them, and one that is about the brake goes as soon as the player brakes.
#[test]
fn the_lap_ends_at_the_line_and_its_hints_come_one_by_one() {
    let (lap, titles) = go_round(|road| road);
    assert!((lap.time() - (ROUND - LAP_START) / 30.0).abs() < 0.1);
    let hints: Vec<&&str> = titles.iter().filter(|title| !title.is_empty()).collect();
    assert_eq!((hints.len(), *hints[0], *hints[2]), (8, "Throttle", "Orange means: brake now"));
    assert!(titles.windows(2).all(|two| two[0].is_empty() || two[1].is_empty()), "{titles:?}");
    let mut last = 0.0;
    let mut watched = Lap::new(ROUND);
    for metre in 30..700 {
        let brake = if metre >= 600 { 0.5 } else { 0.0 };
        watched.see(Road { brake, ..at(metre as f64) });
        if watched.hint(&controls()).is_some_and(|hint| hint.1 == "B") {
            last = metre as f64;
        }
    }
    assert_eq!(last, 599.0);
}

/// Off the road, standing still or the wrong way round, the lap goes on, and says what helps.
#[test]
fn nothing_ends_the_lap_but_the_line() {
    let mut lap = Lap::new(ROUND);
    let title = |lap: &Lap| lap.hint(&controls()).map_or("", |hint| hint.0);
    for metre in 30..500 {
        lap.see(at(metre as f64));
    }
    lap.see(Road { is_off: true, ..at(500.0) });
    assert!(title(&lap).starts_with("Off the road?"));
    for tenth in 0..40 {
        assert!(!lap.see(Road { is_off: true, speed: 0.0, time: 20.0 + 0.1 * tenth as f64, ..at(500.0) }));
        assert_eq!(title(&lap).starts_with("Stuck?"), tenth >= 30, "{tenth}");
    }
    for back in 0..450 {
        assert!(!lap.see(at(500.0 - back as f64)));
    }
    assert!(title(&lap).starts_with("Turn round"));
    // Whoever has turned isn't told to turn again, however much is still to be made up.
    let mut turned = lap.clone();
    for metre in 51..60 {
        turned.see(at(metre as f64));
    }
    assert!(!title(&turned).starts_with("Turn round"));
    // Nor is one whom the game has put back on the road.
    let mut slid = Lap::new(ROUND);
    for metre in 30..500 {
        slid.see(at(metre as f64));
    }
    slid.see(at(460.0));
    slid.see(at(460.5));
    assert!(!title(&slid).starts_with("Turn round"));
    // Back over the line isn't round.
    for back in 0..100 {
        assert!(!lap.see(at((50.0 - back as f64 + ROUND) % ROUND)));
    }
    // Whoever only stands at the start is told what makes the car go, and has all the time in the world.
    let mut still = Lap::new(ROUND);
    for second in 0..5 {
        still.see(Road { speed: 0.0, time: second as f64, ..at(LAP_START) });
    }
    assert_eq!((title(&still), still.time()), ("Press the throttle to set off", 0.0));
    still.see(Road { time: 100.0, ..at(LAP_START + 1.0) });
    still.see(Road { time: 101.0, ..at(LAP_START + 30.0) });
    assert_eq!((title(&still), still.time()), ("Throttle", 1.0));
}

/// Everything new is explained before it happens, and only once. The next start waits for what is said before it.
#[test]
fn each_part_explains_itself_first() {
    let mut first = FirstDrive::new(Part::Lap);
    let read = |first: &mut FirstDrive| {
        let mut cards = Vec::new();
        while let Some(card) = first.card() {
            let words = first.card_words(&controls()).unwrap();
            assert!(words.text.len() < 160 && !words.title.is_empty() && !words.button.is_empty(), "{card:?}");
            cards.push(card);
            first.read_card();
        }
        cards
    };
    assert!(!first.waits());
    assert_eq!(read(&mut first), [Card::Hands, Card::Line, Card::Colours]);
    first.end_lap(192.7);
    assert!(first.waits() && first.card_words(&controls()).unwrap().text.starts_with("It took 3:12."));
    assert_eq!(read(&mut first), [Card::Round, Card::OneCorner]);
    assert!(!first.waits());
    first.hear(first.wanted(), &off(), Hands::Pad);
    assert!(first.card().is_none());
    first.hear(first.wanted(), &attempt(End::Done, 19_000, 90.0, 33.0), Hands::Pad);
    assert!(!first.waits());
    assert_eq!(read(&mut first), [Card::Ghost, Card::Catch]);
    first.hear(first.wanted(), &attempt(End::Done, 17_000, 90.0, 35.0), Hands::Pad);
    assert!(first.card().is_none());
    // Who has read it doesn't have to again for another try of the lap, but whoever skips it hears what comes next.
    let mut first = FirstDrive::new(Part::Lap);
    first.restart_lap();
    assert!(first.card().is_none());
    first.skip();
    assert_eq!(first.card(), Some(Card::OneCorner));
}

/// Nothing stands over the road that doesn't help just then.
#[test]
fn the_hints_come_at_their_places() {
    let controls = controls();
    let first = FirstDrive::new(Part::Lap);
    let mut lap = Lap::new(ROUND);
    assert!(first.words(Moment::Lap, true, None, &controls).title.is_empty());
    lap.see(at(250.0));
    let words = first.words(Moment::Lap, true, Some(&lap), &controls);
    assert_eq!((words.title.as_str(), words.text.as_str(), words.label.as_str()), ("Follow the line", "S", "Your first lap. Pause: P"));
    let mut corner = FirstDrive::new(Part::Corner);
    let says = |corner: &FirstDrive, moment: Moment| corner.words(moment, true, None, &controls);
    assert_eq!(says(&corner, Moment::LeadIn).title, "Brake first, then turn");
    corner.hear(corner.wanted(), &off(), Hands::Pad);
    // After an attempt, the sentence stays until the player has the car again.
    for moment in [Moment::Over, Moment::LeadIn] {
        assert_eq!(says(&corner, moment).title, "Brake at the start of the orange.");
    }
    assert_eq!(says(&corner, Moment::LeadIn).label, "Köhlerkehre, try 2");
    // Before another part, its own words count in the lead-in.
    corner.hear(corner.wanted(), &attempt(End::Done, 19_000, 90.0, 33.0), Hands::Pad);
    assert_eq!(corner.words(Moment::Over, false, None, &controls).title, "You got round!");
    let words = says(&corner, Moment::LeadIn);
    assert_eq!((words.label.as_str(), words.title.as_str()), ("Köhlerkehre, try 1 of 5", "Catch the ghost"));
}
