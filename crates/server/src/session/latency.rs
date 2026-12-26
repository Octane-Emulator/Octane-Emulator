use std::time::Duration;

/// How long it takes a client to answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Latency {
    /// What it comes to, the last times counting for most.
    pub average: Duration,
    /// How long it took the last time.
    pub last: Duration,
}

impl Latency {
    /// How long it takes after it took this long, given what was known before.
    #[must_use]
    pub fn after(before: Option<Self>, last: Duration) -> Self {
        let average = before.map_or(last, |before| {
            before.average.mul_f32(0.7) + last.mul_f32(0.3)
        });
        Self { average, last }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Latency;

    #[test]
    fn one_slow_answer_does_not_count_for_everything() {
        let ms = Duration::from_millis;
        let first = Latency::after(None, ms(100));
        assert_eq!(first.average, ms(100));
        let then = Latency::after(Some(first), ms(200));
        assert_eq!((then.average.as_millis(), then.last), (130, ms(200)));
    }
}
