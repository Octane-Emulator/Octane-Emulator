//! What the client knows of furniture, when it is somewhere on the web. It is kept in a file, and fetched again now and
//! then. Nobody can change it here.

use std::collections::{HashMap, HashSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use sha2::{Digest as _, Sha256};

use super::backup::beside;
use super::source::{Source, Status};

/// The longest file that is fetched, in bytes.
const LONGEST: u64 = 64 * 1024 * 1024;

/// How old it gets before it is fetched again.
const FRESH: Duration = Duration::from_secs(600);

/// How long nobody tries again after having tried.
const REST: Duration = Duration::from_secs(60);

const CONNECTS_WITHIN: Duration = Duration::from_secs(10);
const DONE_WITHIN: Duration = Duration::from_secs(60);

/// Why something is not fetched.
#[derive(Debug, thiserror::Error)]
enum Unfetched {
    #[error(transparent)]
    Web(#[from] ureq::Error),
    #[error(transparent)]
    File(#[from] std::io::Error),
    #[error("it is longer than {LONGEST} bytes")]
    TooLong,
    #[error("it is not a file about furniture")]
    Odd,
}

#[derive(Debug, Default)]
struct Tries {
    last: HashMap<String, Instant>,
    running: HashSet<String>,
}

/// What was fetched, and when somebody last tried.
#[derive(Debug, Clone, Default)]
pub struct Downloads(Arc<Mutex<Tries>>);

fn folder() -> PathBuf {
    std::env::temp_dir().join("polaris-furnidata")
}

fn place_of(address: &str) -> PathBuf {
    let hash = Sha256::digest(address.as_bytes());
    let name = hash.iter().take(12).fold(String::new(), |mut name, byte| {
        // Writing into a text cannot fail.
        let _ = std::fmt::Write::write_fmt(&mut name, format_args!("{byte:02x}"));
        name
    });
    folder().join(format!("{name}.json"))
}

/// Whether a file was fetched, so that changing it would be for nothing.
#[must_use]
pub fn is_fetched(path: &Path) -> bool {
    super::reader::plain(path).starts_with(super::reader::plain(&folder()))
}

impl Downloads {
    /// The file with what is at an address. It is fetched first if it was not yet, and again later on if it is old.
    pub(crate) fn find(&self, address: &str) -> Source {
        let address = crate::soundboard::trim(address);
        let file = place_of(address);
        if !file.exists() {
            if self.may_try(address) {
                fetch(address, &file);
                self.done(address);
            }
        } else if is_old(&file) && self.may_try(address) {
            let (downloads, address, file) = (self.clone(), address.to_owned(), file.clone());
            std::thread::spawn(move || {
                fetch(&address, &file);
                downloads.done(&address);
            });
        }
        if file.exists() {
            let how = format!("items.furnidata.path download of {address}");
            return Source::new(Some(file), false, Status::Resolved, how);
        }
        let why = format!("items.furnidata.path could not be downloaded from {address}");
        Source::new(Some(file), false, Status::SourceMissing, why)
    }

    /// Whether it is time to try, and nobody is at it. If so, it counts as tried.
    fn may_try(&self, address: &str) -> bool {
        let mut tries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let is_tired = tries
            .last
            .get(address)
            .is_some_and(|last| last.elapsed() < REST);
        if is_tired || !tries.running.insert(address.to_owned()) {
            return false;
        }
        tries.last.insert(address.to_owned(), Instant::now());
        true
    }

    fn done(&self, address: &str) {
        let mut tries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        tries.running.remove(address);
    }
}

fn is_old(file: &Path) -> bool {
    let written = std::fs::metadata(file).and_then(|file| file.modified());
    // A clock that went back makes it no older.
    written.map_or(true, |at| at.elapsed().is_ok_and(|age| age >= FRESH))
}

fn fetch(address: &str, file: &Path) {
    match try_to_fetch(address, file) {
        Ok(()) => {
            tracing::info!(address, file = %file.display(), "what the client knows of furniture is fetched");
        }
        Err(error) => {
            tracing::warn!(address, %error, "what the client knows of furniture cannot be fetched");
        }
    }
}

fn try_to_fetch(address: &str, file: &Path) -> Result<(), Unfetched> {
    let text = get(address, DONE_WITHIN, LONGEST)?.ok_or(Unfetched::TooLong)?;
    let begins = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text);
    if begins.trim_ascii_start().first() != Some(&b'{') {
        return Err(Unfetched::Odd);
    }
    std::fs::create_dir_all(folder())?;
    let aside = beside(file);
    std::fs::write(&aside, &text)?;
    std::fs::rename(&aside, file)?;
    Ok(())
}

/// What is at an address. Nothing when it is too long.
pub(crate) fn get(
    address: &str,
    patience: Duration,
    longest: u64,
) -> Result<Option<Vec<u8>>, ureq::Error> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .timeout_connect(Some(CONNECTS_WITHIN))
        .timeout_global(Some(patience))
        .build()
        .into();
    let mut said = agent
        .get(address)
        .header("Accept", "application/json")
        .header("User-Agent", "Polaris-FurniEditor")
        .call()?;
    if said.status() != 200 {
        return Err(ureq::Error::StatusCode(said.status().as_u16()));
    }
    let mut text = Vec::new();
    let reader = said.body_mut().as_reader();
    let length = reader
        .take(longest.saturating_add(1))
        .read_to_end(&mut text)?;
    let is_short = u64::try_from(length).is_ok_and(|length| length <= longest);
    Ok(is_short.then_some(text))
}
