//! How a race went, in words.

use content::racing::name_of;
use hud::clock;
use race::{Fate, Finish};
use session::{RaceNow, NOBODY};

/// How it went for the player.
pub fn title_of(race: &RaceNow) -> String {
    match race.fate() {
        _ if race.player == NOBODY => String::from("The race is over"),
        Fate::Finished(_) if race.can_be_passed => format!("You are {} for now", ordinal(race.place())),
        Fate::Finished(_) => format!("You came {}", ordinal(race.place())),
        Fate::Disqualified { .. } => String::from("You were disqualified"),
        _ => String::from("You didn't finish"),
    }
}

/// Who came where, how much later than the winner, and with how many incident points. Penalties are in the times.
pub fn rows(race: &RaceNow) -> Vec<(String, String)> {
    let mut winner: Option<(Finish, u64)> = None;
    let mut rows = Vec::new();
    for (i, car) in race.standings().enumerate() {
        let mut result = match (car.finish(), winner) {
            (Some((finish, ticks)), None) => {
                winner = Some((finish, ticks));
                clock(ticks)
            }
            (Some((finish, _)), Some((first, _))) if finish.laps < first.laps => match first.laps - finish.laps {
                1 => String::from("1 lap behind"),
                laps => format!("{laps} laps behind"),
            },
            (Some((_, ticks)), Some((_, first))) => format!("+{:.3}", ticks.saturating_sub(first) as f64 * tb_types::DT),
            (None, _) if car.fate == Fate::Out => String::from("Out"),
            (None, _) if matches!(car.fate, Fate::Disqualified { .. }) => String::from("Disqualified"),
            (None, _) => String::from("On the way"),
        };
        if car.penalty > 0 && car.finish().is_some() {
            result.push_str(&format!(", with {} s penalty", car.penalty));
        }
        if car.points > 0 {
            result.push_str(&format!(", {} {}", car.points, if car.points == 1 { "point" } else { "points" }));
        }
        rows.push((format!("{}  {}", i + 1, name_of(car.number, race.player)), result));
    }
    rows
}

/// Whether one of these rows, by its name, is the player's. The computer's drivers have other names.
pub fn is_own(name: &str) -> bool {
    name.split_once("  ").is_some_and(|(_, name)| name == name_of(0, 0))
}

/// "1st" and so on.
pub fn ordinal(place: usize) -> String {
    let ending = match (place % 10, place % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{place}{ending}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use race::Phase;
    use session::Standing;

    #[test]
    fn places_have_the_right_endings() {
        let all: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 111].map(ordinal).into();
        assert!(all == ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "111th"]);
    }

    /// The player, number 2, was lapped.
    #[test]
    fn each_row_tells_how_far_behind_the_winner_a_car_was() {
        let finished = |ticks: u64, laps: u32| Fate::Finished(Finish { ticks, past: 0.0, laps });
        let fates = [
            (4, finished(300_250, 3)),
            (1, finished(301_500, 3)),
            (2, finished(300_900, 2)),
            (5, finished(302_000, 1)),
            (3, Fate::Racing),
            (0, Fate::Out),
            (6, Fate::Disqualified { since: 9 }),
        ];
        let cars: Vec<Standing> = fates.map(|(number, fate)| Standing { number, fate, metres: 0.0, penalty: 0, points: 0 }).into();
        let race = RaceNow::new(Phase::Over, 303_000, 3, 2, &cars);
        let (names, results): (Vec<String>, Vec<String>) = rows(&race).into_iter().unzip();
        assert!(results == ["5:00.250", "+1.250", "1 lap behind", "2 laps behind", "On the way", "Out", "Disqualified"], "{results:?}");
        assert!(names.iter().map(|name| is_own(name)).collect::<Vec<bool>>() == [false, false, true, false, false, false, false]);
        assert!(names[2] == format!("3  {}", name_of(2, 2)) && names[0] == format!("1  {}", name_of(4, 2)));
        assert!(title_of(&race) == "You came 3rd");
        assert!(title_of(&RaceNow::new(Phase::Over, 303_000, 3, 3, &cars)) == "You didn't finish");
        assert!(title_of(&RaceNow::new(Phase::Over, 303_000, 3, 6, &cars)) == "You were disqualified");
        assert!(title_of(&RaceNow::new(Phase::Over, 303_000, 3, NOBODY, &cars)) == "The race is over");
    }

    /// The winner on the road is second with them. Somebody who isn't home has no result yet.
    #[test]
    fn penalties_are_in_the_times_and_beside_them() {
        let finished = |ticks: u64, laps: u32| Fate::Finished(Finish { ticks, past: 0.0, laps });
        let cars = [(1, finished(102_000, 3), 0), (0, finished(99_310, 3), 3), (2, finished(99_900, 2), 13), (3, Fate::Racing, 4)]
            .map(|(number, fate, penalty)| Standing { number, fate, metres: 0.0, penalty, points: 0 });
        let mut race = RaceNow::new(Phase::Over, 103_000, 3, 0, &cars);
        let results: Vec<String> = rows(&race).into_iter().map(|row| row.1).collect();
        assert!(results == ["1:42.000", "+0.310, with 3 s penalty", "1 lap behind, with 13 s penalty", "On the way"], "{results:?}");
        assert!(title_of(&race) == "You came 2nd");
        race.can_be_passed = true;
        assert!(title_of(&race) == "You are 2nd for now");
    }

    #[test]
    fn everybody_has_their_points() {
        let home = |ticks: u64| Fate::Finished(Finish { ticks, past: 0.0, laps: 3 });
        let cars = [(1, home(99_000), 0, 0), (0, home(99_500), 3, 1), (2, Fate::Out, 0, 6), (3, Fate::Disqualified { since: 9 }, 0, 21)]
            .map(|(number, fate, penalty, points)| Standing { number, fate, metres: 0.0, penalty, points });
        let results: Vec<String> = rows(&RaceNow::new(Phase::Over, 103_000, 3, 0, &cars)).into_iter().map(|row| row.1).collect();
        assert!(results == ["1:39.000", "+3.500, with 3 s penalty, 1 point", "Out, 6 points", "Disqualified, 21 points"], "{results:?}");
    }
}
