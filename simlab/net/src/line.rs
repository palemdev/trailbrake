//! A made-up connection in one direction. It delays, reorders and loses packets.

use crate::noise::Noise;

/// What one way of a connection does. Times are in ms.
#[derive(Clone, Copy)]
pub struct Weather<'a> {
    pub delay: f64,
    /// Each packet takes up to this much longer.
    pub jitter: f64,
    /// The share of packets that get lost, each by itself.
    pub loss: f64,
    /// About once in so many ms, all packets of the next 60 ms get lost. 0 is never.
    pub bursts: f64,
    /// Nothing gets through from the first of these times to the second.
    pub gap: Option<(f64, f64)>,
    /// A real connection instead of all that: for each 16 ms the way there and back, or `None` for a lost packet.
    pub measured: &'a [Option<f64>],
}

pub struct Line<'a, T> {
    weather: Weather<'a>,
    /// The least way there and back that was measured, and how far into the measurement this line begins, in ms.
    least: f64,
    begin: f64,
    noise: Noise,
    under_way: Vec<(f64, T)>,
    burst_until: f64,
    pub bytes: usize,
    pub packets: usize,
    pub largest: usize,
}

/// Of IP and UDP, for each packet.
const HEADERS: usize = 28;

impl<'a, T> Line<'a, T> {
    pub fn new(weather: Weather<'a>, seed: u64) -> Line<'a, T> {
        let mut noise = Noise::new(seed);
        let least = weather.measured.iter().flatten().copied().fold(f64::MAX, f64::min);
        // One of the lines begins where the measurement does, with what is special there.
        let begin = if seed == 100 { 0.0 } else { noise.share() * 16.0 * weather.measured.len() as f64 };
        Line { weather, noise, least, begin, under_way: Vec::new(), burst_until: 0.0, bytes: 0, packets: 0, largest: 0 }
    }

    pub fn send(&mut self, now: f64, size: usize, packet: T) {
        self.bytes += size + HEADERS;
        self.packets += 1;
        self.largest = self.largest.max(size);
        let Weather { delay, jitter, loss, bursts, gap, measured } = self.weather;
        if !measured.is_empty() {
            // Nobody knows which way was slow, so each line has all of it: that is worse than it was.
            if let Some(took) = measured[((now + self.begin) / 16.0) as usize % measured.len()] {
                self.under_way.push((now + took - 0.5 * self.least, packet));
            }
            return;
        }
        let (is_lost, late) = (self.noise.share() < loss, jitter * self.noise.share());
        if now >= self.burst_until && bursts > 0.0 && self.noise.share() < 16.0 / bursts {
            self.burst_until = now + 60.0;
        }
        if !is_lost && now >= self.burst_until && !gap.is_some_and(|(from, to)| now >= from && now < to) {
            self.under_way.push((now + delay + late, packet));
        }
    }

    /// The next one that has arrived, the earliest first.
    pub fn receive(&mut self, now: f64) -> Option<T> {
        let mut first: Option<usize> = None;
        for (i, (at, _)) in self.under_way.iter().enumerate() {
            if *at <= now && first.is_none_or(|first| *at < self.under_way[first].0) {
                first = Some(i);
            }
        }
        first.map(|i| self.under_way.remove(i).1)
    }
}
