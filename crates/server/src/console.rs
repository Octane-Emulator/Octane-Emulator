//! The hotel's own window: what is shown in it, and what can be typed.
//!
//! It is there for whoever opens the program by hand. It says what it does, and when something is wrong it
//! stays open until that has been read.

use std::io::{self, BufRead, ErrorKind, Write};
use std::pin::pin;
use std::process::ExitCode;
use std::thread::Builder;
use std::time::{Duration, Instant};

use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio::sync::oneshot;
use tokio::task::spawn_blocking;

use octane_server::command::{Statistics, credits, for_the_house};
use octane_server::{problems, rcon};

use crate::opening::{Ready, Trouble};

const HELP: &str = "  status        where the hotel is, and for how long it has been open
  info          how many are in, and what there is
  errors        what has gone wrong so far, each once with how often
  rconcommands  what a website can ask over RCON
  thankyou      whom this is owed to
  stop          closes it; so do Ctrl-C and closing the window
  help          this";

/// A hotel that can be shown in a window.
pub(crate) trait Shown {
    /// What there is to know about it, a line each.
    fn about(&self) -> Vec<String>;

    /// What a website can ask it.
    fn wishes(&self) -> Vec<String>;

    /// How it can be asked how it is, which may take a moment.
    fn asks(&self) -> impl Fn() -> Option<Statistics> + Send + Clone + 'static;

    /// Runs it until `shutdown` completes.
    async fn run(self, shutdown: impl Future<Output = ()>) -> Result<(), Trouble>;
}

impl Shown for Ready {
    fn about(&self) -> Vec<String> {
        let mut lines = vec![
            format!("address   ws://{}", self.address),
            format!("database  {}", self.database),
        ];
        if let Some(file) = &self.file {
            lines.push(format!("settings  {}", file.display()));
        }
        lines
    }

    fn wishes(&self) -> Vec<String> {
        rcon::Order::keys(self.rcon()).map(str::to_owned).collect()
    }

    fn asks(&self) -> impl Fn() -> Option<Statistics> + Send + Clone + 'static {
        let window = self.window();
        move || window.ask()
    }

    async fn run(self, shutdown: impl Future<Output = ()>) -> Result<(), Trouble> {
        Self::run(self, shutdown).await
    }
}

/// What somebody types.
#[derive(Debug, PartialEq, Eq)]
enum Order {
    Nothing,
    Status,
    Info,
    Errors,
    Wishes,
    Thanks,
    Stop,
    Help,
    Unknown,
}

impl Order {
    fn read(line: &str) -> Self {
        match line.trim().to_lowercase().as_str() {
            "" => Self::Nothing,
            "status" => Self::Status,
            "info" => Self::Info,
            "errors" | "problems" => Self::Errors,
            "rconcommands" => Self::Wishes,
            "thankyou" => Self::Thanks,
            "stop" | "quit" | "exit" | "close" => Self::Stop,
            "help" | "?" => Self::Help,
            _ => Self::Unknown,
        }
    }
}

/// What is typed, a line at a time, for as long as something can be.
pub(crate) fn typed() -> UnboundedReceiver<String> {
    let (sender, lines) = unbounded_channel();
    // A thread of its own, as nothing else can stop waiting for a key. It ends with the program.
    let reader = Builder::new().name("console".to_owned()).spawn(move || {
        let mut input = io::stdin().lock();
        loop {
            let mut line = String::new();
            match input.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) if sender.send(line).is_err() => break,
                Ok(_) => {}
                Err(error) if error.kind() == ErrorKind::InvalidData => {}
                Err(_) => break,
            }
        }
    });
    if let Err(error) = reader {
        tracing::warn!(%error, "nothing can be typed");
    }
    lines
}

/// The window.
pub(crate) struct Console<W> {
    /// Where it is shown.
    pub(crate) out: W,
    /// What is typed in it.
    pub(crate) lines: UnboundedReceiver<String>,
}

