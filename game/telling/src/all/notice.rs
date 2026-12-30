//! What the game tells the driver: what the rules have to say first, and then anything else, one at a time.

use hud::{Banner, BannerKind, Hud};

/// Long enough to read a line.
pub const SHORT: f64 = 4.0;
/// For what the display shows too.
pub const BRIEF: f64 = 2.0;
/// For what one has to look up, such as a line in a file.
pub const LONG: f64 = 20.0;
/// How long a flag shows at least, in s. Some would be gone before anybody could read them.
const LEAST: f64 = 1.0;
/// How long a ruling shows, and how long it waits for its turn, in s.
const RULING: f64 = 5.0;
const WAITS: f64 = 5.0;

/// What the judge of a race has decided about the player, or a contact that gave points.
struct Ruling {
    text: String,
    /// In seconds. It waits only before it was seen.
    left: f64,
    waited: f64,
    is_seen: bool,
}

impl Ruling {
    fn new(text: String) -> Ruling {
        Ruling { text, left: RULING, waited: 0.0, is_seen: false }
    }
}

/// While the car drives, a flag comes before a ruling, and that before all others. In a pause these two wait, and the page may
/// have the rest.
pub struct Notice {
    text: Option<String>,
    /// In seconds.
    left: f64,
    /// It may make way for the next one of its kind only, and never takes the place of anything else.
    is_brief: bool,
    /// What holds until it is taken back. It shows whenever nothing else does.
    lasting: Option<String>,
    /// The one that shows, and for how long it has, in s.
    flag: Option<Banner>,
    flag_age: f64,
    /// What should show now. A lesser one waits until the other has been there for `LEAST`.
    next_flag: Option<Banner>,
    ruling: Option<Ruling>,
    /// It waits for the ruling, which may have cost seconds.
    contact: Option<Ruling>,
    is_driving: bool,
    /// Something new came that the driver has to look at.
    rings: bool,
}

impl Notice {
    pub fn new() -> Notice {
        Notice {
            text: None,
            left: 0.0,
            is_brief: false,
            lasting: None,
            flag: None,
            flag_age: 0.0,
            next_flag: None,
            ruling: None,
            contact: None,
            is_driving: false,
            rings: false,
        }
    }

    /// For a while, in place of the one before.
    pub fn show(&mut self, hud: &mut Hud, text: String, seconds: f64) {
        self.text = Some(text);
        self.left = seconds;
        self.is_brief = false;
        self.repeat(hud);
    }

    /// What another one still had to say, once this one takes its place on the same display.
    pub fn go_on(&mut self, hud: &mut Hud, before: Notice) {
        if before.text.is_some() {
            (self.text, self.left, self.is_brief) = (before.text, before.left, before.is_brief);
        }
        self.repeat(hud);
    }

    /// This text is somewhere else now. Any other one stays.
    pub fn forget(&mut self, hud: &mut Hud, text: &str) {
        if self.text.as_deref() == Some(text) {
            self.text = None;
            self.repeat(hud);
        }
    }

    /// What the driver just did, unless something else is still there to be read.
    pub fn mention(&mut self, hud: &mut Hud, text: String) {
        if self.text.is_none() || self.is_brief {
            self.show(hud, text, BRIEF);
            self.is_brief = true;
        }
    }

    /// Something that holds from now on, or `None` once it doesn't.
    pub fn hold(&mut self, hud: &mut Hud, text: Option<String>) {
        self.lasting = text;
        self.repeat(hud);
    }

    /// The flag that is shown from now on.
    pub fn fly(&mut self, hud: &mut Hud, flag: Option<Banner>) {
        self.next_flag = flag;
        self.change_flag();
        self.repeat(hud);
    }

    /// Gives whether another one shows, or none.
    fn change_flag(&mut self) -> bool {
        let is_same = rank(&self.next_flag) == rank(&self.flag);
        if !is_same && self.flag.is_some() && self.flag_age < LEAST && rank(&self.next_flag) < rank(&self.flag) {
            return false;
        }
        if !is_same {
            (self.rings, self.flag_age) = (self.next_flag.is_some(), 0.0);
        }
        self.flag = self.next_flag.clone();
        !is_same
    }

    /// A ruling, in place of the one before.
    pub fn rule(&mut self, hud: &mut Hud, text: String) {
        self.ruling = Some(Ruling::new(text));
        self.repeat(hud);
    }

    /// A contact, in place of the one before.
    pub fn touch(&mut self, hud: &mut Hud, text: String) {
        self.contact = Some(Ruling::new(text));
        self.repeat(hud);
    }

    /// Another race begins, or none.
    pub fn forget_rules(&mut self, hud: &mut Hud) {
        (self.flag, self.next_flag, self.rings) = (None, None, false);
        (self.ruling, self.contact) = (None, None);
        self.repeat(hud);
    }

