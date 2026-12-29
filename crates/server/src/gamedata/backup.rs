//! Files as they were, which are kept beside the one that was changed. The time is in their names.

use std::cmp::Reverse;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;

/// How many are kept of those that were put aside before something was taken back, at least.
const KEPT_OF_UNDOING: usize = 10;

/// One of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Backup {
    pub(super) path: PathBuf,
    /// Whether its name says when it was put aside. Older ones have a number that says nothing.
    pub(super) is_dated: bool,
    /// Whether that was before something was taken back.
    pub(super) is_of_undoing: bool,
    /// When it was, in milliseconds since 1970.
    pub(super) millis: i64,
    /// Which one it is of those of the same moment.
    sequence: i64,
}

impl Backup {
    /// Reads what comes behind the name of the file. Nothing if it is no backup of ours.
    fn read(path: PathBuf, name: &str) -> Option<Self> {
        let is_number =
            |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        if is_number(name) {
            let written = std::fs::metadata(&path)
                .and_then(|file| file.modified())
                .ok();
            let since = written.and_then(|at| at.duration_since(UNIX_EPOCH).ok());
            let millis = since.map_or(i64::MIN, |since| {
                i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
            });
            return Some(Self {
                path,
                is_dated: false,
                is_of_undoing: false,
                millis,
                sequence: 0,
            });
        }
        let (name, is_of_undoing) = name
            .strip_suffix("-r")
            .map_or((name, false), |name| (name, true));
        let mut parts = name.split('-');
        let (day, time, millis) = (parts.next()?, parts.next()?, parts.next()?);
        let sequence = parts.next();
        let is_one = [(day, 8), (time, 6), (millis, 3)]
            .into_iter()
            .all(|(part, length)| part.len() == length && is_number(part));
        if !is_one || parts.next().is_some() || !sequence.is_none_or(is_number) {
            return None;
        }
        let at = DateTime::strptime("%Y%m%d%H%M%S", format!("{day}{time}")).ok()?;
        let at = TimeZone::UTC.to_timestamp(at).ok()?;
        Some(Self {
            path,
            is_dated: true,
            is_of_undoing,
            millis: at.as_millisecond().checked_add(millis.parse().ok()?)?,
            sequence: sequence.map_or(Some(0), |number| number.parse().ok())?,
        })
    }
}

/// All there are of a file, the newest first. Those that are not dated count as older.
pub(super) fn of(file: &Path) -> io::Result<Vec<Backup>> {
    let file = std::path::absolute(file)?;
    let mut start = file
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    start.push_str(".bak.");
    let mut all = Vec::new();
    for other in std::fs::read_dir(file.parent().unwrap_or(&file))? {
        let path = other?.path();
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        let Some(name) = name.as_ref().and_then(|name| name.strip_prefix(&start)) else {
            continue;
        };
        if path.is_file() {
            let name = name.to_owned();
            all.extend(Backup::read(path, &name));
        }
    }
    all.sort_by_cached_key(|one| {
        let name = one
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        Reverse((one.is_dated, one.millis, one.sequence, name))
    });
    Ok(all)
}

/// Keeps a file as it is now, and as many of the older ones as are to be kept.
pub(super) fn put_aside(file: &Path, is_of_undoing: bool, kept: usize) -> io::Result<()> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let now = TimeZone::UTC.to_datetime(Timestamp::now());
    let name = format!("{name}.bak.{}", now.strftime("%Y%m%d-%H%M%S-%3f"));
    let end = if is_of_undoing { "-r" } else { "" };
    let mut path = file.with_file_name(format!("{name}{end}"));
    let mut sequence = 1_u32;
    while path.exists() {
        path = file.with_file_name(format!("{name}-{sequence}{end}"));
        sequence = sequence.saturating_add(1);
    }
    let aside = beside(file);
    std::fs::copy(file, &aside)?;
    std::fs::rename(&aside, &path)?;

    let path = std::path::absolute(&path)?;
    let kept = kept.max(1);
    for (of_undoing, kept) in [(false, kept), (true, kept.max(KEPT_OF_UNDOING))] {
        let all = of(file)?;
        let all = all
            .into_iter()
            .filter(|one| one.is_of_undoing == of_undoing);
        let (new, older): (Vec<_>, Vec<_>) = all.partition(|one| one.path == path);
        for one in older.into_iter().skip(kept.saturating_sub(new.len())) {
            std::fs::remove_file(one.path)?;
        }
    }
    Ok(())
}

/// A name beside a file that nobody else uses, for what is still being written.
pub(super) fn beside(file: &Path) -> PathBuf {
    static NUMBER: AtomicU64 = AtomicU64::new(0);
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    file.with_file_name(format!("{name}.tmp.{}-{number}", std::process::id()))
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "these are tests")]
mod tests {
    use super::*;

    #[test]
    fn the_name_says_when_it_was() {
        let read = |name: &str| Backup::read(PathBuf::from("none"), name);
        let one = read("20240203-040506-250").unwrap();
        assert_eq!((one.millis, one.sequence), (1_706_933_106_250, 0));
        assert!(one.is_dated && !one.is_of_undoing);
        let one = read("20240203-040506-250-2-r").unwrap();
        assert_eq!((one.sequence, one.is_of_undoing), (2, true));
        assert!(!read("123456").unwrap().is_dated);
        assert!(!read("20240203").unwrap().is_dated);
        for odd in [
            "",
            "x",
            "20241303-040506-250",
            "20240203-040506-250-r-1",
            "20240203-040506-25",
        ] {
            assert_eq!(read(odd), None, "{odd}");
        }
    }
}
