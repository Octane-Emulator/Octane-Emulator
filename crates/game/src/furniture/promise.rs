//! Statues on which somebody promises to get to the next level of an achievement in time.
//!
//! The promise itself is in the database. The statue has engraved in its state what clients show of it, and until when it
//! holds, so that it can show by itself that it was broken.

/// What is engraved on a statue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Engraving {
    /// What became of the promise: one of the numbers below, as clients know them.
    pub outcome: i32,
    /// The badge that stands for it.
    pub badge: String,
    /// Whose promise it is.
    pub owner: String,
    /// When it was made or kept, as it is written there.
    pub date: String,
    /// Until when it holds, in seconds since 1970, or 0.
    pub until: i32,
}

impl Default for Engraving {
    fn default() -> Self {
        Self {
            outcome: Self::NONE,
            badge: "ACH_0".to_owned(),
            owner: String::new(),
            date: String::new(),
            until: 0,
        }
    }
}

impl Engraving {
    /// There is no promise.
    pub const NONE: i32 = 0;
    /// It is still to be kept.
    pub const OPEN: i32 = 1;
    /// It was kept.
    pub const KEPT: i32 = 2;
    /// It was not kept in time.
    pub const BROKEN: i32 = 3;

    /// What the state of a statue says. What cannot be read is no promise.
    #[must_use]
    pub fn read(state: &str) -> Self {
        let parts: Vec<&str> = state.split('\t').collect();
        let [outcome, badge, owner, date, until] = *parts.as_slice() else {
            return Self::default();
        };
        let (Ok(outcome), Ok(until)) = (outcome.parse(), until.parse()) else {
            return Self::default();
        };
        Self {
            outcome,
            badge: badge.to_owned(),
            owner: owner.to_owned(),
            date: date.to_owned(),
            until,
        }
    }

    /// The state of a statue with this on it.
    #[must_use]
    pub fn state(&self) -> String {
        let Self {
            outcome,
            badge,
            owner,
            date,
            until,
        } = self;
        format!("{outcome}\t{badge}\t{owner}\t{date}\t{until}")
    }

    /// What it comes to at some time, in seconds since 1970: a promise that was to be kept by then is broken.
    #[must_use]
    pub fn at(mut self, now: i64) -> Self {
        if self.outcome == Self::OPEN && self.until > 0 && now >= i64::from(self.until) {
            self.outcome = Self::BROKEN;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::Engraving;

    #[test]
    fn a_promise_is_broken_once_its_time_is_over() {
        let state = "1\tACH_Walk2\tada\t3-1-2026\t500";
        let open = Engraving::read(state);
        assert_eq!(open.state(), state);
        assert_eq!(open.clone().at(499), open);
        assert_eq!(open.at(500).state(), "3\tACH_Walk2\tada\t3-1-2026\t500");
        let kept = Engraving::read("2\tACH_Walk2\tada\t3-1-2026\t500");
        assert_eq!(kept.clone().at(900), kept);
    }

    #[test]
    fn what_cannot_be_read_is_no_promise() {
        for state in ["", "0", "1\ta\tb\tc", "x\ta\tb\tc\t5", "1\ta\tb\tc\td"] {
            assert_eq!(Engraving::read(state).state(), "0\tACH_0\t\t\t0");
        }
    }
}
