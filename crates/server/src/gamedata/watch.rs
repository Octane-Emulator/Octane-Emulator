//! Noticing that somebody has changed the files that say what the client knows of furniture.

use std::path::PathBuf;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread::Builder;
use std::time::{Duration, Instant};

use super::Learned;
use super::lookup::mark_of;

/// How often it is looked whether they were.
const EVERY: Duration = Duration::from_secs(1);

/// A thread that looks at the files now and then. It goes when this does.
#[derive(Debug, Default)]
pub(crate) struct Watcher {
    /// Nothing comes through it, but its end is noticed.
    _leash: Option<Sender<()>>,
}

impl Watcher {
    /// Has `tell` told what is in the files after each change: once there was none for `settles_in`, and not again for as
    /// long as `quiet`.
    pub(crate) fn open(
        source: PathBuf,
        (settles_in, quiet): (Duration, Duration),
        tell: impl Fn(Learned) + Send + 'static,
    ) -> std::io::Result<Self> {
        let (leash, end) = channel::<()>();
        Builder::new().name("gamedata".to_owned()).spawn(move || {
            let is_on = |time| end.recv_timeout(time) == Err(RecvTimeoutError::Timeout);
            let mut known = mark_of(&source);
            let mut told: Option<Instant> = None;
            while is_on(EVERY) {
                let mut mark = mark_of(&source);
                if mark == known {
                    continue;
                }
                loop {
                    if !is_on(settles_in) {
                        return;
                    }
                    let later = mark_of(&source);
                    if later == mark {
                        break;
                    }
                    mark = later;
                }
                let left = told.and_then(|told| quiet.checked_sub(told.elapsed()));
                if left.is_some_and(|left| !is_on(left)) {
                    return;
                }
                known = mark_of(&source);
                told = Some(Instant::now());
                tell(Learned::read(&source));
            }
        })?;
        Ok(Self {
            _leash: Some(leash),
        })
    }
}
