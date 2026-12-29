//! What the rules of a race tell the driver: flags, and what the judge decides.

use hud::{Banner, BannerKind};
use content::racing::name_of;
use race::{penalty_for, Flag, Kind, Ruling, What};
use session::{RaceNow, RulesNow};

/// The distance to a yellow flag's car is told in steps of so many m.
const STEP: f64 = 50.0;

/// How long the driver is shown that they have half of the points that are too many, and how long this leaves the place to a
/// contact that was just told, in ticks.
const WARNS: u64 = 5_000;

/// If the race's time goes back by more ticks than that, it is another race. A server's clock can move a little.
const ANEW: u64 = 1_000;

/// What the driver is told of their incident points. It follows one race after another.
#[derive(Default)]
pub struct PointsTold {
    /// The number of the last contact that was told, and its points.
    contact: (u32, u32),
    /// Until when it has the place, in the race's time.
    told_until: u64,
    /// For how long the warning at half of the points has shown.
    warned: u64,
    /// When it was shown last, if it still is.
    shown_at: Option<u64>,
    /// The race's time in the last frame.
    time: u64,
}

impl PointsTold {
    /// Once a frame. Gives what to say of a contact, once, or once more if it got worse. `names` are those of the players of
    /// a server.
    pub fn look(&mut self, race: &RaceNow, names: &[(usize, String)]) -> Option<String> {
        if race.time + ANEW < self.time {
            // On a server, one race comes after another, and the numbers of the contacts go on.
            *self = PointsTold { contact: self.contact, ..PointsTold::default() };
        }
        self.time = race.time;
        let charge = race.rules.charge.filter(|charge| (charge.number, charge.points) > self.contact)?;
        let What::Contact { other, .. } = charge.what else { return None };
        self.contact = (charge.number, charge.points);
        self.told_until = race.time + WARNS;
        let points = if charge.points == 1 { "point" } else { "points" };
        let known = names.iter().find(|(number, _)| *number == other);
        let name = known.map_or_else(|| name_of(other, race.player), |(_, name)| name.clone());
        Some(format!("Contact with {name}: {} {points}", charge.points))
    }

    /// Which flag there is to show, points and all others. Once a frame, after `look`.
    pub fn banner(&mut self, race: &RaceNow, has_rolled_over: bool) -> Option<Banner> {
        let rules = &race.rules;
        let shown_at = self.shown_at.take();
        if rules.has_black_flag {
            return Some(Banner { kind: BannerKind::Black, text: String::from("Black flag: your race is over") });
        }
        let other = banner_of(rules, has_rolled_over);
        self.warned += shown_at.map_or(0, |at| race.time.saturating_sub(at));
        let is_due = rules.limit > 0 && race.points().saturating_mul(2) >= rules.limit && self.warned < WARNS && race.time >= self.told_until;
        if is_due && !has_rolled_over && other.as_ref().is_none_or(|banner| banner.kind == BannerKind::Blue) {
            self.shown_at = Some(race.time);
            let text = format!("{} of {} incident points", race.points(), rules.limit);
            return Some(Banner { kind: BannerKind::Points, text });
        }
        other
    }
}

/// What the judge shows the driver first, if there is anything. On the roof, they have to read how to get up.
fn banner_of(rules: &RulesNow, has_rolled_over: bool) -> Option<Banner> {
    if has_rolled_over {
        return None;
    }
    let (kind, text) = match rules.flag {
        _ if rules.is_wrong_way => (BannerKind::WrongWay, String::from("Wrong way")),
        Flag::Yellow { ahead } => (BannerKind::Yellow, format!("Yellow: car in {:.0} m", (ahead / STEP).ceil().max(1.0) * STEP)),
        Flag::Blue => (BannerKind::Blue, String::from("Blue: let them past")),
        Flag::None => return None,
    };
    Some(Banner { kind, text })
}

