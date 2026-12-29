//! Changing what the client knows of furniture, in the files it reads.
//!
//! Only what is to be changed is, and everything around it stays as somebody wrote it. The file as it was is put
//! aside each time, so that a change can be taken back.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use polaris_game::furniture::Mount;

use super::backup::{self, Backup};
use super::jsonc::{self, Unreadable, is_gap, is_supported};
use super::names::without_odd_signs;
use super::reader::{self, SECTIONS, small};
use super::spot::{self, Spot};
use super::tree::Tree;

/// What a file is called in which furniture is written that is new, if there is none.
const NEW_FILE: &str = "furnidata.jsonc";

/// What is in such a file to begin with.
const EMPTY: &str = "{\n  \"roomitemtypes\": { \"furnitype\": [\n] },\n  \"wallitemtypes\": { \"furnitype\": [\n] }\n}\n";

/// What people may change of a piece, and what is therefore put back.
const CHANGEABLE: [&str; 8] = [
    "name",
    "description",
    "xdim",
    "ydim",
    "height",
    "canstandon",
    "cansiton",
    "canlayon",
];

/// Why nothing is written.
#[derive(Debug, thiserror::Error)]
pub enum Unwritten {
    /// Too much would be gone, or the file would be broken.
    #[error("{0}")]
    Refused(String),
    /// The file cannot be read or written.
    #[error(transparent)]
    File(#[from] io::Error),
}

/// How much may be gone at once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guard {
    /// How many pieces.
    pub most: i32,
    /// How many in a hundred.
    pub percent: f64,
    /// Whether it does not matter.
    pub is_off: bool,
}

impl Guard {
    /// How many of so many may be gone. One always may.
    fn allows(self, total: usize) -> usize {
        if self.is_off {
            return total.max(1);
        }
        let total = u32::try_from(total).unwrap_or(u32::MAX);
        let part = (f64::from(total) * self.percent.max(0.0) / 100.0).floor();
        let most = usize::try_from(self.most.max(0)).unwrap_or(0);
        let mut allowed = most.min(usize::try_from(total).unwrap_or(usize::MAX));
        while allowed > 1 && f64::from(u32::try_from(allowed).unwrap_or(u32::MAX)) > part {
            allowed = allowed.saturating_sub(1);
        }
        allowed.max(1)
    }
}

/// What came of adding a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Added {
    /// It is there now.
    Added,
    /// It was there before.
    Known,
    /// Another piece has its number.
    NumberTaken,
    /// There is no place for it, or it could not be written.
    Failed,
}

/// What came of taking a change back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reverted {
    /// It is as it was before.
    Reverted,
    /// It was added, and is gone.
    Removed,
    /// Nothing is known of how it was before.
    Nothing,
    /// It had another number then.
    OtherNumber,
    /// It is not there.
    NotFound,
}

/// Whoever writes in the files.
#[derive(Debug, Clone)]
pub struct Writer {
    /// The file, or the folder with several.
    pub source: PathBuf,
    /// The longest file that is looked into, in bytes.
    pub longest: u64,
    /// How many of the files as they were are kept.
    pub kept: usize,
    /// How much may be gone at once.
    pub guard: Guard,
}

impl Writer {
    /// Gives a piece another name, another description, or both. Whether it is there, and either is new.
    ///
    /// # Errors
    ///
    /// When nothing is written.
    pub fn write(
        &self,
        classname: &str,
        name: Option<&str>,
        description: Option<&str>,
    ) -> Result<bool, Unwritten> {
        self.change(classname, |raw, piece| {
            let at = spot::named(raw, piece, None)?;
            let mut text = raw.get(at.range())?.to_owned();
            for (field, value) in [("name", name), ("description", description)] {
                if let Some(value) = value {
                    text = spot::with_text(&text, field, &without_odd_signs(value));
                }
            }
            Some(at.replaced(raw, &text))
        })
    }