    /// Whether to let the driver hear that there is something new. It says so once.
    pub fn takes_ring(&mut self) -> bool {
        std::mem::take(&mut self.rings)
    }

    /// The ruling or the contact that has its turn.
    fn turn(&self) -> Option<&Ruling> {
        self.ruling.as_ref().or(self.contact.as_ref()).filter(|_| self.is_driving && self.flag.is_none())
    }

    fn current(&self) -> Option<&str> {
        match self.turn() {
            Some(ruling) => Some(&ruling.text),
            None => self.text.as_deref().or(self.lasting.as_deref()),
        }
    }

    /// For a new display, which knows nothing yet.
    pub fn repeat(&self, hud: &mut Hud) {
        // The display leaves it out in a pause.
        hud.set_banner(self.flag.clone());
        hud.set_notice(self.current().map(String::from));
    }

    /// Once per frame.
    pub fn pass(&mut self, hud: &mut Hud, frame_time: f64, is_driving: bool) {
        if self.wait(frame_time, is_driving) {
            self.repeat(hud);
        }
    }

    /// Gives whether the display has to know.
    fn wait(&mut self, frame_time: f64, is_driving: bool) -> bool {
        let mut has_changed = self.is_driving != is_driving;
        self.is_driving = is_driving;
        if is_driving && self.flag.is_some() {
            self.flag_age += frame_time;
            has_changed |= self.change_flag();
        }
        // What the driver has just done is no news later on. The rest can still be read after a flag.
        let is_covered = is_driving && (self.flag.is_some() || self.ruling.is_some() || self.contact.is_some());
        if self.text.is_some() && (!is_covered || self.is_brief) {
            self.left -= frame_time;
            if self.left <= 0.0 {
                self.text = None;
                has_changed = true;
            }
        }
        if !is_driving {
            return has_changed;
        }
        let is_free = self.flag.is_none();
        // While a ruling shows, the contact behind it doesn't get old.
        let first = if self.ruling.is_some() { &mut self.ruling } else { &mut self.contact };
        if let Some(ruling) = first {
            if is_free {
                self.rings |= !ruling.is_seen;
                ruling.is_seen = true;
                ruling.left -= frame_time;
            } else {
                ruling.waited += frame_time;
            }
            if ruling.left <= 0.0 || ruling.waited > WAITS {
                *first = None;
                has_changed = true;
            }
        }
        has_changed
    }
}