impl<W: Write> Console<W> {
    /// Opens a hotel and stays with it until it is closed. `asked` completes when the system wants it closed.
    pub(crate) async fn keep<H: Shown>(
        &mut self,
        mut open: impl AsyncFnMut() -> Result<H, Trouble>,
        asked: impl AsyncFn(),
    ) -> ExitCode {
        self.say(&format!("Octane-Emulator {}", octane_server::VERSION));
        loop {
            self.say("Opening the hotel...");
            let opened = tokio::select! {
                opened = open() => opened,
                () = asked() => return ExitCode::SUCCESS,
            };
            let ended = match opened {
                Ok(hotel) => self.stay(hotel, &asked).await,
                Err(trouble) => Err(trouble),
            };
            let Err(trouble) = ended else {
                self.say("The hotel is closed.");
                return ExitCode::SUCCESS;
            };
            self.say(&format!("\nThe hotel is not open: {trouble}"));
            self.say(&trouble.advice());
            self.say("\nPress Enter to close this window, or type start to try again.");
            let line = tokio::select! {
                line = self.lines.recv() => line,
                () = asked() => None,
            };
            if !line.is_some_and(|line| line.trim().eq_ignore_ascii_case("start")) {
                return ExitCode::FAILURE;
            }
        }
    }

    /// Runs a hotel, and does what is typed meanwhile.
    async fn stay(&mut self, hotel: impl Shown, asked: &impl AsyncFn()) -> Result<(), Trouble> {
        let since = Instant::now();
        let about = hotel.about();
        let wishes = hotel.wishes();
        let asks = hotel.asks();
        self.say("The hotel is open. Type help for what you can do here.");
        self.tell(&about);

        let (stop, stopped) = oneshot::channel::<()>();
        let mut stop = Some(stop);
        let mut can_type = true;
        let mut running = pin!(hotel.run(async {
            // It is never dropped before the hotel is.
            let _ = stopped.await;
        }));
        let mut asked = pin!(asked());
        loop {
            let order = tokio::select! {
                // What is typed after a hotel broke down is not for that one.
                biased;
                ended = &mut running => return ended,
                () = &mut asked, if stop.is_some() => Order::Stop,
                line = self.lines.recv(), if can_type => {
                    can_type = line.is_some();
                    line.map_or(Order::Nothing, |line| Order::read(&line))
                }
            };
            match order {
                Order::Nothing => {}
                Order::Status => {
                    self.tell(&about);
                    self.say(&format!("  open for  {}", long(since.elapsed())));
                }
                Order::Info => {
                    let asks = asks.clone();
                    match spawn_blocking(asks).await.ok().flatten() {
                        Some(statistics) => self.tell(&for_the_house(&statistics)),
                        None => self.say("The hotel does not say."),
                    }
                }
                Order::Errors => self.tell(&problems::told()),
                Order::Wishes => self.tell(&wishes),
                Order::Thanks => self.tell(&credits().map(str::to_owned)),
                Order::Stop => {
                    if let Some(stop) = stop.take() {
                        self.say("Closing the hotel...");
                        let _ = stop.send(());
                    }
                }
                Order::Help => self.say(HELP),
                Order::Unknown => {
                    self.say("There is no such command. Type help for those there are.");
                }
            }
        }
    }

    fn tell(&mut self, lines: &[String]) {
        for line in lines {
            self.say(&format!("  {line}"));
        }
    }

    /// Shows a line. If nobody can see it, the hotel goes on without.
    fn say(&mut self, line: &str) {
        let _ = writeln!(self.out, "{line}");
        let _ = self.out.flush();
    }
}

