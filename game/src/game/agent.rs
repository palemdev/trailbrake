//! What `training` needs of the game for exercises: those of the player's own AI agent, and the same one faster or slower.

use super::Game;
use crate::files::stem;
use crate::practice::{self, About, Them};

use crate::say;
use crate::starts::{Ground, Usual};
use coach::{Course, Goal, Miss, Now, Shelf, Within};
use exercise::End;
use laps::{Laps, Stretch};
use pages::Wanted;
use replay::{CarFile, Recording};
use session::{ExerciseNow, Lesson, NewTyres, NoLesson, Note, PracticeNote, Spot};
use settings::Setting;
use store::Store;
use tb_types::{Snapshot, KMH_PER_M_S};
use telling::notice::LONG;
use training::{Briefing, Host, MadeFor, Search, Gaze, Told, Trainer, Why};

/// What "Faster" and "Slower" change at the start of an exercise, in m/s: 5 km/h, or 3 mph.
const STEPS: [f64; 2] = [5.0 / KMH_PER_M_S, 3.0 * 1.609344 / KMH_PER_M_S];

impl Host for Game<'_> {
    fn practise(&mut self, lesson: Lesson) {
        self.session.practise_lesson(lesson);
    }

    fn practise_next(&mut self, lesson: Lesson) {
        self.session.practise_next(lesson);
    }

    fn drop_next(&mut self, number: u32) {
        self.session.drop_next(number);
    }

    fn show(&mut self, text: String, seconds: f64) {
        self.notice.show(self.painter.hud(), text, seconds);
    }

    fn log(&mut self, text: &str) {
        say(text);
    }

    fn laps(&mut self) -> (&mut Laps, &Store) {
        (&mut self.laps, &self.store)
    }

    fn search_for(&self, lap: &str, from: Spot, to: Spot) -> Option<Search> {
        self.search(Wanted { lap: Some(String::from(lap)), from, to })
    }

    fn ground(&self) -> Option<Ground> {
        let (track, track_path) = (self.painter.track().clone()?, self.options.track.clone()?);
        Some(Ground { track, track_path, car_path: String::from(self.options.garage.path(self.car)), car: self.setups.dressed().text })
    }

    fn usual(&self) -> Usual {
        Usual {
            bare_car: self.setups.dressed().own,
            setup: self.setups.on().clone(),
            setups: self.setups.all(),
            aids: self.aids(),
            is_automatic: self.settings.present().is_on(Setting::Automatic),
            has_cold_tyres: self.next_tyres() == NewTyres::Cold,
        }
    }

    fn made_for(&self, is_set: bool) -> MadeFor {
        let set = is_set.then(|| {
            let settings = self.settings.present();
            (self.setups.on().clone(), self.aids(), settings.is_on(Setting::Automatic), self.next_tyres() == NewTyres::Cold)
        });
        MadeFor { car: (self.car_name(), self.laps.last_car().number), set }
    }

    fn is_changing(&self) -> bool {
        Game::is_changing(self)
    }

    fn corners(&self, start: f64, length: f64) -> Vec<Within> {
        coach::corners_within(&self.corners, start, length, self.track_length())
    }

    fn stretches(&self, attempt: u32, borders: &[f64]) -> Option<(Vec<Stretch>, Vec<Stretch>)> {
        self.laps.stretches(attempt, borders)
    }

    fn verdict(&self, goal: Option<(&Goal, Option<Miss>)>, them: Them, corners: Vec<String>) -> Option<String> {
        self.diary.verdict(&About { goal, them, corners, round: 0.0, is_mph: self.is_mph() })
    }

    fn is_reviewing(&self) -> bool {
        self.is_reviewing
    }

    fn gaze(&self) -> Gaze {
        self.gaze
    }

    fn sheets(&self, page: &coach::Page) -> usize {
        chart::sheets(&self.painter.canvas((1920, 1080)), &pages::coach::board(page))
    }

    fn has_no_exercises(&self) -> bool {
        self.is_race || self.is_show || self.is_online || self.is_past_practice() || self.first.is_some()
    }

    fn is_mph(&self) -> bool {
        Game::is_mph(self)
    }

    fn is_fast(&self) -> bool {
        self.options.is_fast
    }
}