    /// Gives a piece other sizes and the like, each as it is written in JSON. Only what it already has is changed.
    /// Whether anything was.
    ///
    /// # Errors
    ///
    /// When nothing is written.
    pub fn write_structure(
        &self,
        classname: &str,
        fields: &[(String, String)],
    ) -> Result<bool, Unwritten> {
        if fields.is_empty() {
            return Ok(false);
        }
        self.change(classname, |raw, piece| {
            let at = spot::named(&masked(raw), piece, None)?;
            let mut text = raw.get(at.range())?.to_owned();
            for (field, value) in fields {
                text = spot::with_plain(&text, field, value);
            }
            Some(at.replaced(raw, &text))
        })
    }

    fn change(
        &self,
        classname: &str,
        with: impl FnOnce(&str, &str) -> Option<String>,
    ) -> Result<bool, Unwritten> {
        let Some(piece) = small(classname) else {
            return Ok(false);
        };
        let Some(file) = self.file_with(&piece) else {
            return Ok(false);
        };
        let raw = std::fs::read_to_string(&file)?;
        match with(&raw, &piece).filter(|changed| *changed != raw) {
            Some(changed) => self.replace(&file, &raw, &changed, false).map(|()| true),
            None => Ok(false),
        }
    }

    /// Adds a piece, which is written out as `entry`. In a folder it goes into the one called `tier` there.
    #[must_use]
    pub fn add(&self, classname: &str, id: i32, mount: Mount, entry: &str, tier: &str) -> Added {
        let Some(piece) = small(classname) else {
            return Added::Failed;
        };
        if jsonc::read(entry).is_err() {
            return Added::Failed;
        }
        let known = reader::read(&self.source, self.longest).entries;
        if known
            .iter()
            .any(|known| small(&known.classname).as_ref() == Some(&piece))
        {
            return Added::Known;
        }
        if known.iter().any(|known| known.id == id) {
            return Added::NumberTaken;
        }
        let add = || -> Result<Added, Unwritten> {
            let Some(file) = self.file_for(tier)? else {
                return Ok(Added::Failed);
            };
            let raw = std::fs::read_to_string(&file)?;
            let Some((front, back)) =
                spot::list_of(&raw, section_of(mount)).and_then(|at| raw.split_at_checked(at))
            else {
                return Ok(Added::Failed);
            };
            self.replace(&file, &raw, &format!("{front}\n{entry},{back}"), false)?;
            Ok(Added::Added)
        };
        add().unwrap_or_else(|error| {
            tracing::error!(%error, "furniture is not added to what the client knows");
            Added::Failed
        })
    }

    /// The file for what is new.
    fn file_for(&self, tier: &str) -> io::Result<Option<PathBuf>> {
        if !self.source.is_dir() {
            return Ok(is_supported(&self.source).then(|| self.source.clone()));
        }
        let tier = crate::soundboard::trim(tier);
        let tier = if tier.is_empty() { "custom" } else { tier };
        let base = reader::plain(&self.source);
        let Some(folder) = reader::within(&base, &base, tier) else {
            return Ok(None);
        };
        std::fs::create_dir_all(&folder)?;
        if let Some(first) = reader::files_of(&base, &folder, unlimited)
            .into_iter()
            .next()
        {
            return Ok(Some(first));
        }
        let file = folder.join(NEW_FILE);
        if !file.exists() {
            std::fs::write(&file, EMPTY)?;
        }
        Ok(Some(file))
    }

    /// The file a piece is in: of several the last, which is the one that counts.
    fn file_with(&self, piece: &str) -> Option<PathBuf> {
        let has_it = |file: &PathBuf| {
            let entries = reader::read(file, self.longest).entries;
            entries
                .iter()
                .any(|entry| small(&entry.classname).as_deref() == Some(piece))
        };
        if self.source.is_dir() {
            let files = reader::files_in(&reader::plain(&self.source), unlimited);
            return files.into_iter().rev().find(has_it);
        }
        Some(self.source.clone()).filter(has_it)
    }

