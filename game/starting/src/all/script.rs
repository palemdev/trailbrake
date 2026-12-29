//! Drivers for tests, in place of the devices.

use input::{Filter, Motion};
use math::clamp;
use tb_types::{CarInfo, Command, RawInput, Snapshot, Source};
use track::Track;

/// The scripts start over after this many seconds.
const ROUND: f64 = 24.0;
/// For `Script::Lap`, in m/s and m/s^2. The car could do about 12 in both.
const TOP_SPEED: f64 = 55.0;
const CORNERING: f64 = 4.0;
const BRAKING: f64 = 4.0;
/// Between two shifts.
const SHIFT_PAUSE: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Script {
    /// Launches, shifts up through the gears, brakes, turns left and right, and stops. Then comes a reset and a pause.
    Drive,
    /// The same with a reset, a pause or another camera every few frames.
    Restless,
    /// Every way in which a run goes on elsewhere or stops, in the order of `LIFECYCLE`.
    Lifecycle,
    /// Switches ABS and traction control at every kind of moment, in the order of `AIDS`.
    Aids,
    /// Heats the tyres under full throttle and full brakes, and has them changed or kept, in the order of `TYRES`.
    Tyres,
    /// Reads the car's file and its model again every few seconds, in the order of `MODELS`.
    Models,
    /// Follows the middle of the track, well below the limit, and lets the car shift by itself. The others shift by hand.
    Lap,
    /// Laps in which something happens, in the order of `GHOST`. It drives like `Lap`.
    Ghost,
    /// An exercise and all that can happen in it, in the order of `PRACTICE`, and then a lap. It drives like `Lap`.
    Practice,
    /// For a race on `simlab/race/narrow.track`: goes backwards at the start, waits until the others come round, and cuts
    /// across to the other straight.
    Rules,
    /// For a race on a track between walls: drives into whoever is ahead without braking, and then from wall to wall.
    Rough,
}

impl Script {
    /// The others do as well on the plane.
    pub fn follows_track(self) -> bool {
        matches!(self, Script::Lap | Script::Ghost | Script::Practice | Script::Rules | Script::Rough)
    }

    pub fn named(name: &str) -> Option<Script> {
        match name {
            "drive" => Some(Script::Drive),
            "restless" => Some(Script::Restless),
            "lifecycle" => Some(Script::Lifecycle),
            "aids" => Some(Script::Aids),
            "tyres" => Some(Script::Tyres),
            "models" => Some(Script::Models),
            "lap" => Some(Script::Lap),
            "ghost" => Some(Script::Ghost),
            "practice" => Some(Script::Practice),
            "rules" => Some(Script::Rules),
            "rough" => Some(Script::Rough),
            _ => None,
        }
    }
}

/// What a script can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trick {
    Do(Command),
    /// No device can ask for this yet.
    Recover,
    /// As the pause does.
    EndPractice,
    Fault,
}

/// How far `Script::Rough` turns the stick away from the middle of the road.
const SWERVE: f64 = 0.4;
/// Until when it goes for the others, in s.
const RAMS: f64 = 11.0;

const DRIVE: [(f64, Trick); 4] = [
    (5.0, Trick::Do(Command::NextCamera)),
    (22.0, Trick::Do(Command::Reset)),
    (23.0, Trick::Do(Command::TogglePause)),
    (23.5, Trick::Do(Command::TogglePause)),
];

/// `game/check.sh` changes the car's file between the reloads, and expects just these jumps.
const LIFECYCLE: [(f64, Trick); 16] = [
    (2.0, Trick::Recover),
    (4.0, Trick::Do(Command::ReloadCar)),
    (6.0, Trick::Do(Command::Reset)),
    (8.0, Trick::Do(Command::ReloadCar)),
    (9.0, Trick::Fault),
    (10.0, Trick::Fault),
    (11.0, Trick::Fault),
    // The third fault ended the run, and none of these goes on.
    (11.5, Trick::Do(Command::TogglePause)),
    (12.0, Trick::Recover),
    (12.5, Trick::Do(Command::Reset)),
    (14.0, Trick::Do(Command::TogglePause)),
    (14.5, Trick::Do(Command::ReloadCar)),
    (15.5, Trick::Do(Command::Reset)),
    (16.0, Trick::Do(Command::TogglePause)),
    // Two at once, of which the reset counts.
    (18.0, Trick::Recover),
    (18.0, Trick::Do(Command::Reset)),
];