/// Which flag comes before which.
fn rank(flag: &Option<Banner>) -> u32 {
    match flag.as_ref().map(|flag| flag.kind) {
        None => 0,
        Some(BannerKind::Blue) => 1,
        Some(BannerKind::Points) => 2,
        Some(BannerKind::Yellow) => 3,
        Some(BannerKind::WrongWay) => 4,
        Some(BannerKind::Black) => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hud::BannerKind;

    fn hud() -> Hud {
        let car = sim::info(&car_file::parse_car(include_str!("shipped/roadster.car")).unwrap());
        Hud::new(&car, tb_types::WHITE)
    }

    fn blue() -> Option<Banner> {
        Some(Banner { kind: BannerKind::Blue, text: String::from("Blue") })
    }

    /// Lets so many tenths of a second pass, and gives how often it rang.
    fn pass(notice: &mut Notice, hud: &mut Hud, tenths: u32, is_driving: bool) -> u32 {
        (0..tenths).map(|_| {
            notice.pass(hud, 0.1, is_driving);
            notice.takes_ring() as u32
        }).sum()
    }

    fn is_shown(notice: &Notice, text: &str) -> bool {
        notice.current() == Some(text)
    }

    #[test]
    fn a_ruling_waits_for_the_flag_and_goes_before_the_rest() {
        let (mut notice, hud) = (Notice::new(), &mut hud());
        notice.show(hud, String::from("other"), SHORT);
        notice.fly(hud, blue());
        assert!(pass(&mut notice, hud, 1, true) == 1);
        notice.rule(hud, String::from("ruling"));
        assert!(pass(&mut notice, hud, 40, true) == 0 && is_shown(&notice, "other"));
        // The same flag again is no news, and neither is that it goes in.
        notice.fly(hud, blue());
        notice.fly(hud, None);
        assert!(pass(&mut notice, hud, 45, true) == 1 && is_shown(&notice, "ruling"));
        assert!(pass(&mut notice, hud, 10, true) == 0 && is_shown(&notice, "other"));
        pass(&mut notice, hud, 45, true);
        assert!(notice.current().is_none());
    }

    #[test]
    fn a_short_flag_can_be_read() {
        let (mut notice, hud) = (Notice::new(), &mut hud());
        notice.fly(hud, blue());
        notice.fly(hud, None);
        assert!(pass(&mut notice, hud, 8, true) == 1 && notice.flag == blue());
        // The time in a pause doesn't count.
        pass(&mut notice, hud, 50, false);
        assert!(notice.flag == blue());
        pass(&mut notice, hud, 4, true);
        assert!(notice.flag.is_none());
        // The same one again is news then, and another race knows nothing of it.
        notice.fly(hud, blue());
        assert!(pass(&mut notice, hud, 1, true) == 1);
        notice.forget_rules(hud);
        assert!(notice.flag.is_none());
    }

    #[test]
    fn a_short_flag_can_be_read_under_another() {
        let (mut notice, hud) = (Notice::new(), &mut hud());
        let wrong = Some(Banner { kind: BannerKind::WrongWay, text: String::from("Wrong way") });
        notice.fly(hud, blue());
        assert!(pass(&mut notice, hud, 1, true) == 1);
        // It comes at once, since it comes before the other.
        notice.fly(hud, wrong.clone());
        assert!(pass(&mut notice, hud, 1, true) == 1 && notice.flag == wrong);
        notice.fly(hud, blue());
        assert!(pass(&mut notice, hud, 7, true) == 0 && notice.flag == wrong);
        assert!(pass(&mut notice, hud, 4, true) == 1 && notice.flag == blue());
    }

    #[test]
    fn a_ruling_that_waits_too_long_is_dropped() {
        let (mut notice, hud) = (Notice::new(), &mut hud());
        notice.fly(hud, blue());
        notice.rule(hud, String::from("ruling"));
        pass(&mut notice, hud, 55, true);
        notice.fly(hud, None);
        assert!(pass(&mut notice, hud, 10, true) == 0 && notice.current().is_none());
    }

    #[test]
    fn what_a_ruling_covers_can_still_be_read() {
        let (mut notice, hud) = (Notice::new(), &mut hud());
        notice.show(hud, String::from("other"), SHORT);
        notice.rule(hud, String::from("ruling"));
        pass(&mut notice, hud, 45, true);
        assert!(is_shown(&notice, "ruling"));
        // The page in a pause has the rest.
        pass(&mut notice, hud, 1, false);
        assert!(is_shown(&notice, "other"));
        pass(&mut notice, hud, 30, true);
        assert!(is_shown(&notice, "other"));
        notice.rule(hud, String::from("ruling"));
        assert!(is_shown(&notice, "ruling"));
        notice.forget_rules(hud);
        assert!(is_shown(&notice, "other"));
    }

    #[test]
    fn a_new_game_goes_on_with_what_was_said() {
        let hud = &mut hud();
        let (mut before, mut notice) = (Notice::new(), Notice::new());
        before.show(hud, String::from("before"), SHORT);
        pass(&mut before, hud, 30, true);
        notice.go_on(hud, before);
        assert!(is_shown(&notice, "before"));
        // Only for the time that was left.
        pass(&mut notice, hud, 15, true);
        assert!(notice.current().is_none());
        // What the new one says itself stays, if there was nothing before.
        notice.show(hud, String::from("new"), SHORT);
        notice.go_on(hud, Notice::new());
        assert!(is_shown(&notice, "new"));
    }

    #[test]
    fn a_contact_waits_for_the_ruling() {
        let (mut notice, hud) = (Notice::new(), &mut hud());
        notice.rule(hud, String::from("ruling"));
        assert!(pass(&mut notice, hud, 10, true) == 1);
        notice.touch(hud, String::from("contact"));
        assert!(pass(&mut notice, hud, 30, true) == 0 && is_shown(&notice, "ruling"));
        assert!(pass(&mut notice, hud, 20, true) == 1 && is_shown(&notice, "contact"));
        // Another ruling takes the turn, and the rest of the contact comes after it.
        notice.rule(hud, String::from("ruling"));
        assert!(pass(&mut notice, hud, 45, true) == 1 && is_shown(&notice, "ruling"));
        assert!(pass(&mut notice, hud, 10, true) == 0 && is_shown(&notice, "contact"));
        pass(&mut notice, hud, 45, true);
        assert!(notice.current().is_none());
    }

    #[test]
    fn rulings_wait_in_a_pause() {
        let (mut notice, hud) = (Notice::new(), &mut hud());
        notice.rule(hud, String::from("ruling"));
        assert!(pass(&mut notice, hud, 300, false) == 0 && notice.current().is_none());
        assert!(pass(&mut notice, hud, 20, true) == 1 && is_shown(&notice, "ruling"));
        pass(&mut notice, hud, 300, false);
        assert!(pass(&mut notice, hud, 20, true) == 0 && is_shown(&notice, "ruling"));
        pass(&mut notice, hud, 20, true);
        assert!(notice.current().is_none());
    }
}
