//! What goes wrong, said so that whoever reads it, a person or a program, finds it and knows where to look.
//!
//! Each event is one line, whatever is in it. Warnings and errors say which line of the source they come from, and so do
//! panics, which would otherwise go past the log. Each kind is counted, for a list of what there was.

use std::backtrace::Backtrace;
use std::collections::BTreeMap;
use std::fmt::{self, Debug, Write as _};
use std::panic::{self, PanicHookInfo};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::fmt::format::{Format, Full, Writer};
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields};
use tracing_subscriber::registry::LookupSpan;

/// How many kinds of problem are told apart. There are as many as there are places that report one, and more only where the
/// same place reports for others.
const MOST: usize = 500;

/// How many of our own functions are named of a panic, the innermost first.
const DEEPEST: usize = 12;

/// How many kinds are shown in the hotel, and how much of each: a packet is only so long.
const SHOWN: usize = 50;
const LONGEST: usize = 700;

/// What is said when there is nothing to say.
pub(crate) const NONE: &str = "Nothing has gone wrong so far.";

/// What panics are reported under.
const PANIC: &str = "panic";

static PROBLEMS: Mutex<BTreeMap<Place, Problem>> = Mutex::new(BTreeMap::new());

/// Where a problem comes from: the line that reports it, and the one it is reported of if that is another.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    file: &'static str,
    line: u32,
    of: String,
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.of.is_empty() {
            write!(f, "{}:{}", self.file, self.line)
        } else {
            f.write_str(&self.of)
        }
    }
}

#[derive(Debug, Clone)]
struct Problem {
    level: Level,
    count: u64,
    /// The line of the log that said so last.
    last: String,
}

fn problems() -> MutexGuard<'static, BTreeMap<Place, Problem>> {
    PROBLEMS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How a line of the log looks.
pub(crate) struct OneLine {
    usual: Format<Full>,
    /// With the line of the source.
    located: Format<Full>,
}

impl OneLine {
    pub(crate) fn new(has_colours: bool) -> Self {
        let usual = Format::default().with_ansi(has_colours);
        let located = usual.clone().with_file(true).with_line_number(true);
        Self { usual, located }
    }
}

impl<S, N> FormatEvent<S, N> for OneLine
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        context: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let about = event.metadata();
        let is_problem = *about.level() <= Level::WARN;
        // A panic says itself where it was.
        let format = if is_problem && about.target() != PANIC {
            &self.located
        } else {
            &self.usual
        };
        let mut line = String::new();
        format.format_event(context, Writer::new(&mut line), event)?;
        let line = in_one(&line);
        if is_problem {
            count(event, &line);
        }
        writeln!(writer, "{line}")
    }
}

/// The text in one line.
fn in_one(text: &str) -> String {
    text.trim_end().replace('\r', "").replace('\n', "\\n")
}

/// Finds out what an event is reported of.
#[derive(Default)]
struct Of(String);

impl Visit for Of {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        if matches!(field.name(), "panicked_at" | "asked_at") {
            self.0 = format!("{value:?}");
        }
    }
}

fn count(event: &Event<'_>, line: &str) {
    let about = event.metadata();
    let mut of = Of::default();
    event.record(&mut of);
    let place = Place {
        file: about.file().unwrap_or("?"),
        line: about.line().unwrap_or(0),
        of: of.0,
    };
    let mut problems = problems();
    if problems.len() >= MOST && !problems.contains_key(&place) {
        return;
    }
    let problem = problems.entry(place).or_insert_with(|| Problem {
        level: *about.level(),
        count: 0,
        last: String::new(),
    });
    problem.count = problem.count.saturating_add(1);
    line.clone_into(&mut problem.last);
}

/// What has gone wrong so far: errors before warnings, and what happens most before what happens less.
fn sorted() -> Vec<(Place, Problem)> {
    let mut all: Vec<_> = problems()
        .iter()
        .map(|(place, problem)| (place.clone(), problem.clone()))
        .collect();
    all.sort_by_key(|(_, problem)| (problem.level, std::cmp::Reverse(problem.count)));
    all
}

/// The same for somebody at the window, a line each with how often and how it was the last time.
#[must_use]
pub fn told() -> Vec<String> {
    let all = sorted();
    if all.is_empty() {
        return vec![NONE.to_owned()];
    }
    all.iter()
        .map(|(_, problem)| format!("{}x  {}", problem.count, problem.last))
        .collect()
}

/// The same for a window in the hotel, which makes something else of some signs. It is empty if nothing has gone wrong.
pub(crate) fn told_in_hotel() -> Vec<String> {
    let all = sorted();
    let rest = all.len().saturating_sub(SHOWN);
    let mut told: Vec<String> = all
        .iter()
        .take(SHOWN)
        .map(|(_, problem)| format!("{}x  {}", problem.count, for_hotel(&problem.last)))
        .collect();
    if rest > 0 {
        told.push(format!("... and {rest} more, which the log has"));
    }
    told
}