/// The driver brakes fully from 3 to 4.5 s, and so on every 5 s, so that it shows whether ABS is on. `game/check.sh`
/// looks for that in the recording. It also changes the car's file: the first reload finds a good one, and the second a
/// broken one.
const AIDS: [(f64, Trick); 27] = [
    (1.0, Trick::Do(Command::ToggleTractionControl)),
    // While braking.
    (3.4, Trick::Do(Command::ToggleAbs)),
    (3.9, Trick::Do(Command::ToggleAbs)),
    // Twice in one frame is nothing.
    (5.5, Trick::Do(Command::ToggleAbs)),
    (5.5, Trick::Do(Command::ToggleAbs)),
    (6.0, Trick::Do(Command::TogglePause)),
    (6.2, Trick::Do(Command::ToggleAbs)),
    (6.4, Trick::Do(Command::ToggleTractionControl)),
    (6.6, Trick::Do(Command::ToggleTractionControl)),
    (6.8, Trick::Do(Command::TogglePause)),
    (8.6, Trick::Do(Command::ToggleAbs)),
    // Together with a reset, before it and after it.
    (9.7, Trick::Do(Command::ToggleAbs)),
    (9.7, Trick::Do(Command::Reset)),
    (9.7, Trick::Do(Command::ToggleTractionControl)),
    (13.8, Trick::Do(Command::ToggleAbs)),
    // Together with a reload, and while the file is read.
    (15.0, Trick::Do(Command::ReloadCar)),
    (15.0, Trick::Do(Command::ToggleTractionControl)),
    (15.02, Trick::Do(Command::ToggleAbs)),
    (18.8, Trick::Do(Command::ToggleAbs)),
    (20.0, Trick::Do(Command::ToggleAbs)),
    (20.0, Trick::Do(Command::ReloadCar)),
    (20.02, Trick::Do(Command::ToggleTractionControl)),
    (20.5, Trick::Fault),
    (20.5, Trick::Do(Command::ToggleTractionControl)),
    (23.5, Trick::Do(Command::ToggleAbs)),
    (23.8, Trick::Do(Command::ToggleTractionControl)),
    (23.8, Trick::Do(Command::ToggleTractionControl)),
];

/// `game/check.sh` starts without ABS and traction control on cold tyres, and looks at them in the recording around each
/// of these.
const TYRES: [(f64, Trick); 8] = [
    (4.0, Trick::Recover),
    (6.0, Trick::Fault),
    (8.0, Trick::Do(Command::TogglePause)),
    (8.2, Trick::Recover),
    (8.4, Trick::Do(Command::TogglePause)),
    (10.0, Trick::Do(Command::ReloadCar)),
    // The file is broken then.
    (14.0, Trick::Do(Command::ReloadCar)),
    (16.0, Trick::Do(Command::Reset)),
];

/// `game/check.sh` changes the files before each of these.
const MODELS: [(f64, Trick); 5] = [
    (3.0, Trick::Do(Command::ReloadCar)),
    (6.0, Trick::Do(Command::ReloadCar)),
    (9.0, Trick::Do(Command::ReloadCar)),
    (12.0, Trick::Do(Command::ReloadCar)),
    (15.0, Trick::Do(Command::ReloadCar)),
];

