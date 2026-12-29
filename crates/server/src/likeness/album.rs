//! The folder the pictures are in, and what becomes of them there. All of this waits for the disk and the database, so
//! it is not for the hotel's own thread.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};
use std::{fs, io};

use polaris_photo::{NoStrip, Picture, Spot, Strip};

use super::records::Likeness;
use super::{AlbumCare, Kind, LARGEST, MOST, is_picture};
use crate::reception::unix_now;
use crate::store::{Store, StoreError};
use crate::whisper::hex;

/// How old a file has to be before it goes because nobody has it. It may only just have been put there.
const OLD: Duration = Duration::from_secs(10 * 60);

/// Why a picture is not put up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// It is not what it has to be.
    Invalid,
    /// There is too much of it.
    TooLarge,
    /// It could not be written.
    Failed,
}

impl From<NoStrip> for Fault {
    fn from(fault: NoStrip) -> Self {
        match fault {
            NoStrip::Unreadable => Self::Invalid,
            NoStrip::TooLarge => Self::TooLarge,
        }
    }
}

/// When it is now, as the database has it.
fn now() -> i32 {
    i32::try_from(unix_now()).unwrap_or(i32::MAX)
}

/// Whether a file says that it is a GIF.
#[must_use]
pub fn moves(file: &[u8]) -> bool {
    file.len() > 6 && file.starts_with(b"GIF")
}

/// A picture as it is put into the folder.
///
/// # Errors
///
/// [`Fault`] when it is not what it has to be.
pub fn still(kind: Kind, file: &[u8]) -> Result<Vec<u8>, Fault> {
    if file.len() > LARGEST {
        return Err(Fault::TooLarge);
    }
    let is_known = file.starts_with(b"\xff\xd8\xff") || file.starts_with(b"\x89PNG");
    if !is_known {
        return Err(Fault::Invalid);
    }
    let picture = Picture::read(file, |width, height| (width, height) == kind.size());
    let picture = picture.map_err(|_| Fault::Invalid)?;
    picture.jpeg().map_err(|_| Fault::Failed)
}

/// The same of one that moves, put in this spot.
///
/// # Errors
///
/// [`Fault`] when it is not what it has to be.
pub fn moving(file: &[u8], spot: Spot) -> Result<Vec<u8>, Fault> {
    /// The most bytes it may come to.
    const MOST: usize = 1_500_000;
    let made = Strip::cut(file, spot)?.gif().map_err(|_| Fault::Failed)?;
    if made.len() > MOST {
        return Err(Fault::TooLarge);
    }
    Ok(made)
}

impl AlbumCare {
    /// Where the file of this name is, if there can be one.
    pub(super) fn file(&self, name: &str) -> Option<PathBuf> {
        is_picture(name).then(|| self.folder.join(name))
    }

    fn throw_away(&self, name: &str) {
        let Some(file) = self.file(name) else {
            return;
        };
        if let Err(error) = fs::remove_file(&file)
            && error.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!(?file, %error, "a picture that is no more stays in its folder");
        }
    }

    /// Notes that a picture is no more, and has its file go.
    fn discard(&self, store: &dyn Store, name: &str, by: i32) -> Result<(), StoreError> {
        if !name.is_empty() {
            store.drop_likeness(name, by, now())?;
            self.throw_away(name);
        }
        Ok(())
    }

    /// Puts a picture into the folder and on somebody's profile, and says what its file is called.
    pub(super) fn put_up(
        &self,
        store: &dyn Store,
        (user, kind): (i32, Kind),
        picture: &[u8],
        ending: &str,
    ) -> Result<String, Fault> {
        let mut random = [0; 8];
        getrandom::fill(&mut random).map_err(|_| Fault::Failed)?;
        let name = format!("{user}_{}_{}.{ending}", kind.name(), hex(&random));
        let written = fs::create_dir_all(&self.folder)
            .and_then(|()| fs::write(self.folder.join(&name), picture));
        if let Err(error) = written {
            tracing::error!(folder = ?self.folder, %error, "a picture for a profile cannot be put down");
            self.throw_away(&name);
            return Err(Fault::Failed);
        }
        let likeness = Likeness {
            id: 0,
            user,
            kind,
            file: name,
            made: now(),
        };
        if let Err(error) = store.put_up_likeness(&likeness) {
            tracing::error!(user, %error, "a picture for a profile is not kept");
            self.throw_away(&likeness.file);
            return Err(Fault::Failed);
        }
        if let Err(error) = self.thin_out(store, user, kind) {
            tracing::warn!(user, %error, "somebody keeps more pictures than they may");
        }
        Ok(likeness.file)
    }

    /// Has the oldest go when somebody has more than they can keep, but not the one they show.
    fn thin_out(&self, store: &dyn Store, user: i32, kind: Kind) -> Result<(), StoreError> {
        let shown = store.shown_likeness(user)?;
        for old in store.likenesses(user, kind)?.iter().skip(MOST) {
            if old.file != shown.of(kind) {
                self.discard(store, &old.file, user)?;
            }
        }
        Ok(())
    }

    /// Has one of somebody's go for good, and from their profile.
    pub(crate) fn remove(
        &self,
        store: &dyn Store,
        likeness: &Likeness,
        by: i32,
    ) -> Result<(), StoreError> {
        let &Likeness { user, kind, .. } = likeness;
        if store.shown_likeness(user)?.of(kind) == likeness.file {
            store.show_likeness(user, kind, None)?;
        }
        self.discard(store, &likeness.file, by)
    }

    /// Has what somebody shows go for good.
    pub(crate) fn clear(&self, store: &dyn Store, user: i32, by: i32) -> Result<(), StoreError> {
        let shown = store.shown_likeness(user)?;
        for kind in Kind::ALL {
            store.show_likeness(user, kind, None)?;
            // Their own picture they would still have, to show again.
            if by != user {
                self.discard(store, shown.of(kind), by)?;
            }
        }
        Ok(())
    }

    /// Has files go that nobody has any more, such as those of somebody who is no more, and says how many.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say which those are. Then none goes.
    pub fn tidy(&self, store: &dyn Store) -> Result<usize, StoreError> {
        let Ok(files) = fs::read_dir(&self.folder) else {
            return Ok(0);
        };
        let known = store.likeness_files()?;
        let now = SystemTime::now();
        let mut gone = 0;
        for file in files.flatten() {
            let Ok(name) = file.file_name().into_string() else {
                continue;
            };
            let changed = file.metadata().and_then(|data| data.modified());
            let age = changed.ok().and_then(|at| now.duration_since(at).ok());
            if is_picture(&name) && !known.contains(&name) && age.is_some_and(|age| age >= OLD) {
                self.discard(store, &name, 0)?;
                gone += 1;
            }
        }
        if gone > 0 {
            tracing::info!(gone, "pictures that nobody has any more are gone");
        }
        Ok(gone)
    }
}