impl Game<'_> {
    fn car_name(&self) -> String {
        String::from(stem(self.options.garage.path(self.car)))
    }

    /// Lets the trainer work with the rest of the game. It is there again afterwards.
    pub(super) fn train<T>(&mut self, work: impl FnOnce(&mut Trainer, &mut Self) -> T) -> Option<T> {
        let mut trainer = self.trainer.take()?;
        let done = work(&mut trainer, self);
        self.trainer = Some(trainer);
        Some(done)
    }

    /// Once per frame, after the notes.
    pub(super) fn follow_agent(&mut self, seconds: f64) {
        let now = Now {
            time: recording::seconds_since_1970(),
            program: self.label.program.clone(),
            track: self.label.track_name.clone(),
            car: self.car_name(),
            weather: self.options.weather,
            is_mph: self.is_mph(),
            is_agent_on: self.settings.present().is_on(Setting::Agent),
            running: None,
        };
        self.train(|trainer, game| trainer.follow(game, seconds, now));
    }

    /// What the session's notes say of exercises.
    pub(super) fn notice_practice(&mut self, latest: &Snapshot) {
        let notes = std::mem::take(&mut self.notes);
        let is_first = self.is_first_drive();
        let about = || notes.iter().filter_map(|note| if let Note::Practice(note) = note { Some(note) } else { None });
        for note in about() {
            self.diary.hear(note);
            say(&practice::line_of(note));
            self.hides_end &= !matches!(note, PracticeNote::Made(..));
            let is_known = is_first || *note == PracticeNote::Ended && std::mem::take(&mut self.hides_end);
            if let Some(text) = practice::notice_of(note).filter(|_| !is_known) {
                self.notice.show(self.painter.hud(), text, super::SHORT);
            }
        }
        let now = self.practice;
        if is_first {
            self.follow_first(&about().copied().collect::<Vec<PracticeNote>>(), latest);
        } else {
            self.train(|trainer, game| trainer.pass(game, about(), &now));
        }
        // What to do has been read, and the review comes in a moment.
        if about().any(|note| matches!(note, PracticeNote::Attempt(outcome) if outcome.end != End::Restarted)) {
            self.clear_notice(true);
        }
        self.notes = notes;
    }

    /// The exercise is to begin a little faster or slower, from one of the next attempts on.
    pub fn start_faster(&mut self, is_faster: bool) {
        let step = STEPS[usize::from(self.is_mph())];
        self.train(|trainer, game| trainer.faster(game, if is_faster { step } else { -step }));
    }

    /// The same by a key or button, whose driver sees no page.
    pub(super) fn start_faster_unseen(&mut self, is_faster: bool) {
        self.start_faster(is_faster);
        if let Some((_, Some(next))) = self.start_speeds() {
            let text = format!("It will begin at {}, once the computer's driver has got there", practice::speed_text(next, self.is_mph()));
            self.notice.show(self.painter.hud(), text, super::SHORT);
        }
    }

    pub fn trainer(&self) -> Option<&Trainer> {
        self.trainer.as_ref()
    }

    /// The pages that the agent has made.
    pub fn shelf(&self) -> Option<&Shelf> {
        self.trainer()?.shelf()
    }

    pub fn read_page(&mut self, number: u32) {
        self.train(|trainer, game| trainer.read_page(game, number));
    }

    pub fn is_mph(&self) -> bool {
        self.settings.present().choice(Setting::SpeedUnit) == 1
    }

    fn track_length(&self) -> f64 {
        self.painter.track().as_ref().map_or(0.0, |track| track.info().length)
    }

    /// For the display of the exercise that is on.
    pub(super) fn about(&self, now: &ExerciseNow) -> About<'_> {
        let round = self.track_length();
        let corners = coach::corners_within(&self.corners, now.start.place.distance, now.length, round);
        About {
            goal: self.trainer().and_then(|trainer| trainer.goal()),
            them: self.trainer().map_or(Them::FirstDrive, |trainer| trainer.them()),
            corners: corners.into_iter().map(|corner| corner.name).collect(),
            round,
            is_mph: self.is_mph(),
        }
    }

    /// The review that is to open now, if there is one, and whether nobody asked for it.
    pub fn takes_review(&mut self) -> Option<bool> {
        let trainer = self.trainer.as_mut()?;
        if !trainer.takes_review() {
            return None;
        }
        trainer.review().map(|review| review.why != Why::Asked)
    }

    pub(super) fn ask_for_review(&mut self) {
        self.train(|trainer, game| trainer.ask_for_review(game));
    }

    pub fn open_review(&mut self) {
        self.train(|trainer, _| trainer.open_review());
    }

    /// A page of the coach's or a review opens, which says the same itself. `has_words` if that goes for what the coach has said too.
    pub fn clear_notice(&mut self, has_words: bool) {
        if let Some(text) = self.train(|trainer, _| trainer.take_told(has_words)).flatten() {
            self.notice.forget(self.painter.hud(), &text);
        }
    }

    /// What the player reads before an exercise of the coach's, if that is to open now.
    pub fn take_briefing(&mut self) -> Option<Briefing> {
        self.train(|trainer, game| trainer.take_briefing(game)).flatten()
    }

    pub fn close_briefing(&mut self) {
        self.train(|trainer, game| trainer.close_briefing(game));
    }

    /// On to the next exercise of the agent's set.
    pub fn next_exercise(&mut self) {
        self.train(|trainer, game| trainer.go_on(game));
    }

    pub fn start_speeds(&self) -> Option<(f64, Option<f64>)> {
        self.trainer.as_ref()?.start_speeds()
    }

    /// The exercise that waits for the player's button.
    pub fn agents_exercise(&self) -> Option<&Told> {
        self.trainer.as_ref()?.agents_exercise()
    }

    pub fn agents_present(&self) -> Option<&Course> {
        self.trainer.as_ref()?.agents_present()
    }

    /// The player's button. False if there is none now, and then a notice says so.
    pub fn begin_agents_exercise(&mut self) -> bool {
        self.train(|trainer, game| trainer.begin_agents(game)).unwrap_or(false)
    }

    /// Looks for an exercise in the recording of what a page shows. `take_lesson` says what came of it.
    pub fn look_for(&mut self, wanted: Wanted) {
        if let Some(search) = self.search(wanted) {
            self.search = Some(search);
        }
    }

    fn search(&self, wanted: Wanted) -> Option<Search> {
        let track = self.painter.track().clone()?;
        let path = match &wanted.lap {
            None => self.writer.as_ref().and_then(|writer| writer.path()),
            Some(name) => {
                let time = self.laps.list().lines.iter().find(|line| line.name == *name).map(|line| line.time);
                let folder = self.options.recordings.as_ref();
                folder.zip(time).and_then(|(folder, time)| recording::drive_at(folder, &self.label.track_name, time))
            }
        };
        let (hash, weather, car) = (self.label.track.hash, self.label.weather, self.laps.last_car().number);
        Some(Search::new(car, move |is_wanted| {
            let bytes = path.and_then(|path| std::fs::read(&path).ok());
            let Some(recording) = bytes.and_then(|bytes| Recording::open(bytes).ok()) else { return Err(NoLesson::NotThere) };
            let suits = |file: &CarFile| laps::number_of_car(file.text(), weather) == car;
            Lesson::find(recording, hash, track, (&wanted.from, &wanted.to), suits, is_wanted)
        }))
    }

    /// `None` while the game still looks for it, or if nobody wants one. The exercise begins once no page is open any more.
    pub fn take_lesson(&mut self) -> Option<Result<(), String>> {
        let search = self.search.take_if(|search| search.is_done())?;
        let is_other_car = Game::is_changing(self) || search.car != self.laps.last_car().number;
        Some(match search.take() {
            Ok(Ok(_)) if is_other_car => Err(String::from("The car or the track has just changed. Choose the end once more.")),
            Ok(Ok(lesson)) => {
                self.train(|trainer, game| trainer.begin_found(game, lesson));
                let text = String::from("The car has the setup and the driving aids of that drive until the exercise is over");
                self.notice.show(self.painter.hud(), text, LONG);
                Ok(())
            }
            Ok(Err(reason)) => {
                say(&format!("Exercise: {reason:?}"));
                Err(String::from(practice::why_not(reason)))
            }
            Err(message) => {
                crate::complain(&message);
                Err(String::from("This can't be practised, since its recording can't be read."))
            }
        })
    }

    pub fn forget_lesson(&mut self) {
        self.search = None;
    }
}
