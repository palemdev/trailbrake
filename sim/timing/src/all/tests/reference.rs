//! Random drives, against a reference that keeps every tick and judges the whole drive again after each one.
//!
//! The reference knows how far the car really went, as a distance that never wraps, and which of its moves were jumps.
//! So it doesn't need to guess anything from a place on the track.

use super::*;

/// What happened in one tick. Distances are in units, and go on over the line.
#[derive(Clone, Copy)]
struct Moment {
    epoch: u64,
    tick: u64,
    /// `None` if the timer isn't told.
    at: Option<i64>,
    is_jump: bool,
    is_off: bool,
    is_faulted: bool,
}

struct Reference {
    length: i64,
    starts: Vec<i64>,
    slack: i64,
    history: Vec<Moment>,
}

impl Reference {
    fn judge(&self) -> LapTimes {
        let mut last = None;
        let mut best: Option<u64> = None;
        let mut lap = Lap::None;
        let mut first = 0;
        while first < self.history.len() {
            // One run is what lies between two jumps of the clock.
            let mut run: Vec<Moment> = Vec::new();
            let mut spoiled_at: Vec<u64> = Vec::new();
            let mut next = first;
            while next < self.history.len() {
                let now = self.history[next];
                if now.is_faulted {
                    // It is as if this tick were the last one again, but off.
                    if let Some(end) = run.last_mut() {
                        spoiled_at.push(end.tick);
                    }
                } else if run.last().is_some_and(|end| end.epoch != now.epoch || now.tick < end.tick) {
                    break;
                } else {
                    run.push(now);
                }
                next += 1;
            }
            first = next;
            lap = self.judge_run(&run, &spoiled_at, &mut last, &mut best);
        }
        LapTimes { lap, last, best }
    }

    fn judge_run(
        &self,
        run: &[Moment],
        spoiled_at: &[u64],
        last: &mut Option<LapTime>,
        best: &mut Option<u64>,
    ) -> Lap {
        let known: Vec<Moment> = run.iter().copied().filter(|moment| moment.at.is_some()).collect();
        let Some(end) = run.last() else { return Lap::None };
        let Some(begin) = known.first() else { return Lap::None };
        let at = |i: usize| known[i].at.unwrap();
        // The car stands until it is more than the slack away from where it began.
        let Some(moved) = (0..known.len()).find(|&i| (at(i) - begin.at.unwrap()).abs() > self.slack) else {
            return Lap::None;
        };
        // The point that has to go over the line is pushed ahead by the car, and dragged back at the end of a rope.
        let mut point = begin.at.unwrap();
        let mut points = Vec::new();
        for i in 0..known.len() {
            if known[i].is_jump {
                point = at(i);
            } else if i >= moved {
                point = point.max(at(i)).min(at(i) + self.slack);
            }
            points.push(point);
        }
        // How many lines lie behind it.
        let lines: Vec<i64> = points.iter().map(|point| point.div_euclid(self.length)).collect();
        let starts: Vec<usize> =
            (1..known.len()).filter(|&i| lines[i] > lines[i - 1] && !known[i].is_jump).collect();
        let mut lap = Lap::Out;
        for (n, &start) in starts.iter().enumerate() {
            // The last lap isn't over, so its end is the last moment.
            let is_over = n + 1 < starts.len();
            let stop = if is_over { starts[n + 1] } else { known.len() };
            let line = lines[start] * self.length;
            let is_on_one_lap = (start..stop).all(|i| lines[i] == lines[start]);
            // The first moment in each sector, if the car got there.
            let entered: Vec<Option<usize>> =
                self.starts.iter().map(|sector| (start..stop).find(|&i| at(i) >= line + sector)).collect();
            let is_whole = is_on_one_lap && entered.iter().flatten().all(|&i| !known[i].is_jump);
            let from = known[start].tick;
            let to = if is_over { known[stop].tick } else { end.tick };
            let is_clean = run.iter().all(|moment| {
                let is_in = moment.tick >= from && moment.tick <= to;
                !(is_in && (moment.is_off || moment.is_jump))
            });
            let is_spoiled = spoiled_at.iter().any(|&tick| tick >= from && (tick < to || !is_over));
            let is_valid = is_clean && !is_spoiled && is_on_one_lap;
            let ticks = to - from;
            if is_over && is_whole {
                *last = Some(LapTime { ticks, is_valid });
                if is_valid {
                    *best = Some(best.map_or(ticks, |best| best.min(ticks)));
                }
            }
            let sector = if is_whole {
                entered.iter().flatten().count()
            } else {
                let place = points[known.len() - 1].rem_euclid(self.length);
                self.starts.iter().filter(|&&sector| sector <= place).count()
            };
            lap = Lap::Timed { ticks, sector: sector as u32, is_valid };
        }
        lap
    }
}

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 >> 8
    }

    /// From `low` to `high`, both included.
    fn between(&mut self, low: i64, high: i64) -> i64 {
        low + (self.next() % (high - low + 1) as u64) as i64
    }

    fn is_one_in(&mut self, count: u64) -> bool {
        self.next() % count == 0
    }
}