    /// Takes the last change of a piece back that has not been yet. What was added is removed, if `added` says that it
    /// was after the file was put aside: it tells when it last was, in seconds since 1970.
    ///
    /// # Errors
    ///
    /// When nothing is written.
    pub fn revert(
        &self,
        classname: &str,
        mount: Option<Mount>,
        added: impl FnOnce(&str) -> Option<i64>,
    ) -> Result<Reverted, Unwritten> {
        let Some(piece) = small(classname) else {
            return Ok(Reverted::NotFound);
        };
        let file = if self.source.is_dir() {
            self.file_with(&piece)
        } else {
            let is_one = is_supported(&self.source) && self.source.is_file();
            is_one.then(|| self.source.clone())
        };
        let Some(file) = file else {
            return Ok(Reverted::NotFound);
        };
        let now = Version::new(std::fs::read_to_string(&file)?, &piece, mount);
        let Some(at) = now.at else {
            return Ok(Reverted::NotFound);
        };
        let Some((aside, before)) = self.last_change(&file, &piece, mount, &now)? else {
            return Ok(Reverted::Nothing);
        };
        let Some(was_at) = before.at else {
            // Whatever nobody here added was put there by hand, and stays.
            let since = aside.millis.div_euclid(1000);
            if added(&piece).is_none_or(|at| at < since) {
                return Ok(Reverted::Nothing);
            }
            let without = spot::removed(&now.raw, &now.plain, at);
            self.replace(&file, &now.raw, &without, true)?;
            return Ok(Reverted::Removed);
        };
        let number = |of: &Version, at| {
            let spot = spot::value_of(&of.plain, at, "id")?;
            of.raw.get(spot.range()).map(str::to_owned)
        };
        if let (Some(is), Some(was)) = (number(&now, at), number(&before, was_at))
            && is != was
        {
            return Ok(Reverted::OtherNumber);
        }
        let mut changes: Vec<(Spot, &str)> = Vec::new();
        for field in CHANGEABLE {
            let is = spot::value_of(&now.plain, at, field);
            let was = spot::value_of(&before.plain, was_at, field);
            if let (Some(is), Some(was)) = (is, was)
                && let Some(text) = before.raw.get(was.range())
                && now.raw.get(is.range()) != Some(text)
            {
                changes.push((is, text));
            }
        }
        if changes.is_empty() {
            return Ok(Reverted::Nothing);
        }
        changes.sort_by_key(|(spot, _)| std::cmp::Reverse(spot.start));
        let mut text = now.raw.clone();
        for (spot, was) in changes {
            text = spot.replaced(&text, was);
        }
        self.replace(&file, &now.raw, &text, true)?;
        Ok(Reverted::Reverted)
    }

    /// The file as it was before the last change of a piece that nobody has taken back. What was put aside before a change
    /// was taken back tells which those are.
    fn last_change(
        &self,
        file: &Path,
        piece: &str,
        mount: Option<Mount>,
        now: &Version,
    ) -> io::Result<Option<(Backup, Version)>> {
        let mut later = now.values();
        let mut undone = 0_usize;
        for aside in backup::of(file)? {
            if !aside.is_dated {
                continue;
            }
            let is_short =
                std::fs::metadata(&aside.path).is_ok_and(|file| file.len() <= self.longest);
            let raw = is_short
                .then(|| std::fs::read_to_string(&aside.path).ok())
                .flatten();
            let Some(raw) = raw.filter(|raw| numbers_in(raw).is_ok()) else {
                continue;
            };
            let version = Version::new(raw, piece, mount);
            let values = version.values();
            let is_changed = values != later;
            later = values;
            if !is_changed {
                continue;
            }
            if aside.is_of_undoing {
                undone = undone.saturating_add(1);
            } else if undone > 0 {
                undone = undone.saturating_sub(1);
            } else {
                return Ok(Some((aside, version)));
            }
        }
        Ok(None)
    }

