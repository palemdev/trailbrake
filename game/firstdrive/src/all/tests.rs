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
        let step = first.hear(from, &outcome(first), Hands::Pad);
        assert_eq!(step == Step::Other, first.wanted() != from);
        all.push((part, from, step));
    }
    all
}

const DRIVES: Seen = Seen { number: 1, is_driving: true, brake: 0.0 };

/// The note of a start comes before the session's present says that an exercise is on, for a frame or more. That isn't the end.
#[test]
fn a_note_that_is_ahead_ends_nothing() {
    let mut follow = Follow::default();
    let first = FirstDrive::new(Part::Rolling).wanted();
    let second = FirstDrive::new(Part::Corner).wanted();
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
    let mut first = FirstDrive::new(Part::Rolling);
    let all = drive(&mut first, |_| off());
    assert_eq!([Part::Rolling, Part::Corner, Part::Ghosts].map(|part| count(&all, part)), [3, 8, 0]);
    let speeds: Vec<f64> = all.iter().filter(|(part, ..)| *part == Part::Corner).map(|(_, from, _)| (from.speed * KMH_PER_M_S).round()).collect();
    assert_eq!(speeds, [100.0, 100.0, 100.0, 80.0, 80.0, 80.0, 60.0, 60.0]);
    assert!(first.summary().contains("hard corner"));
}

#[test]
fn whoever_is_always_quick_climbs_and_ends_after_five_tries() {
    let mut first = FirstDrive::new(Part::Rolling);
    let quick = attempt(End::Done, 12_000, 160.0, 60.0);
    let all = drive(&mut first, |_| quick);
    assert_eq!([Part::Rolling, Part::Corner, Part::Ghosts].map(|part| count(&all, part)), [1, 1, 5]);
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
    let mut first = FirstDrive::new(Part::Rolling);
    let rolling = first.wanted();
    first.hear(rolling, &attempt(End::Done, 22_000, 500.0, 80.0), Hands::Pad);
    assert_eq!(first.part(), Part::Corner);
    for _ in 0..20 {
        assert_eq!(first.hear(rolling, &off(), Hands::Pad), Step::Again);
        assert_eq!(first.hear(first.wanted(), &Outcome { end: End::Restarted, ..off() }, Hands::Pad), Step::Again);
    }
    assert_eq!((first.part(), first.tries, first.cuts), (Part::Corner, 0, 0));
}

#[test]
fn each_part_can_be_skipped() {
    let mut first = FirstDrive::new(Part::Rolling);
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
    let mut first = FirstDrive::new(Part::Rolling);
    let likely = first.likely();
    first.hear(first.wanted(), &attempt(End::Done, 22_000, 500.0, 80.0), Hands::Pad);
    assert_eq!(Some(first.wanted()), likely);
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

/// Nothing stands over the road that doesn't help just then.
#[test]
fn the_hints_come_at_their_places() {
    let controls = Controls { hands: Hands::Pad, steer: "S".into(), throttle: "T".into(), brake: "B".into(), pause: "P".into() };
    let at = |first: &FirstDrive, progress: f64, has_braked: bool| first.words(Moment::Driving { progress, has_braked }, true, &controls).title;
    let first = FirstDrive::new(Part::Rolling);
    assert_eq!(at(&first, 10.0, false), "Throttle");
    assert_eq!(at(&first, 250.0, false), "Steer");
    assert_eq!(at(&first, 530.0, false), "Brake where the road turns orange");
    assert!(at(&first, 530.0, true).is_empty() && at(&first, 450.0, false).is_empty() && at(&first, 700.0, false).is_empty());
    let mut corner = FirstDrive::new(Part::Corner);
    assert_eq!(corner.words(Moment::LeadIn, true, &controls).title, "Brake first, then turn");
    corner.hear(corner.wanted(), &off(), Hands::Pad);
    // After an attempt, the sentence stays until the player has the car again.
    for moment in [Moment::Over, Moment::LeadIn] {
        assert_eq!(corner.words(moment, true, &controls).title, "Brake at the start of the orange.");
    }
    assert_eq!(corner.words(Moment::LeadIn, true, &controls).label, "Köhlerkehre, try 2");
    // Before another part, its own words count in the lead-in.
    corner.hear(corner.wanted(), &attempt(End::Done, 19_000, 90.0, 33.0), Hands::Pad);
    assert_eq!(corner.words(Moment::Over, false, &controls).title, "You got round. Now catch the ghost.");
    let words = corner.words(Moment::LeadIn, true, &controls);
    assert_eq!((words.label.as_str(), words.title.as_str()), ("Köhlerkehre, try 1 of 5", "Catch the ghost"));
}
