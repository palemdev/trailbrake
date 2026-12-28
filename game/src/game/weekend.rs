//! The race weekend beside the session, which outlives each of its drives. The package `weekend` has the rules.

use super::*;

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
        self.rivals_laps = Some(self.rings[at].1.start_qualifying(&shares, new_tyres, weekend.qualifying_seed()));
        (self.weekend, self.weekends_race) = (Some(weekend), Some((race, shares)));
        true
    }

    pub fn begin_qualifying(&mut self) {
        if let Some(weekend) = &mut self.weekend {
            weekend.begin_qualifying();
            self.begin_drive();
        }
    }

    /// Ends what is being driven, and the car waits at the start again.
    pub fn end_part(&mut self) {
        if self.is_qualifying() {
            self.weekend.as_mut().map(|weekend| weekend.end_qualifying());
        } else {
            self.end_race_of_weekend();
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
        let Some(laps) = self.rivals_laps.take_if(|laps| waits || laps.is_done()) else { return };
        let driven = laps.driven().map_err(|message| complain(&format!("the opponents' laps are lost: {message}")));
        weekend.take_driven(driven.ok());
    }

    /// The new tyres of the next drive, which a weekend fixes as it begins.
    pub(super) fn next_tyres(&self) -> NewTyres {
        self.weekend.as_ref().map_or(new_tyres(self.settings.present()), |weekend| weekend.new_tyres)
    }

    /// The table of qualifying, for tests.
    pub(super) fn say_who_qualified(&self) {
        if let Some(("Qualifying", rows)) = self.weekend.as_ref().and_then(|weekend| weekend.last_part()) {
            for (name, time) in rows {
                say(&format!("Qualified: {name}: {time}"));
            }
        }
    }
}

/// Who races and from where, by what the recording says.
pub(super) fn say_grid(header: &Header) {
    let shares: Vec<f64> = header.places.iter().filter_map(|place| if let Seating::Driver(share) = place { Some(*share) } else { None }).collect();
    say(&format!("Opponents: {shares:?}"));
    say(&format!("Grid: {:?}", header.grid));
}