/// What the judge has decided, and with penalties what it costs.
pub fn ruling_text(ruling: &Ruling, has_penalties: bool) -> String {
    match ruling.kind {
        // A jump can have gained less than a tenth, which costs nothing.
        Kind::Gain { seconds } if has_penalties && penalty_for(seconds) > 0 => {
            format!("You gained {seconds:.1} s off the road: {} s penalty", penalty_for(seconds))
        }
        Kind::Gain { seconds } => format!("You gained {seconds:.1} s off the road"),
        // Races don't ask the judge for this yet.
        Kind::Hit { .. } => String::from("You hit somebody from behind"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use race::{Charge, Fate, Phase};
    use session::Standing;

    fn race(time: u64, points: u32, charge: Option<Charge>) -> RaceNow {
        let own = Standing { number: 0, fate: Fate::Racing, metres: 0.0, penalty: 0, points };
        let mut race = RaceNow::new(Phase::Racing, time, 3, 0, &[own]);
        (race.rules.limit, race.rules.charge) = (19, charge);
        race
    }

    #[test]
    fn a_contact_is_told_once_and_again_if_it_gets_worse() {
        let mut told = PointsTold::default();
        let hit = |number: u32, points: u32| Some(Charge { number, time: 0, what: What::Contact { other: 4, speed: 2.0 }, points });
        let off = Some(Charge { number: 2, time: 0, what: What::Off, points: 1 });
        let mut look = |charge: Option<Charge>| told.look(&race(1, 4, charge), &[]);
        assert!(look(None).is_none());
        assert!(look(hit(1, 2)) == Some(format!("Contact with {}: 2 points", name_of(4, 0))) && look(hit(1, 2)).is_none());
        assert!(look(hit(1, 4)).is_some_and(|text| text.ends_with(": 4 points")));
        // Leaving the road has no words. A contact in its place has.
        assert!(look(off).is_none() && look(hit(2, 2)).is_some() && look(hit(3, 1)).is_some_and(|text| text.ends_with(": 1 point")));
    }

    /// On a server, others have names, and the next race begins with no points.
    #[test]
    fn on_a_server_one_race_follows_another() {
        let mut told = PointsTold::default();
        let names = [(0, String::from("Anna")), (4, String::from("Ben"))];
        let hit = |number: u32| Some(Charge { number, time: 0, what: What::Contact { other: 4, speed: 0.0 }, points: 2 });
        assert!(told.look(&race(90_000, 10, hit(1)), &names) == Some(String::from("Contact with Ben: 2 points")));
        let mut warns = |time: u64, points: u32, charge: Option<Charge>| {
            let race = race(time, points, charge);
            assert!(told.look(&race, &names).is_none());
            told.banner(&race, false).is_some()
        };
        assert!(warns(95_000, 10, hit(1)) && warns(99_990, 10, hit(1)) && warns(99_980, 10, hit(1)) && !warns(100_000, 10, hit(1)));
        assert!(!warns(0, 0, None) && warns(3_000, 10, None));
        // Whatever number a server sends.
        assert!(warns(3_010, u32::MAX, None));
        assert!(told.look(&race(9_000, 10, hit(2)), &names).is_some());
    }

    #[test]
    fn half_of_the_points_show_for_a_while_and_the_black_flag_before_all() {
        let mut told = PointsTold::default();
        let mut shown = |race: &RaceNow, has_rolled_over: bool| {
            told.look(race, &[]);
            told.banner(race, has_rolled_over).map(|banner| (banner.kind, banner.text))
        };
        assert!(shown(&race(1_000, 9, None), false).is_none());
        let half = Some((BannerKind::Points, String::from("10 of 19 incident points")));
        assert!(shown(&race(2_000, 10, None), false) == half && shown(&race(6_999, 10, None), false) == half);
        assert!(shown(&race(7_000, 10, None), false).is_none() && shown(&race(8_000, 14, None), false).is_none());
        // It waits for a yellow flag, and for a contact to be read.
        let hit = Charge { number: 1, time: 0, what: What::Contact { other: 4, speed: 4.0 }, points: 4 };
        let mut told = PointsTold::default();
        let mut waits = |time: u64, charge: Option<Charge>, flag: Flag| {
            let mut now = race(time, 10, charge);
            now.rules.flag = flag;
            told.look(&now, &[]);
            told.banner(&now, false).map(|banner| banner.kind)
        };
        assert!(waits(2_000, Some(hit), Flag::None).is_none() && waits(6_999, Some(hit), Flag::None).is_none());
        assert!(waits(7_000, Some(hit), Flag::Yellow { ahead: 90.0 }) == Some(BannerKind::Yellow));
        assert!(waits(20_000, Some(hit), Flag::None) == Some(BannerKind::Points));
        assert!(waits(24_999, Some(hit), Flag::None) == Some(BannerKind::Points) && waits(25_000, Some(hit), Flag::None).is_none());
        let mut told = PointsTold::default();
        let mut now = race(2_000, 10, None);
        told.look(&now, &[]);
        let mut kind = |change: &dyn Fn(&mut RulesNow), has_rolled_over: bool| {
            change(&mut now.rules);
            told.banner(&now, has_rolled_over).map(|banner| banner.kind)
        };
        assert!(kind(&|rules| rules.flag = Flag::Blue, false) == Some(BannerKind::Points));
        assert!(kind(&|rules| rules.flag = Flag::Yellow { ahead: 90.0 }, false) == Some(BannerKind::Yellow));
        assert!(kind(&|_| {}, true).is_none());
        assert!(kind(&|rules| (rules.is_wrong_way, rules.has_black_flag) = (true, true), true) == Some(BannerKind::Black));
    }

    #[test]
    fn the_first_flag_is_told_with_its_distance() {
        let told = |flag: Flag, is_wrong_way: bool| {
            banner_of(&RulesNow { flag, is_wrong_way, ..RulesNow::NONE }, false).map(|banner| (banner.kind, banner.text))
        };
        for (ahead, metres) in [(0.0, 50), (50.0, 50), (51.0, 100), (299.0, 300)] {
            assert!(told(Flag::Yellow { ahead }, false) == Some((BannerKind::Yellow, format!("Yellow: car in {metres} m"))));
        }
        assert!(told(Flag::Blue, false).is_some_and(|(kind, _)| kind == BannerKind::Blue));
        assert!(told(Flag::Yellow { ahead: 90.0 }, true).is_some_and(|(kind, _)| kind == BannerKind::WrongWay));
        assert!(told(Flag::None, false).is_none());
        // The notice that says how to get up needs the place.
        let rules = RulesNow { flag: Flag::Blue, is_wrong_way: true, ..RulesNow::NONE };
        assert!(banner_of(&rules, true).is_none());
    }

    #[test]
    fn what_the_judge_decides_has_tenths() {
        let told = |seconds: f64, has_penalties: bool| {
            ruling_text(&Ruling { number: 1, time: 0, car: 0, kind: Kind::Gain { seconds } }, has_penalties)
        };
        assert!(told(1.26, false) == "You gained 1.3 s off the road");
        assert!(told(1.26, true) == "You gained 1.3 s off the road: 3 s penalty");
        assert!(told(0.03, true) == "You gained 0.0 s off the road");
    }
}
