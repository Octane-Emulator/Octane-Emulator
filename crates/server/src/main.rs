//! `octane`: a hotel over the database it is pointed at.
//!
//! `config.ini` says where that is, and the database everything else. It is looked for in the folder the
//! program is started from, beside the program, and in the three folders above that. `example/config.ini` is
//! one to begin with. The environment goes before the file:
//!
//! | Variable | Means | Without it |
//! |---|---|---|
//! | `OCTANE_CONFIG` | the file to read | `config.ini`, if there is one |
//! | `OCTANE_DB_HOST`, `OCTANE_DB_PORT` | where the database is | `db.hostname` and `db.port`, or `127.0.0.1` and `3306` |
//! | `OCTANE_DB_USER`, `OCTANE_DB_PASSWORD` | who to be there | `db.username` and `db.password`, or `polaris` and nothing |
//! | `OCTANE_DB_NAME` | which one it is | `db.database`, or `polaris` |
//! | `OCTANE_BIND` | the address to listen on | `ws.host` and `ws.port` in the settings |
//! | `RUST_LOG` | what to report | `info` |
//!
//! Before it opens it brings the database up to date. What it is started with can say something else:
//!
//! | Argument | What it does |
//! |---|---|
//! | `--migrations=apply` | brings it up to date even if `db.migrate.on_startup` is off |
//! | `--migrations-only` | does that, and opens no hotel |
//! | `--migrations=validate` | says how the database is, and what would be done |
//! | `--migrations=repair` | forgets migrations that failed, and writes down what the others are now |
//! | `--integrity=off`, `warn` or `strict` | says what comes of it if what is in the database does not go together |
//! | `--migrations=reconcile` | writes down those of which everything is there already |

#![forbid(unsafe_code)]

mod console;
mod errand;
mod opening;

use std::env;
use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;
use std::time::Duration;

use tokio::runtime::Runtime;
use tokio::sync::watch;
use tracing_subscriber::EnvFilter;

use self::console::Console;
use self::errand::Wish;
use self::opening::{Ready, Trouble};

fn main() -> ExitCode {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(can_show_colours())
        .init();

    let wish = match Wish::read(env::args().skip(1)) {
        Ok(wish) => wish,
        Err(error) => {
            tracing::error!("{error}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(errand) = wish.errand {
        return match opening::work(errand, wish.strictness) {
            // Whoever asked may not be listening any more.
            Ok(told) => match io::stdout().write_all(told.as_bytes()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            },
            Err(trouble) => {
                tracing::error!("{trouble}. {}", trouble.advice());
                ExitCode::FAILURE
            }
        };
    }
    let make = move || Ready::make(wish);

    let runtime = match Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::error!(%error, "the program cannot start");
            return ExitCode::FAILURE;
        }
    };
    let asked = {
        let _inside = runtime.enter();
        listen_for_the_end()
    };
    let asked_to_close = async || asked_to_close(asked.clone()).await;
    // Somebody is watching, or else a service or a script has started it, which would wait for ever.
    let code = if io::stdin().is_terminal() && io::stdout().is_terminal() {
        let mut console = Console {
            out: io::stdout(),
            lines: console::typed(),
        };
        runtime.block_on(console.keep(make, asked_to_close))
    } else {
        match runtime.block_on(run_unwatched(make(), asked_to_close)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(trouble) => {
                tracing::error!("the hotel is not open: {trouble}. {}", trouble.advice());
                ExitCode::FAILURE
            }
        }
    };
    // A database that does not answer may still be waited for.
    runtime.shutdown_timeout(Duration::from_secs(1));
    code
}

async fn run_unwatched(
    making: impl Future<Output = Result<Ready, Trouble>>,
    asked: impl AsyncFn(),
) -> Result<(), Trouble> {
    let hotel = tokio::select! {
        hotel = making => hotel?,
        () = asked() => {
            tracing::info!("the hotel is closed before it was open");
            return Ok(());
        }
    };
    Box::pin(hotel.run(asked())).await
}

/// Whether whoever reads the reports sees colours, and not the signs that make them.
fn can_show_colours() -> bool {
    // A window of its own does not understand them on Windows until it is asked to.
    #[cfg(windows)]
    if nu_ansi_term::enable_ansi_support().is_err() {
        return false;
    }
    io::stdout().is_terminal() && env::var_os("NO_COLOR").is_none_or(|it| it.is_empty())
}

/// Listens from now on for somebody who wants the hotel closed, and says so from then on.
///
/// It begins before the hotel opens. What the system asks while nobody listens is lost where the program is the first of
/// its container, and the hotel would stay open until it is killed.
fn listen_for_the_end() -> watch::Receiver<bool> {
    let (tell, asked) = watch::channel(false);
    match signals() {
        Ok(signal) => drop(tokio::spawn(async move {
            signal.await;
            tell.send_replace(true);
        })),
        // Without a way to be asked, it runs until it is killed.
        Err(error) => tracing::warn!(%error, "the hotel does not hear when it is to close"),
    }
    asked
}

/// Completes when the hotel is to close.
async fn asked_to_close(mut asked: watch::Receiver<bool>) {
    if asked.wait_for(|&is_asked| is_asked).await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// Completes when somebody presses Ctrl-C, or the system asks the hotel to stop. Neither is lost once this has been called.
#[cfg(unix)]
fn signals() -> io::Result<impl Future<Output = ()> + Send + 'static> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut pressed = signal(SignalKind::interrupt())?;
    let mut terminated = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = pressed.recv() => {}
            _ = terminated.recv() => {}
        }
    })
}

/// Completes when somebody presses Ctrl-C or closes the window, or the system shuts down. Neither is lost once this has been
/// called.
#[cfg(windows)]
fn signals() -> io::Result<impl Future<Output = ()> + Send + 'static> {
    use tokio::signal::windows::{ctrl_c, ctrl_close, ctrl_shutdown};
    let (mut pressed, mut closed, mut shut_down) = (ctrl_c()?, ctrl_close()?, ctrl_shutdown()?);
    Ok(async move {
        tokio::select! {
            _ = pressed.recv() => {}
            _ = closed.recv() => {}
            _ = shut_down.recv() => {}
        }
    })
}