    /// Puts something else in a file, if that is safe, and the file as it was aside.
    fn replace(
        &self,
        file: &Path,
        before: &str,
        after: &str,
        is_of_undoing: bool,
    ) -> Result<(), Unwritten> {
        if let Some(why) = self.objection(before, after) {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            return Err(Unwritten::Refused(format!(
                "Refusing to write {name}: {why}"
            )));
        }
        backup::put_aside(file, is_of_undoing, self.kept)?;
        let aside = backup::beside(file);
        std::fs::write(&aside, after)?;
        std::fs::rename(&aside, file)?;
        Ok(())
    }

    /// What there is against one text in place of another.
    fn objection(&self, before: &str, after: &str) -> Option<String> {
        let Ok(is) = numbers_in(after) else {
            return Some("the result does not parse".to_owned());
        };
        // Nothing can be said of what cannot be read.
        let was = numbers_in(before).ok()?;
        let (mut gone, mut renumbered) = (0_usize, 0_usize);
        for (piece, number) in &was {
            match is.get(piece) {
                None => gone = gone.saturating_add(1),
                Some(other) if other != number => renumbered = renumbered.saturating_add(1),
                Some(_) => {}
            }
        }
        (gone.saturating_add(renumbered) > self.guard.allows(was.len())).then(|| {
            format!(
                "it would remove {gone} and renumber {renumbered} of {} furnidata entries",
                was.len()
            )
        })
    }
}

const fn section_of(mount: Mount) -> &'static str {
    match mount {
        Mount::Wall => "wallitemtypes",
        Mount::Floor => "roomitemtypes",
    }
}

fn unlimited(file: &Path) -> Result<Option<String>, Unreadable> {
    Ok(Some(std::fs::read_to_string(file)?))
}

/// A text without remarks, or as it is when one of them has no end.
fn masked(text: &str) -> String {
    jsonc::without_remarks(text).unwrap_or_else(|_| text.to_owned())
}

/// A file at some time, and where a piece is in it.
struct Version {
    raw: String,
    plain: String,
    at: Option<Spot>,
}

impl Version {
    fn new(raw: String, piece: &str, mount: Option<Mount>) -> Self {
        let plain = masked(&raw);
        let at = spot::named(&plain, piece, mount.map(section_of));
        Self { raw, plain, at }
    }

    /// What the piece has that people may change, as it is written.
    fn values(&self) -> Option<Vec<Option<String>>> {
        let at = self.at?;
        let value = |field| {
            let spot = spot::value_of(&self.plain, at, field)?;
            self.raw.get(spot.range()).map(str::to_owned)
        };
        Some(CHANGEABLE.map(value).into())
    }
}

/// The number of every piece in a file, by in which part it is and what it is called.
fn numbers_in(text: &str) -> Result<HashMap<(usize, String), String>, Unreadable> {
    let file = jsonc::read(text)?;
    let mut numbers = HashMap::new();
    let lists = SECTIONS
        .into_iter()
        .filter_map(|(section, _)| file.get(section)?.fields()?.get("furnitype")?.list());
    for (part, list) in lists.enumerate() {
        for piece in list.iter().filter_map(Tree::fields) {
            let name = piece.get("classname").filter(|name| name.is_plain());
            let Some(name) = name.and_then(Tree::text) else {
                continue;
            };
            let number = piece.get("id").map_or_else(String::new, Tree::to_string);
            let name = small(&name).unwrap_or_default();
            numbers.insert((part, name), number);
        }
    }
    Ok(numbers)
}

/// Whether a text has nothing but gaps before something else, for [`spot`].
pub(super) fn after_gaps(text: &str) -> &str {
    text.trim_start_matches(is_gap)
}