/// How long something has lasted, for people.
fn long(time: Duration) -> String {
    let minutes = time.as_secs().div_euclid(60);
    let (hours, minutes) = (minutes.div_euclid(60), minutes.rem_euclid(60));
    match hours {
        0 => format!("{minutes} min"),
        _ => format!("{hours} h {minutes} min"),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::future::pending;

    use super::*;

    /// A hotel that closes when it is told to, or breaks down at once.
    struct Pretend {
        breaks: bool,
    }

    impl Shown for Pretend {
        fn about(&self) -> Vec<String> {
            vec!["address   ws://here".to_owned()]
        }

        fn wishes(&self) -> Vec<String> {
            rcon::Order::KEYS.map(str::to_owned).into()
        }

        fn asks(&self) -> impl Fn() -> Option<Statistics> + Send + Clone + 'static {
            || {
                Some(Statistics {
                    people: 3,
                    rooms: 2,
                    pages: 40,
                    offers: 500,
                    furniture: 600,
                    open_for: Duration::from_secs(61),
                    processors: 4,
                })
            }
        }

        async fn run(self, shutdown: impl Future<Output = ()>) -> Result<(), Trouble> {
            if self.breaks {
                return Err(Trouble::Panicked);
            }
            shutdown.await;
            Ok(())
        }
    }

    /// Opens hotels one after the other with these lines typed, and gives back what was shown.
    async fn show(
        lines: &[&str],
        hotels: Vec<Result<Pretend, Trouble>>,
        asked: impl AsyncFn(),
    ) -> (ExitCode, String) {
        let (sender, receiver) = unbounded_channel();
        for line in lines {
            sender.send(format!("{line}\r\n")).unwrap();
        }
        let mut console = Console {
            out: Vec::new(),
            lines: receiver,
        };
        let mut hotels = hotels.into_iter();
        let code = console.keep(async || hotels.next().unwrap(), asked).await;
        drop(sender);
        (code, String::from_utf8(console.out).unwrap())
    }

    const SOUND: Pretend = Pretend { breaks: false };

    #[tokio::test]
    async fn a_hotel_is_open_until_it_is_told_to_stop() {
        let typed = ["", "status", "dance", " STOP "];
        let (code, shown) = show(&typed, vec![Ok(SOUND)], pending).await;
        assert_eq!(code, ExitCode::SUCCESS);
        assert_eq!(shown.matches("ws://here").count(), 2);
        assert!(shown.contains("open for  0 min") && shown.contains("no such command"));
        assert!(shown.ends_with("Closing the hotel...\nThe hotel is closed.\n"));
    }

    #[tokio::test]
    async fn what_the_emulator_tells_at_its_window_can_be_asked_here() {
        let typed = ["info", "rconcommands", "thankyou", "stop"];
        let (_, shown) = show(&typed, vec![Ok(SOUND)], pending).await;
        for line in [
            "- Users: 3",
            "- Shop:  40 pages and 500 items.",
            "1 minute, 1 second!",
            "  givecredits\n",
            "  The General\n",
        ] {
            assert!(shown.contains(line), "{line} in {shown}");
        }
    }

    #[tokio::test]
    async fn the_window_stays_until_what_is_wrong_has_been_read() {
        let (code, shown) = show(&[""], vec![Err(Trouble::Panicked)], pending).await;
        assert_eq!(code, ExitCode::FAILURE);
        assert!(shown.contains("not open: the hotel panicked while it was opening\n"));
        assert!(shown.ends_with("or type start to try again.\n"));
    }

    #[tokio::test]
    async fn a_hotel_that_did_not_open_or_broke_down_can_be_tried_again() {
        let hotels = vec![
            Err(Trouble::Panicked),
            Ok(Pretend { breaks: true }),
            Ok(SOUND),
        ];
        let (code, shown) = show(&["start", "Start", "stop"], hotels, pending).await;
        assert_eq!(code, ExitCode::SUCCESS, "{shown}");
        assert_eq!(shown.matches("Opening the hotel").count(), 3);
    }

    #[tokio::test]
    async fn the_system_can_close_it_as_well() {
        let (code, shown) = show(&[], vec![Ok(SOUND)], async || {
            tokio::time::sleep(Duration::from_millis(20)).await;
        })
        .await;
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(shown.ends_with("The hotel is closed.\n"));
    }

    #[test]
    fn time_is_told_in_hours_and_minutes() {
        assert_eq!(long(Duration::from_secs(119)), "1 min");
        assert_eq!(long(Duration::from_secs(7_260)), "2 h 1 min");
    }
}