/// After how many times over the line, and how far from it in m. `game/check.sh` has a small ring for this, starts with
/// `--compare`, and expects just these laps and ghosts. On the third lap, the car also leaves the track.
const GHOST: [(u32, f64, Trick); 5] = [
    (2, 60.0, Trick::Do(Command::TogglePause)),
    (4, 60.0, Trick::Recover),
    (5, 60.0, Trick::Do(Command::Reset)),
    (6, 60.0, Trick::Do(Command::ReloadCar)),
    (8, 60.0, Trick::Do(Command::ReloadCar)),
];
const STRAY_LAP: u32 = 3;
/// Between these places of that lap in m, it drives so far to the left of the centreline.
const STRAY: (f64, f64, f64) = (40.0, 70.0, 9.0);
/// How long the pause takes, in seconds.
const GHOST_PAUSE: f64 = 0.5;

/// When in s from the beginning of the drive, on the same ring. `game/check.sh` expects just what comes of these.
const PRACTICE: [(f64, Trick); 11] = [
    (8.0, Trick::Do(Command::Practise)),
    (12.0, Trick::Do(Command::Practise)),
    // The first attempt is done, and the car leaves the track in the second. The third one is given up.
    (33.0, Trick::Recover),
    // While the driver has the car, and then in a lead-in.
    (37.0, Trick::Do(Command::TogglePause)),
    (37.5, Trick::Do(Command::TogglePause)),
    (38.1, Trick::Do(Command::Practise)),
    // During an exercise that means "Faster", which counts after that attempt.
    (38.2, Trick::Do(Command::ToggleTractionControl)),
    (42.5, Trick::Do(Command::TogglePause)),
    (43.0, Trick::Do(Command::TogglePause)),
    (47.0, Trick::EndPractice),
    // There is no exercise any more, so this one holds.
    (48.0, Trick::Do(Command::ToggleAbs)),
];
const PRACTICE_STRAY: (f64, f64) = (24.5, 27.5);

/// In s: when it goes into reverse, drives backwards, brakes, is in first gear again and drives forwards, waits, and drives
/// off.
const REVERSES: (f64, f64, f64, f64, f64, f64) = (9.0, 10.0, 13.0, 15.0, 17.0, 78.0);
/// Where it turns left until it is on the other straight, in m from the line.
const CUT: (f64, f64) = (20.0, 600.0);

pub struct Driver {
    script: Script,
    /// For `Lap` and `Ghost`.
    track: Option<Track>,
    /// Seconds up to the last frame.
    before: f64,
    frames: u64,
    raw: RawInput,
    shifted_at: f64,
    /// For `Ghost`: how often the car went over the line, where it was last, how many of the tricks are done, and since when
    /// it pauses.
    crossings: u32,
    distance: f64,
    done: usize,
    paused_at: Option<f64>,
}

impl Driver {
    pub fn new(script: Script, track: Option<Track>) -> Driver {
        let raw = RawInput { source: Source::Gamepad, is_automatic: script.follows_track(), ..RawInput::NONE };
        Driver {
            script,
            track,
            before: 0.0,
            frames: 0,
            raw,
            shifted_at: 0.0,
            crossings: 0,
            distance: 0.0,
            done: 0,
            paused_at: None,
        }
    }