/// A line of the log without its colours and without anything a client takes for a mark, and not too long.
fn for_hotel(line: &str) -> String {
    let mut parts = line.split('\u{1b}');
    let mut text = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        text.push_str(part.split_once('m').map_or(part, |(_, rest)| rest));
    }
    let mut text = text.replace('<', "[").replace('>', "]");
    if let Some((end, _)) = text.char_indices().nth(LONGEST) {
        text.truncate(end);
        text.push_str("...");
    }
    text
}

/// Reports in one line what has gone wrong since the program began.
pub fn sum_up() {
    let all = sorted();
    let of = |level| -> u64 {
        let those = all.iter().filter(|(_, problem)| problem.level == level);
        those.map(|(_, problem)| problem.count).sum()
    };
    let mut places = String::new();
    for (place, problem) in &all {
        let comma = if places.is_empty() { "" } else { ", " };
        // Nothing can go wrong with a text.
        let _ = write!(
            places,
            "{comma}{} {}x {place}",
            problem.level, problem.count
        );
    }
    tracing::info!(errors = of(Level::ERROR), warnings = of(Level::WARN), %places, "what went wrong");
}

/// Has panics reported like everything else, instead of past it.
pub(crate) fn report_panics() {
    panic::set_hook(Box::new(|panic| {
        let trace = Backtrace::force_capture().to_string();
        tracing::error!(
            target: PANIC,
            panicked_at = %panic.location().map_or_else(|| "?".to_owned(), ToString::to_string),
            thread = thread::current().name().unwrap_or("unknown"),
            why = why(panic),
            called_by = ours(&trace),
            "a fault in the program itself"
        );
    }));
}

fn why<'a>(panic: &'a PanicHookInfo<'_>) -> &'a str {
    let why = panic.payload();
    let text = why.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| why.downcast_ref::<&str>().copied())
        .unwrap_or("?")
}

/// Which of our own functions were being run, the innermost first.
fn ours(trace: &str) -> String {
    let names = trace
        .lines()
        .filter_map(|line| line.trim_start().split_once(": ").map(|(_, name)| name))
        .filter(|name| name.contains("octane") && !name.contains("problems::report_panics"));
    names.take(DEEPEST).collect::<Vec<_>>().join(" < ")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use std::io;
    use std::sync::Arc;

    use super::*;

    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<u8>>>);

    impl io::Write for Log {
        fn write(&mut self, text: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(text);
            Ok(text.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_problem_is_one_line_that_says_where_and_about_what() {
        let log = Log::default();
        let into = log.clone();
        let reporter = tracing_subscriber::fmt()
            .with_ansi(false)
            .event_format(OneLine::new(false))
            .with_writer(move || into.clone())
            .finish();
        tracing::subscriber::with_default(reporter, || {
            let _about = tracing::error_span!("packet", header = 2312, user = 5).entered();
            for _ in 0..2 {
                tracing::error!(error = %"two\nlines", "nothing is made");
            }
            tracing::info!("all is well");
        });
        let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
        let lines: Vec<&str> = log.lines().collect();
        let &[first, second, third] = &lines[..] else {
            panic!("{log}");
        };
        let wanted = "ERROR packet{header=2312 user=5}: octane_server::problems::tests: crates/server/src/problems.rs:";
        assert!(first.contains(wanted), "{log}");
        assert!(
            first.ends_with(": nothing is made error=two\\nlines"),
            "{log}"
        );
        assert!(!third.contains(".rs:"), "{log}");
        let told = told();
        let twice = format!("2x  {second}");
        assert!(told.contains(&twice), "{told:?}");
    }

    #[test]
    fn a_client_is_shown_plain_text() {
        let line = "\u{1b}[2mnow\u{1b}[0m \u{1b}[31mERROR\u{1b}[0m a <b>room</b>";
        assert_eq!(for_hotel(line), "now ERROR a [b]room[/b]");
        let long = for_hotel(&"é".repeat(LONGEST + 1));
        assert_eq!(long.chars().count(), LONGEST + 3);
    }

    #[test]
    fn only_our_own_functions_are_named() {
        let trace = "   0: std::backtrace::Backtrace::force_capture\n   1: octane_server::problems::report_panics::{{closure}}\n             at ./src/problems.rs:1:2\n   2: core::panicking::panic_fmt\n   3: octane_game::room::Room::tick\n             at ./src/room.rs:3:4\n   4: octane_runtime::shard::guard\n";
        assert_eq!(
            ours(trace),
            "octane_game::room::Room::tick < octane_runtime::shard::guard"
        );
    }
}
