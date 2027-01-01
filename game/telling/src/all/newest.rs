//! Whether a newer version of the game is out. trailbrake.gg has a file that `tools/website/build` writes, with a line for each
//! of the last releases, the newest first: the day, the commit, and the systems that have it, as `std::env::consts::OS` names
//! them. The game only reads it and says nothing of itself.

/// How it stands with that. It outlasts a change of the track, so that the game asks at most once.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Newest {
    /// This is no release, or a test, and nobody asks.
    Never,
    NotAsked,
    Asked,
    /// There is none, or nobody knows.
    No,
    Out,
    /// Its page has opened in the browser.
    Opened,
    /// No browser came.
    NoBrowser,
}

impl Newest {
    /// For the version that `online::version` gives.
    pub fn of(version: &str) -> Newest {
        if release_of(version).is_some() { Newest::NotAsked } else { Newest::Never }
    }

    /// What the start screen says of it, if anything: the button, and the line for it.
    pub fn told(self) -> Option<(&'static str, &'static str)> {
        let help = match self {
            Newest::Out => "Your browser opens and downloads it. Your settings and laps stay.",
            Newest::Opened => "Your browser should be downloading it. If not, it is on trailbrake.gg.",
            Newest::NoBrowser => "No browser opened. The download is on trailbrake.gg.",
            Newest::Never | Newest::NotAsked | Newest::Asked | Newest::No => return None,
        };
        Some(("A new version is out", help))
    }
}

/// The day and the commit of a release, which is called such as "beta 2026-12-30 ea2877f0". `None` for every other build,
/// and for the alphas until 2026-12-30, which never ask.
fn release_of(version: &str) -> Option<(&str, &str)> {
    let mut words = version.split(' ');
    let (kind, day, commit) = (words.next()?, words.next()?, words.next()?);
    if kind == "beta" && words.next().is_none() && is_day(day) && is_commit(commit) { Some((day, commit)) } else { None }
}

/// Such as 2026-12-30, so that the later of two is the greater text.
fn is_day(word: &str) -> bool {
    let bytes = word.as_bytes();
    bytes.len() == 10 && (0..10).all(|i| if i == 4 || i == 7 { bytes[i] == b'-' } else { bytes[i].is_ascii_digit() })
}

fn is_commit(word: &str) -> bool {
    word.len() >= 7 && word.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Whether there is a newer one than this version for this system, by the file from trailbrake.gg. Without a doubt only: a
/// version that is newer than the file, or one of the same day that the file doesn't have, isn't an old one.
pub fn is_outdated(version: &str, releases: &str, system: &str) -> bool {
    let Some((day, commit)) = release_of(version) else { return false };
    let mut is_first = true;
    for line in releases.lines() {
        let mut words = line.split(' ');
        let (Some(its_day), Some(its_commit)) = (words.next(), words.next()) else { continue };
        if !is_day(its_day) || !is_commit(its_commit) || !words.any(|word| word == system) {
            continue;
        }
        // Git shortens a commit to as many digits as it needs at the time.
        let is_own = its_commit.starts_with(commit) || commit.starts_with(its_commit);
        if is_first && (is_own || day > its_day) {
            return false;
        }
        if is_own || day < its_day {
            return true;
        }
        is_first = false;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASES: &str = "2027-01-05 cccccccc windows linux\n2026-12-30 bbbbbbbb windows linux macos\n2026-12-30 aaaaaaaa windows linux macos\n";

    #[test]
    fn an_older_release_is_outdated() {
        let is = |version: &str, system: &str| is_outdated(version, RELEASES, system);
        assert!(!is("beta 2027-01-05 cccccccc", "linux") && !is("beta 2027-01-05 ccccccccc", "windows"));
        assert!(is("beta 2026-12-30 bbbbbbbb", "linux") && is("beta 2026-12-30 aaaaaaaa", "windows"));
        assert!(is("beta 2026-12-24 0123456", "linux"));
        // The Mac doesn't have the newest.
        assert!(!is("beta 2026-12-30 bbbbbbbb", "macos") && is("beta 2026-12-30 aaaaaaaa", "macos"));
        assert!(!is("beta 2026-12-30 aaaaaaaa", "freebsd"));
    }

    /// A release reaches some players before the website knows of it.
    #[test]
    fn what_the_website_does_not_know_yet_is_not_outdated() {
        assert!(!is_outdated("beta 2027-01-06 dddddddd", RELEASES, "linux"));
        assert!(!is_outdated("beta 2027-01-05 dddddddd", RELEASES, "linux"));
    }

    #[test]
    fn only_releases_ask() {
        assert!(Newest::of("beta 2026-12-30 ea2877f0") == Newest::NotAsked);
        for other in ["development", "", "alpha 2026-12-30 ea2877f0", "beta 2026-12-30 ea2877f0, changed", "new-version ea2877f0, 2026-12-31 10:00", "beta 2026-12-30", "beta today ea2877f0"] {
            assert!(Newest::of(other) == Newest::Never && !is_outdated(other, RELEASES, "linux"));
        }
    }

    #[test]
    fn a_strange_answer_says_nothing() {
        for strange in ["", "\n\n", "<html>sign in here</html>", "2027-01-05", "9999 ffffffff linux", "2027-01-05 cccccccc", "2027-01-05 cccccccc\tlinux"] {
            assert!(!is_outdated("beta 2026-12-30 aaaaaaaa", strange, "linux"));
        }
    }
}