    /// What the driver does `seconds` after the start, going by what the car did last.
    pub fn next(&mut self, seconds: f64, latest: &Snapshot, car: &CarInfo, tricks: &mut Vec<Trick>) -> RawInput {
        let phase = seconds % ROUND;
        (self.raw.steering, self.raw.throttle, self.raw.brake) = if self.script == Script::Rules {
            self.wait_and_cut(seconds, latest, car)
        } else if self.script == Script::Rough {
            self.drive_roughly(seconds, latest, car)
        } else if self.script.follows_track() {
            self.follow(latest, car)
        } else if matches!(self.script, Script::Aids | Script::Tyres) {
            let moment = phase % 5.0;
            let is_braking = moment >= 3.0 && moment < 4.5;
            (0.0, if moment < 3.0 { 1.0 } else { 0.0 }, if is_braking { 1.0 } else { 0.0 })
        } else if phase < 10.0 {
            (0.0, 1.0, 0.0)
        } else if phase < 12.0 {
            (0.0, 0.0, 0.7)
        } else if phase < 15.0 {
            (0.4, 0.4, 0.0)
        } else if phase < 18.0 {
            (-0.4, 0.4, 0.0)
        } else {
            (0.0, 0.0, 0.8)
        };
        self.shift(seconds, latest, car);
        match self.script {
            Script::Drive => self.play(&DRIVE, seconds, tricks),
            Script::Lifecycle => self.play(&LIFECYCLE, seconds, tricks),
            Script::Aids => self.play(&AIDS, seconds, tricks),
            Script::Tyres => self.play(&TYRES, seconds, tricks),
            Script::Models => self.play(&MODELS, seconds, tricks),
            Script::Restless => match self.frames % 40 {
                10 | 17 => tricks.push(Trick::Do(Command::TogglePause)),
                25 => tricks.push(Trick::Do(Command::NextCamera)),
                33 => tricks.push(Trick::Do(Command::Reset)),
                _ => {}
            },
            Script::Lap | Script::Rules | Script::Rough => {}
            Script::Ghost => self.play_ghost(seconds, latest, tricks),
            Script::Practice => {
                let is_due = |at: f64| self.before < at && at <= seconds;
                tricks.extend(PRACTICE.iter().filter(|(at, _)| is_due(*at)).map(|(_, trick)| *trick));
            }
        }
        self.before = seconds;
        self.frames += 1;
        self.raw
    }

    /// The tricks whose time in this round came since the last frame.
    fn play(&self, list: &[(f64, Trick)], seconds: f64, tricks: &mut Vec<Trick>) {
        for (at, trick) in list {
            let due = seconds - seconds % ROUND + at;
            if self.before < due && due <= seconds {
                tricks.push(*trick);
            }
        }
    }

    fn play_ghost(&mut self, seconds: f64, latest: &Snapshot, tricks: &mut Vec<Trick>) {
        let (Some(track), Some(place)) = (&self.track, &latest.place) else { return };
        // A reset goes back over the line, which isn't half the track.
        if place.distance < self.distance - 0.5 * track.info().length {
            self.crossings += 1;
        }
        self.distance = place.distance;
        if let Some(since) = self.paused_at {
            if seconds - since > GHOST_PAUSE {
                self.paused_at = None;
                tricks.push(Trick::Do(Command::TogglePause));
            }
            return;
        }
        if let Some((crossings, distance, trick)) = GHOST.get(self.done) {
            if self.crossings == *crossings && place.distance > *distance {
                self.done += 1;
                tricks.push(*trick);
                if *trick == Trick::Do(Command::TogglePause) {
                    self.paused_at = Some(seconds);
                }
            }
        }
    }

    fn drive_roughly(&self, seconds: f64, latest: &Snapshot, car: &CarInfo) -> (f64, f64, f64) {
        // Into whoever is ahead, and then from one side of the road to the other.
        let swerve = match seconds % 6.0 {
            _ if seconds < RAMS => 0.0,
            0.0..3.0 => SWERVE,
            _ => -SWERVE,
        };
        (clamp(self.follow(latest, car).0 + swerve, -1.0, 1.0), 1.0, 0.0)
    }

