use super::handbook::{Handbook, Topic};

const SECONDS_IN_AN_HOUR: i64 = 3600;
const SECONDS_IN_A_DAY: i64 = 86_400;

/// What somebody is told when nobody says why.
const FALLBACK_REASON: &str = "Your behaviour is against the hotel rules.";

/// When something ends that lasts for so many seconds from now, as far as the database can count.
#[must_use]
pub fn until(now: i64, seconds: i32) -> i64 {
    now.saturating_add(seconds.into()).min(i32::MAX.into())
}

fn seconds(count: i32, each: i64) -> i32 {
    let seconds = i64::from(count).saturating_mul(each).max(0);
    i32::try_from(seconds).unwrap_or(i32::MAX)
}

/// What is done to somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Penalty {
    /// They are warned.
    Warning,
    /// They may not speak.
    Mute,
    /// They may not come in.
    Ban,
}

impl Penalty {
    /// By what it goes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Warning => "ALERT",
            Self::Mute => "MUTE",
            Self::Ban => "BAN",
        }
    }

    /// What goes by this name.
    #[must_use]
    pub fn named(name: &str) -> Self {
        match name {
            "MUTE" => Self::Mute,
            "BAN" => Self::Ban,
            _ => Self::Warning,
        }
    }
}

/// Where a measure comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// It is the next step for somebody, which is written down.
    Step {
        /// Which.
        level: i32,
        /// For how many days it counts.
        probation: i32,
    },
    /// It is what is usually done.
    Preset,
}

impl Origin {
    /// Until when it counts, in seconds since 1970.
    #[must_use]
    pub fn counts_until(self, now: i64) -> i64 {
        match self {
            Self::Step { probation, .. } => until(now, seconds(probation, SECONDS_IN_A_DAY)),
            Self::Preset => 0,
        }
    }
}

/// What is to be done about somebody, unless a moderator decides otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measure {
    /// What.
    pub penalty: Penalty,
    /// What it is called.
    pub name: String,
    /// For how many hours.
    pub hours: i32,
    /// Where it comes from.
    pub origin: Origin,
    /// What they are told, or nothing.
    pub message: String,
}

impl Measure {
    /// What is to be done about somebody, for something. Where `level` is where they are on the
    /// steps, it is the next of those. It is `None` in a hotel that has no such steps.
    #[must_use]
    pub fn due(book: &Handbook, topic: Option<&Topic>, level: Option<i32>) -> Self {
        let preset = book.preset_for(topic);
        let message = preset.map_or_else(String::new, |preset| preset.message.clone());
        if let Some(step) = level.and_then(|level| book.step_after(level)) {
            let penalty = Penalty::named(&step.kind);
            return Self {
                penalty,
                name: step.kind.clone(),
                hours: match penalty {
                    Penalty::Warning => 0,
                    Penalty::Mute if step.hours <= 0 => 1,
                    Penalty::Mute | Penalty::Ban => step.hours.max(0),
                },
                origin: Origin::Step {
                    level: step.level,
                    probation: step.probation,
                },
                message,
            };
        }
        let (penalty, hours) = match preset {
            Some(preset) if preset.ban > 0 => (Penalty::Ban, preset.ban),
            Some(preset) if preset.mute > 0 => (Penalty::Mute, preset.mute),
            _ => (Penalty::Warning, 0),
        };
        Self {
            penalty,
            name: preset.map_or_else(|| penalty.name().to_owned(), |preset| preset.name.clone()),
            hours,
            origin: Origin::Preset,
            message,
        }
    }

    /// For how many seconds.
    #[must_use]
    pub fn seconds(&self) -> i32 {
        seconds(self.hours, SECONDS_IN_AN_HOUR)
    }

    /// For how many days it counts, or 0.
    #[must_use]
    pub const fn probation(&self) -> i32 {
        match self.origin {
            Origin::Step { probation, .. } => probation,
            Origin::Preset => 0,
        }
    }

    /// What whoever it is done to is told: what the moderator has written, or what is usually said.
    #[must_use]
    pub fn reason(&self, written: &str) -> String {
        let reasons = [written, &self.message];
        let mut said = reasons.into_iter().filter(|reason| !reason.is_empty());
        said.next().unwrap_or(FALLBACK_REASON).to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::super::handbook::{Handbook, Heading, Manual, Preset, Step, Topic};
    use super::{Measure, Origin, Penalty, until};

    fn book() -> Handbook {
        let preset = |id, name: &str, ban, mute| Preset {
            id,
            name: name.to_owned(),
            message: format!("{name}!"),
            ban,
            mute,
        };
        Handbook::new(Manual {
            presets: vec![Heading {
                id: 1,
                name: "PII".to_owned(),
                under: vec![
                    preset(1, "Warn", 0, 0),
                    preset(2, "Mute", 0, 2),
                    preset(3, "Ban", 168, 5),
                ],
            }],
            steps: vec![
                step(1, "ALERT", 0),
                step(2, "MUTE", 0),
                step(3, "BAN", 1000),
            ],
            ..Manual::default()
        })
    }

    fn step(level: i32, kind: &str, hours: i32) -> Step {
        Step {
            level,
            kind: kind.to_owned(),
            hours,
            probation: 30,
        }
    }

    fn about(preset: i32) -> Topic {
        Topic {
            preset,
            ..Topic::default()
        }
    }

    #[test]
    fn what_is_due_is_the_next_step_or_what_is_usual() {
        let book = book();
        let due = |preset, level| {
            let measure = Measure::due(&book, Some(&about(preset)), level);
            (measure.penalty, measure.name.clone(), measure.hours)
        };
        assert_eq!(due(3, Some(0)), (Penalty::Warning, "ALERT".to_owned(), 0));
        assert_eq!(due(1, Some(1)), (Penalty::Mute, "MUTE".to_owned(), 1));
        assert_eq!(due(1, Some(9)), (Penalty::Ban, "BAN".to_owned(), 1000));
        assert_eq!(due(1, None), (Penalty::Warning, "Warn".to_owned(), 0));
        assert_eq!(due(2, None), (Penalty::Mute, "Mute".to_owned(), 2));
        assert_eq!(due(3, None), (Penalty::Ban, "Ban".to_owned(), 168));
        assert_eq!(due(9, None), (Penalty::Warning, "ALERT".to_owned(), 0));
    }

    #[test]
    fn whoever_is_punished_is_always_told_why() {
        let book = book();
        let usual = Measure::due(&book, Some(&about(2)), None);
        assert_eq!(usual.reason("Enough"), "Enough");
        assert_eq!(usual.reason(""), "Mute!");
        let nothing = Measure::due(&book, None, None);
        assert_eq!(
            nothing.reason(""),
            "Your behaviour is against the hotel rules."
        );
    }

    #[test]
    fn nothing_ends_later_than_the_database_can_count() {
        assert_eq!(until(100, 5), 105);
        assert_eq!(until(1_800_000_000, i32::MAX), i64::from(i32::MAX));
        let origin = Origin::Step {
            level: 1,
            probation: i32::MAX,
        };
        assert_eq!(origin.counts_until(100), i64::from(i32::MAX));
        assert_eq!(Origin::Preset.counts_until(100), 0);
    }
}
