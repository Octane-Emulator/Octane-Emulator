use super::Typed;

/// How many minutes ahead closing the hotel can be announced: a day.
const MOST_MINUTES: u16 = 1440;

/// What somebody wants who types something about closing the hotel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Closing {
    /// It is to close.
    In {
        /// In how many minutes. In none, at once.
        minutes: u16,
        /// Why, if they say so.
        reason: Option<String>,
    },
    /// It is to stay open after all.
    Cancel,
    /// Nobody can tell.
    Unclear,
}

impl Closing {
    /// Reads what was typed.
    #[must_use]
    pub fn read(typed: &Typed) -> Self {
        let Some(when) = typed.argument(0) else {
            return Self::Unclear;
        };
        if when.eq_ignore_ascii_case("cancel") {
            return Self::Cancel;
        }
        let minutes = if when.eq_ignore_ascii_case("now") {
            Some(0)
        } else if when.bytes().all(|b| b.is_ascii_digit()) && when.len() <= 5 {
            when.parse()
                .ok()
                .filter(|minutes| (1..=MOST_MINUTES).contains(minutes))
        } else {
            None
        };
        let Some(minutes) = minutes else {
            return Self::Unclear;
        };
        let reason = typed.text(1).trim().to_owned();
        Self::In {
            minutes,
            reason: (!reason.is_empty()).then_some(reason),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::Closing;
    use crate::command::Typed;

    fn read(line: &str) -> Closing {
        Closing::read(&Typed::read(line).unwrap())
    }

    fn within(minutes: u16, reason: Option<&str>) -> Closing {
        let reason = reason.map(str::to_owned);
        Closing::In { minutes, reason }
    }

    #[test]
    fn closing_takes_a_time() {
        assert_eq!(read(":stop now"), within(0, None));
        assert_eq!(read(":stop NOW at  once"), within(0, Some("at once")));
        assert_eq!(read(":stop 1"), within(1, None));
        assert_eq!(read(":stop 01440 bye"), within(1440, Some("bye")));
        assert_eq!(read(":stop Cancel it"), Closing::Cancel);
        for unclear in [
            ":stop",
            ":stop 0",
            ":stop 1441",
            ":stop -5",
            ":stop 000001",
            ":stop x",
        ] {
            assert_eq!(read(unclear), Closing::Unclear, "{unclear}");
        }
    }
}