    fn wait_and_cut(&mut self, seconds: f64, latest: &Snapshot, car: &CarInfo) -> (f64, f64, f64) {
        let (shifts, drives, brakes, is_back, waits, leaves) = REVERSES;
        let is_due = |at: f64| self.before < at && at <= seconds;
        // Over neutral.
        let (down, up) = (is_due(shifts) || is_due(shifts + 0.5), is_due(is_back - 0.5) || is_due(is_back));
        self.raw.shift_down = self.raw.shift_down.wrapping_add(down as u32);
        self.raw.shift_up = self.raw.shift_up.wrapping_add(up as u32);
        let cuts = latest.place.is_some_and(|place| place.distance > CUT.0 && place.distance < CUT.1);
        match seconds {
            _ if seconds < drives => (0.0, 0.0, 0.0),
            _ if seconds < brakes => (0.0, 0.5, 0.0),
            _ if seconds < is_back => (0.0, 0.0, 1.0),
            _ if seconds < waits => (0.0, 0.3, 0.0),
            _ if seconds < leaves => (0.0, 0.0, 1.0),
            // Slowly enough for a tight bend.
            _ if cuts => (1.0, if latest.body.velocity.length() < 9.0 { 0.5 } else { 0.0 }, 0.0),
            _ => {
                let (steering, throttle, brake) = self.follow(latest, car);
                let is_near = latest.place.is_some_and(|place| place.distance < CUT.0);
                (steering, if is_near && latest.body.velocity.length() > 9.0 { 0.0 } else { throttle }, brake)
            }
        }
    }

    /// Steering, throttle and brake towards a point of the centreline ahead.
    fn follow(&self, latest: &Snapshot, car: &CarInfo) -> (f64, f64, f64) {
        let (Some(track), Some(place)) = (&self.track, &latest.place) else { return (0.0, 0.0, 0.5) };
        let body = &latest.body;
        let speed = body.velocity.length();
        let ahead = track.centre(place.distance + 5.0 + 0.5 * speed);
        let (from, to, aside) = STRAY;
        let strays = match self.script {
            Script::Ghost => self.crossings == STRAY_LAP && place.distance > from && place.distance < to,
            Script::Practice => self.before > PRACTICE_STRAY.0 && self.before < PRACTICE_STRAY.1,
            _ => false,
        };
        let goal = if strays { ahead.position + ahead.left * aside } else { ahead.position };
        let way = body.orientation.inverse().rotate(goal - body.position);
        // The circle through the car and the goal, along the car.
        let angle = (2.0 * car.wheelbase() * way.y / way.dot(way).max(1.0)).atan();
        let steering = stick_for(angle / car.steering_lock, latest, car);

        // What the corners ahead allow, and the way there for braking.
        let mut most: f64 = TOP_SPEED;
        for step in 0..30 {
            let way = 5.0 * step as f64;
            let curvature = track.centre(place.distance + way).curvature.abs();
            most = most.min((CORNERING / curvature.max(1e-6) + 2.0 * BRAKING * way).sqrt());
        }
        // The rear tyres hold the car in the corner too.
        let cornering = speed * latest.body.angular_velocity.z.abs();
        let throttle = 0.7 * clamp(1.0 - cornering / (2.0 * CORNERING), 0.2, 1.0);
        (steering, clamp(0.3 * (most - speed), 0.0, throttle), clamp(0.3 * (speed - most), 0.0, 0.6))
    }

    fn shift(&mut self, seconds: f64, latest: &Snapshot, car: &CarInfo) {
        if self.raw.is_automatic || seconds - self.shifted_at < SHIFT_PAUSE {
            return;
        }
        let revs = latest.engine_speed / car.speed_limit;
        if revs > 0.93 && latest.gear < car.gear_count() {
            self.raw.shift_up = self.raw.shift_up.wrapping_add(1);
            self.shifted_at = seconds;
        } else if revs < 0.4 && latest.gear > 1 {
            self.raw.shift_down = self.raw.shift_down.wrapping_add(1);
            self.shifted_at = seconds;
        }
    }
}

/// The place of the stick that the filter turns into this share of the steering lock, as the car moves now.
fn stick_for(share: f64, latest: &Snapshot, car: &CarInfo) -> f64 {
    let motion = Motion::of(latest);
    let (mut low, mut high) = (-1.0, 1.0);
    for _ in 0..10 {
        let middle = 0.5 * (low + high);
        let raw = RawInput { steering: middle, source: Source::Gamepad, ..RawInput::NONE };
        let mut filter = Filter::new(car);
        let mut reached = 0.0;
        // Until the wheels got there.
        for _ in 0..12 {
            reached = filter.step(&raw, &motion, 0.1).steering;
        }
        if reached < share {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}