#[derive(Default)]
struct Seen {
    valid: u64,
    invalid: u64,
    without_time: u64,
}

const M: i64 = 1_000_000;

/// One drive of a few laps. Every tick has to agree.
fn drive(random: &mut Random, seen: &mut Seen) {
    let metres = random.between(16, 80);
    let length = metres * M;
    let mut starts = Vec::new();
    let mut start = 0;
    for _ in 0..random.between(0, 4) {
        start += random.between(M, metres * M / 3);
        if start < length {
            starts.push(start);
        }
    }
    let info = track(metres as f64, &starts.iter().map(|&start| start as f64 / 1e6).collect::<Vec<f64>>());
    let mut timer = Timer::new(&info);
    let reach = (5 * M).min(length / 4);
    let mut reference = Reference { length, starts, slack: M / 2, history: Vec::new() };
    let is_rough = random.is_one_in(2);
    let (mut epoch, mut tick) = (0, 0);
    let mut at = random.between(-length / 4, length / 4);
    let mut speed = 0;
    let mut hidden = 0;
    for step in 0..250 {
        let mut is_jump = false;
        let mut is_faulted = false;
        let mut is_off = false;
        let before = at;
        if step > 0 {
            tick += if random.is_one_in(20) { random.between(2, 9) as u64 } else { 1 };
            if random.is_one_in(12) {
                speed = match random.next() % 8 {
                    0 => 0,
                    1 => -random.between(1, reach * 3 / 4),
                    2 => random.between(-M / 4, M / 4),
                    _ => random.between(reach / 8, reach * 3 / 4),
                };
            }
            let line = (at + length / 2).div_euclid(length) * length;
            if hidden > 0 {
                // All steps out of sight together are at most a tenth of the reach, so that they are no jump.
                hidden -= 1;
                at += random.between(-reach / 40, reach / 40);
            } else if (at - line).abs() < M && !random.is_one_in(10) && random.is_one_in(2) {
                // Rocking on the line.
                at = line + random.between(-9 * M / 10, 9 * M / 10);
            } else {
                at += speed;
            }
            if is_rough && random.is_one_in(60) {
                hidden = random.between(1, 4);
            }
            let was_seen = reference.history.last().is_some_and(|moment| moment.at.is_some() && !moment.is_faulted);
            if is_rough && was_seen && hidden == 0 && random.is_one_in(60) {
                // Further than it could drive and less than half the track, wherever the point that counts is.
                is_jump = true;
                let far = random.between(reach + 11 * M / 10, length / 2 - 11 * M / 10);
                at = before + if random.is_one_in(2) { far } else { -far };
            }
            is_faulted = is_rough && was_seen && !is_jump && random.is_one_in(150);
            is_off = is_rough && random.is_one_in(80);
            if is_rough && random.is_one_in(150) {
                (is_jump, is_faulted, hidden) = (false, false, 0);
                at = random.between(-length / 2, length / 2);
                let seen = reference.history.iter().rev().find(|moment| !moment.is_faulted).map_or(0, |moment| moment.tick);
                if random.is_one_in(3) && seen > 5 {
                    tick = seen - 5;
                } else {
                    epoch += 1;
                    tick = if random.is_one_in(2) { 0 } else { tick };
                }
            }
        }
        if is_faulted {
            // The car stays where it was seen last.
            at = before;
            speed = 0;
        }
        let place = if hidden > 0 { None } else { Some(at) };
        let told = place.map(|at| at.rem_euclid(length) as f64 / 1e6);
        let mut now = snapshot(epoch, tick, told);
        if is_off {
            now.wheels = [wheel(SurfaceKind::Grass, 100.0); 4];
        }
        if is_faulted {
            now.fault = Some(Fault::NotFinite);
        }
        reference.history.push(Moment { epoch, tick, at: place, is_jump, is_off, is_faulted });
        let old_times = timer.times();
        let times = timer.after(&now);
        assert!(times == reference.judge());
        if random.is_one_in(10) {
            assert!(timer.after(&now) == times);
        }
        // What passed, so that the test can tell that it isn't empty.
        if let (Lap::Timed { ticks: old, .. }, Lap::Timed { ticks: 0, .. }) = (old_times.lap, times.lap) {
            match times.last {
                Some(LapTime { ticks, is_valid }) if old > 0 && old_times.last != times.last && ticks >= old => {
                    if is_valid { seen.valid += 1 } else { seen.invalid += 1 }
                }
                _ => seen.without_time += 1,
            }
        }
        // Sector times fit the clock.
        let details = timer.details();
        if let Some(LapTime { ticks, .. }) = times.last {
            assert!(details.last.as_slice().iter().sum::<u64>() == ticks);
        }
        if details.is_whole {
            assert!(matches!(times.lap, Lap::Timed { sector, .. } if details.current.as_slice().len() == sector as usize));
        } else {
            assert!(details.current == Splits::NONE);
        }
    }
}

#[test]
fn random_drives_agree_with_the_reference() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut seen = Seen::default();
    for _ in 0..400 {
        drive(&mut random, &mut seen);
    }
    assert!(seen.valid > 500 && seen.invalid > 50 && seen.without_time > 100);
}
