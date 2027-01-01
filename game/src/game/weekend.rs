//! The race weekend beside the session, which outlives each of its drives. The package `weekend` has the rules.

use super::*;
use ::weekend::Part;

impl Game<'_> {
    /// One with what the settings say now. Its page comes next, while the opponents drive their laps on a thread of their
    /// own. False if there can't be one, which a notice explains.
    pub fn begin_weekend(&mut self) -> bool {
        let at = match self.read_ring() {
            Ok(at) => at,
            Err(message) => {
                self.warn(format!("There can't be a race weekend: {message}"));
                return false;
            }
        };
        let seed = self.next_seed();
        let (race, new_tyres) = (race_options(self.settings.present()), new_tyres(self.settings.present()));
        let names = (0..=race.opponents).map(|number| racing::name_of(number, 0)).collect();
        let weekend = Weekend::new(names, new_tyres, seed);
        let shares = race.shares(seed);
        say(&format!("Opponents: {shares:?}"));
        let laps = self.rings[at].1.start_qualifying(&shares, new_tyres, weekend.qualifying_seed());
        self.rivals_laps = Some((Part::Qualifying, laps));
        (self.weekend, self.weekends_race) = (Some(weekend), Some((race, shares)));
        true
    }

    /// Also once more, for the same table.
    pub fn begin_practice(&mut self) {
        if let Some(weekend) = &mut self.weekend {
            weekend.begin_practice();
            self.begin_drive();
        }
    }

    pub fn begin_qualifying(&mut self) {
        if let Some(weekend) = &mut self.weekend {
            weekend.begin_qualifying();
            self.begin_drive();
        }
    }

    /// Ends what is being driven, and the car waits at the start again.
    pub fn end_part(&mut self) {
        match &mut self.weekend {
            Some(weekend) if weekend.is_qualifying() => weekend.end_qualifying(),
            Some(weekend) if weekend.is_in_practice() => {
                weekend.end_practice();
                self.say_last_part("Practice", "Practised");
            }
            _ => self.end_race_of_weekend(),
        }
        self.begin_drive();
    }

    /// Keeps who came where, if the race was driven to its end.
    pub(super) fn end_race_of_weekend(&mut self) {
        if let Some(weekend) = &mut self.weekend {
            weekend.end_race(self.race.as_ref(), self.race.as_ref().map(rows).unwrap_or_default());
        }
    }

    /// The opponents stop too, if they are still driving.
    pub fn end_weekend(&mut self) {
        (self.weekend, self.weekends_race, self.rivals_laps) = (None, None, None);
    }

    /// Of the race of the weekend, as it was when that began.
    pub fn laps_of_weekend(&self) -> u32 {
        self.weekends_race.as_ref().map_or(0, |(race, _)| race.laps)
    }

    /// Whether the player drives in the practice of a weekend, also in an exercise.
    pub fn is_in_practice(&self) -> bool {
        self.weekend.as_ref().is_some_and(|weekend| weekend.is_in_practice())
    }

    /// Whether a weekend allows no exercises now.
    pub fn is_past_practice(&self) -> bool {
        self.weekend.is_some() && !self.is_in_practice()
    }

    pub fn is_qualifying(&self) -> bool {
        self.weekend.as_ref().is_some_and(|weekend| weekend.is_qualifying())
    }

    /// Whether going back to the start costs a lap of qualifying.
    pub fn is_on_a_lap(&self) -> bool {
        self.weekend.as_ref().is_some_and(|weekend| weekend.is_on_a_lap())
    }

    /// Whether there is a weekend whose end somebody would regret.
    pub fn is_weekend_on(&self) -> bool {
        self.weekend.as_ref().is_some_and(|weekend| weekend.would_be_missed(self.race.as_ref()))
    }

    /// Whether qualifying is over by itself. A script goes on to the race, which needs the opponents' laps.
    pub fn has_qualified(&self) -> bool {
        let is_script = self.options.script.is_some();
        self.weekend.as_ref().is_some_and(|weekend| weekend.has_qualified() && !(is_script && weekend.why_no_race().is_some()))
    }

    /// The seconds are those of this frame, and count if the car drives.
    pub(super) fn follow_weekend(&mut self, frame_time: f64, is_driving: bool) {
        let Some(weekend) = &mut self.weekend else { return };
        weekend.hear(&self.notes);
        if is_driving {
            weekend.pass(frame_time);
        }
        // A fast drive would else go on at another time each time.
        let waits = self.options.is_fast && weekend.has_qualified();
        // Nobody sees those of practice any more once qualifying has begun.
        self.rivals_laps.take_if(|(part, _)| *part == Part::Practice && !weekend.is_practice_open());
        if let Some((part, laps)) = self.rivals_laps.take_if(|(_, laps)| waits || laps.is_done()) {
            let driven = laps.driven().map_err(|message| complain(&format!("the opponents' laps are lost: {message}")));
            match part {
                Part::Practice => weekend.take_practised(driven.ok()),
                _ => weekend.take_driven(driven.ok()),
            }
        }
        if self.rivals_laps.is_none() && weekend.wants_practised() {
            let (new_tyres, seed) = (weekend.new_tyres, weekend.practice_seed());
            self.rivals_laps = self.start_practice(new_tyres, seed).map(|laps| (Part::Practice, laps));
            if self.rivals_laps.is_none() {
                self.weekend.as_mut().map(|weekend| weekend.take_practised(None));
            }
        }
    }

    /// The opponents' laps of practice, on the thread that those of qualifying had.
    fn start_practice(&mut self, new_tyres: NewTyres, seed: u64) -> Option<Qualifying> {
        let at = self.read_ring().ok()?;
        let (_, shares) = self.weekends_race.as_ref()?;
        Some(self.rings[at].1.start_qualifying(shares, new_tyres, seed))
    }

    /// The new tyres of the next drive, which a weekend fixes as it begins.
    pub(super) fn next_tyres(&self) -> NewTyres {
        self.weekend.as_ref().map_or(new_tyres(self.settings.present()), |weekend| weekend.new_tyres)
    }

    /// The table of this part if it was the last one, for tests.
    pub(super) fn say_last_part(&self, part: &str, what: &str) {
        let last = self.weekend.as_ref().and_then(|weekend| weekend.last_part());
        for (name, time) in last.filter(|(name, _)| *name == part).map(|(_, rows)| rows).unwrap_or_default() {
            say(&format!("{what}: {name}: {time}"));
        }
    }
}

/// Who races and from where, by what the recording says.
pub(super) fn say_grid(header: &Header) {
    let shares: Vec<f64> = header.places.iter().filter_map(|place| if let Seating::Driver(share) = place { Some(*share) } else { None }).collect();
    say(&format!("Opponents: {shares:?}"));
    say(&format!("Grid: {:?}", header.grid));
}
