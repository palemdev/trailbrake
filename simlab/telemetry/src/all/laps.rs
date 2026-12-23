//! One lap against another.

use super::sample::{Channel, Sample};

/// The value of a channel where another one, which grows, has a given value. NaN outside of the samples.
pub fn value_at(samples: &[Sample], by: Channel, wanted: f64, channel: Channel) -> f64 {
    if samples.len() < 2 || !(wanted >= samples[0].get(by)) || !(wanted <= samples[samples.len() - 1].get(by)) {
        return f64::NAN;
    }
    let (mut low, mut high) = (0, samples.len() - 1);
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if samples[middle].get(by) <= wanted {
            low = middle;
        } else {
            high = middle;
        }
    }
    let (from, to) = (samples[low].get(by), samples[high].get(by));
    let share = math::clamp(math::divide_or(wanted - from, to - from, 0.0), 0.0, 1.0);
    math::blend(samples[low].get(channel), samples[high].get(channel), share)
}

/// How much later `lap` is than `reference` at each sample of `lap`, in s, by the distance along the track.
pub fn time_difference(lap: &[Sample], reference: &[Sample]) -> Vec<f64> {
    let mut late = Vec::with_capacity(lap.len());
    for sample in lap {
        let other = value_at(reference, Channel::Distance, sample.get(Channel::Distance), Channel::LapTime);
        late.push(sample.get(Channel::LapTime) - other);
    }
    late
}
