use std::fmt::Write as _;
use std::time::Duration;

/// What the client knows this text by, to show it in a window made for it.
const FOR_THE_WINDOW: &str = "[NITRO_INFO_V1]";

/// Whom it is all owed to: those who made the emulator this one does as.
const CREDITS: [&str; 7] = [
    "The General",
    "Krews Team",
    "DuckieTM, simoleo89, Medievalshell, Lorenzo, Remco, Dennis (DennisObject)",
    "Dippy (Improved wired architecture base)",
    "Seth / iSetht (Opacity & Gravity wireds)",
    "bop (Easter egg exploit & Nitro Memory Leaks)",
    "DevHBB (Valentin)",
];

/// How the hotel is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Statistics {
    /// How many people are in.
    pub people: usize,
    /// How many rooms are open.
    pub rooms: usize,
    /// How many pages the shop has.
    pub pages: usize,
    /// How many offers are on them.
    pub offers: usize,
    /// How many kinds of furniture there are.
    pub furniture: usize,
    /// How long it has been open.
    pub open_for: Duration,
    /// How many processors it has to run on.
    pub processors: usize,
}

/// What somebody reads about the hotel, with how it is doing if they may know.
#[must_use]
pub fn about(statistics: Option<&Statistics>) -> String {
    let version = env!("CARGO_PKG_VERSION");
    let mut text = format!("{FOR_THE_WINDOW}\r<b>Octane-Emulator {version}</b>\r\n");
    if let Some(statistics) = statistics {
        // Writing to a string cannot fail.
        let _ = write!(
            text,
            "<b>Hotel Statistics</b>\r\
             - Online Users: {}\r\
             - Active Rooms: {}\r\
             - Furni: {} item definitions\r\n\
             <b>Server Statistics</b>\r\
             - Uptime: {}!\r\
             - CPU Cores: {}\r\n",
            statistics.people,
            statistics.rooms,
            statistics.furniture,
            span(statistics.open_for),
            statistics.processors,
        );
    }
    text.push_str("<b>Credits</b>\r");
    for name in CREDITS {
        text.push_str("- ");
        text.push_str(name);
        text.push('\r');
    }
    text
}

/// The same for whoever is at the hotel's own window, a line each.
#[must_use]
pub fn for_the_house(statistics: &Statistics) -> Vec<String> {
    vec![
        "Hotel Statistics".to_owned(),
        format!("- Users: {}", statistics.people),
        format!("- Rooms: {}", statistics.rooms),
        format!(
            "- Shop:  {} pages and {} items.",
            statistics.pages, statistics.offers
        ),
        format!("- Furni: {} items.", statistics.furniture),
        "Server Statistics".to_owned(),
        format!("- Uptime: {}!", span(statistics.open_for)),
        format!("- CPU Cores: {}", statistics.processors),
    ]
}

/// Whom it is all owed to, for there as well.
#[must_use]
pub const fn credits() -> [&'static str; 7] {
    CREDITS
}

/// A stretch of time in words.
fn span(time: Duration) -> String {
    let seconds = time.as_secs();
    let part = |unit: u64, of: u64, name: &str| {
        let count = seconds
            .checked_div(unit)
            .and_then(|count| count.checked_rem(of))
            .unwrap_or(0);
        let plural = if count == 1 { "" } else { "s" };
        format!("{count} {name}{plural}")
    };
    [
        part(86_400, u64::MAX, "day"),
        part(3600, 24, "hour"),
        part(60, 60, "minute"),
        part(1, 60, "second"),
    ]
    .join(", ")
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::span;

    #[test]
    fn time_is_told_in_days_and_less() {
        assert_eq!(
            span(Duration::from_secs(0)),
            "0 days, 0 hours, 0 minutes, 0 seconds"
        );
        assert_eq!(
            span(Duration::from_secs(2 * 86_400 + 3600 + 61)),
            "2 days, 1 hour, 1 minute, 1 second"
        );
    }
}
