//! What the program reports in its window, or wherever else it is started from.
//!
//! The settings are in the database, so until that has been read it reports what is usual. `RUST_LOG` goes before how much
//! they ask for, and packets are reported as they say in any case.

use std::env;
use std::sync::OnceLock;

use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;

use crate::house::Settings;
use crate::problems::{self, OneLine};

/// What packets are reported under, all of them or only those the hotel does not know.
const PACKETS: &str = "packets";
const UNKNOWN: &str = "packets::unknown";

/// How to have the program report something else, once it reports at all.
static CHANGE: OnceLock<Box<dyn Fn(EnvFilter) + Send + Sync>> = OnceLock::new();

/// What the settings want to have reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reports {
    /// How much.
    level: LevelFilter,
    /// Every packet that comes and goes.
    packets: bool,
    /// Packets of clients that the hotel does not know.
    unknown: bool,
    /// The numbers of packets of players that are reported with who has sent them.
    pub(crate) headers: Vec<i32>,
}

impl Reports {
    pub(crate) fn read(settings: &Settings) -> Self {
        let level = settings.read("debug.level", LevelFilter::INFO, |level| level.parse().ok());
        let least = if settings.flag("debug.mode", false) {
            LevelFilter::DEBUG
        } else {
            LevelFilter::OFF
        };
        Self {
            level: level.max(least),
            packets: settings.flag("debug.show.packets", false),
            unknown: settings.flag("debug.show.packets.undefined", false),
            // Somebody who takes it for a switch has a 0 here.
            headers: settings
                .numbers("debug.show.headers", "")
                .into_iter()
                .filter(|&header| header > 0)
                .collect(),
        }
    }

    /// Has the program report this from now on. Nothing happens where [`begin`] has not been called, as in a test.
    pub fn take_hold(&self) {
        if let Some(change) = CHANGE.get() {
            change(self.filter(environment().as_deref()));
            tracing::info!(
                level = %self.level,
                packets = self.packets,
                unknown_packets = self.unknown,
                headers = ?self.headers,
                "this is reported"
            );
        }
    }

    fn filter(&self, environment: Option<&str>) -> EnvFilter {
        let mut filter = environment.map_or_else(|| self.level.to_string(), str::to_owned);
        for (target, is_on) in [(PACKETS, self.packets), (UNKNOWN, self.unknown)] {
            if is_on {
                filter.extend([",", target, "=trace"]);
            }
        }
        EnvFilter::new(filter)
    }
}

/// What the environment asks for, if it can be read.
fn environment() -> Option<String> {
    let asked = env::var(EnvFilter::DEFAULT_ENV).ok()?;
    let asks = !asked.trim().is_empty() && EnvFilter::try_new(&asked).is_ok();
    asks.then_some(asked)
}

/// Begins to report, with colours if they are seen.
pub fn begin(has_colours: bool) {
    let usual = Reports::read(&Settings::default());
    let reporter = tracing_subscriber::fmt()
        .with_ansi(has_colours)
        .event_format(OneLine::new(has_colours))
        .with_env_filter(usual.filter(environment().as_deref()))
        .with_filter_reloading();
    let handle = reporter.reload_handle();
    reporter.init();
    let change = move |filter| {
        if let Err(error) = handle.reload(filter) {
            tracing::error!(%error, "the same is reported as before");
        }
    };
    // There is one program, which begins once.
    drop(CHANGE.set(Box::new(change)));
    problems::report_panics();
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn reports(settings: &[(&str, &str)]) -> Reports {
        let settings = settings
            .iter()
            .map(|&(name, value)| (name.to_owned(), value.to_owned()));
        Reports::read(&Settings::new(settings.collect::<HashMap<_, _>>()))
    }

    #[test]
    fn as_much_is_reported_as_the_settings_ask_for() {
        for (settings, level) in [
            (&[][..], LevelFilter::INFO),
            (
                &[("debug.level", "INFO"), ("debug.mode", "0")],
                LevelFilter::INFO,
            ),
            (&[("debug.level", "debug")], LevelFilter::DEBUG),
            (&[("debug.level", "WARN")], LevelFilter::WARN),
            (
                &[("debug.level", "INFO"), ("debug.mode", "1")],
                LevelFilter::DEBUG,
            ),
            (
                &[("debug.level", "TRACE"), ("debug.mode", "1")],
                LevelFilter::TRACE,
            ),
            (&[("debug.level", "loud")], LevelFilter::INFO),
        ] {
            assert_eq!(reports(settings).level, level, "{settings:?}");
        }
        let listed = reports(&[("debug.show.headers", "2312; 1314;x;0")]);
        assert_eq!(listed.headers, [2312, 1314]);
    }

    #[test]
    fn packets_are_reported_whatever_the_environment_says() {
        let filter = |settings: &[(&str, &str)], environment| {
            reports(settings).filter(environment).to_string()
        };
        assert_eq!(filter(&[], None), "info");
        assert_eq!(filter(&[("debug.mode", "1")], Some("warn")), "warn");
        let all = filter(&[("debug.show.packets", "1")], Some("warn"));
        assert!(
            all.contains("packets=trace") && all.contains("warn"),
            "{all}"
        );
        let unknown = filter(&[("debug.show.packets.undefined", "1")], None);
        assert!(unknown.contains("packets::unknown=trace"), "{unknown}");
        assert!(!unknown.contains("packets=trace"), "{unknown}");
    }
}
