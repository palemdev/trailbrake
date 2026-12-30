//! The player's test of the graphics card in words: for the page, and as a text that a tester can send.

use tb_types::Quality;

/// A picture has 16.7 ms at 60 a second. Less counts as smooth, since the hardest moments of a race may be harder still.
const SMOOTH: f64 = 12.0;
/// What the test draws, in pixels.
pub const SIZE: (u32, u32) = (1920, 1080);

/// The computer, as its parts name themselves. Empty or 0 for what isn't known.
#[derive(Clone, Debug, Default)]
pub struct Machine {
    pub card: String,
    pub driver: String,
    pub processor: String,
    pub threads: u32,
    /// In MB.
    pub memory: u32,
}

/// How long the card takes for a picture, in ms. `None` if it has no clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Times {
    /// The median of the driver's views round the track, alone.
    pub usual: Option<f64>,
    /// Of twelve cars close together, from the place where that takes longest.
    pub hardest: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub quality: Quality,
    /// In percent.
    pub scale: u32,
    /// Or why there are none.
    pub times: Result<Times, String>,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub version: String,
    pub machine: Machine,
    pub car: String,
    pub track: String,
    /// The player's own, in pixels.
    pub window: (u32, u32),
    pub levels: Vec<Level>,
}

impl Level {
    pub fn name(&self) -> String {
        format!("{} at {}%", label(self.quality), self.scale)
    }

    pub fn result(&self) -> String {
        match &self.times {
            Ok(Times { usual: Some(usual), hardest: Some(hardest) }) => {
                format!("{usual:.1} ms ({} fps), hardest {hardest:.1} ms ({} fps)", per_second(*usual), per_second(*hardest))
            }
            Ok(_) => String::from("not known, since the card has no clock"),
            Err(why) => why.clone(),
        }
    }

    /// Whether it is smooth in a window of so many pixels, as far as one can tell.
    fn suits(&self, window: (u32, u32)) -> bool {
        // A smaller window isn't taken for faster: it can become larger at any time.
        let share = (pixels(window) / pixels(SIZE)).max(1.0);
        matches!(&self.times, Ok(Times { hardest: Some(hardest), .. }) if hardest * share <= SMOOTH)
    }
}

impl Report {
    /// Which quality to choose.
    pub fn advice(&self) -> String {
        if self.levels.iter().all(|level| level.times.is_err()) {
            return String::from("The test didn't work on this graphics card.");
        }
        if !self.levels.iter().any(|level| matches!(level.times, Ok(Times { hardest: Some(_), .. }))) {
            return String::from("Without times, only your eyes can tell which quality suits this card.");
        }
        match self.levels.iter().rev().find(|level| level.suits(self.window)) {
            Some(level) => format!("{} should be smooth, with the resolution of the world on Automatic.", label(level.quality)),
            None => String::from("This card is slow for the game. Choose the low quality, and 50% for the resolution of the world."),
        }
    }

    /// For a tester to send. The marks keep its lines apart on Discord.
    pub fn text(&self) -> String {
        let known = |name: &str| if name.is_empty() { String::from("not known") } else { String::from(name) };
        let Machine { card, driver, processor, threads, memory } = &self.machine;
        let mut text = format!(
            "```\n{}, graphics test\ncard: {}\ndriver: {}\nprocessor: {}, {threads} threads\nmemory: {:.0} GB\nsystem: {}\n\
             window: {}x{}\n{} on {}, drawn at {}x{}\n",
            self.version,
            known(card),
            known(driver),
            known(processor),
            f64::from(*memory) / 1024.0,
            std::env::consts::OS,
            self.window.0,
            self.window.1,
            self.car,
            self.track,
            SIZE.0,
            SIZE.1,
        );
        for level in &self.levels {
            text.push_str(&format!("{}: {}\n", level.name(), level.result()));
        }
        text.push_str("```");
        text
    }
}

pub fn label(quality: Quality) -> &'static str {
    match quality {
        Quality::Low => "Low",
        Quality::Medium => "Medium",
        Quality::High => "High",
        Quality::Photo => "Photo",
    }
}

fn pixels((width, height): (u32, u32)) -> f64 {
    f64::from(width) * f64::from(height)
}

fn per_second(ms: f64) -> u32 {
    (1000.0 / ms.max(0.01)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(hardest: [Option<f64>; 3], window: (u32, u32)) -> Report {
        let mut levels = Vec::new();
        for (quality, hardest) in [Quality::Low, Quality::Medium, Quality::High].into_iter().zip(hardest) {
            levels.push(Level { quality, scale: 100, times: Ok(Times { usual: Some(2.0), hardest }) });
        }
        let (version, car, track) = (String::from("Trailbrake"), String::from("Roadster"), String::from("Falkenbruch"));
        Report { version, machine: Machine::default(), car, track, window, levels }
    }

    #[test]
    fn the_advice_is_the_best_quality_that_is_smooth() {
        let times = [Some(2.0), Some(5.0), Some(13.0)];
        assert!(report(times, SIZE).advice().starts_with("Medium "));
        // Four times the pixels.
        assert!(report(times, (3840, 2160)).advice().starts_with("Low "));
        assert!(report(times, (640, 360)).advice().starts_with("Medium "));
        assert!(report([Some(30.0); 3], SIZE).advice().contains("50%"));
        assert!(report([None; 3], SIZE).advice().contains("your eyes"));
    }

    #[test]
    fn a_test_that_failed_isnt_taken_for_a_card_without_a_clock() {
        let mut report = report([None; 3], SIZE);
        for level in &mut report.levels {
            level.times = Err(String::from("too little graphics memory"));
        }
        assert!(report.advice().contains("didn't work"));
    }

    #[test]
    fn the_text_has_each_level_and_says_what_went_wrong() {
        let mut report = report([Some(4.0); 3], SIZE);
        report.levels[2].times = Err(String::from("too little graphics memory"));
        let text = report.text();
        assert!(text.contains("\nLow at 100%: 2.0 ms (500 fps), hardest 4.0 ms (250 fps)\n"));
        assert!(text.contains("\nHigh at 100%: too little graphics memory\n"));
        assert!(text.contains("\ncard: not known\n"));
        assert!(text.starts_with("```\n") && text.ends_with("\n```"));
    }
}
