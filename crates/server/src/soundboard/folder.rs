//! A folder with sounds, which somebody only has to put files in: they are given names the client can find them by, are
//! added to its list, and get a pad each.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use super::manifest;
use super::{LONGEST_NAME, is_classname, trim};
use crate::chat::shorten;
use crate::json::Json;

/// What files with sounds end with.
const ENDINGS: [&str; 4] = ["mp3", "ogg", "wav", "m4a"];
/// The colours of pads, of which each gets one by its name.
const TONES: [&str; 4] = ["blue", "green", "gold", "purple"];
/// How many digits a file begins with that has a number of wherever it came from, and not one that is part of its name.
const LONG_NUMBER: usize = 6;

/// Where the sounds are, and what becomes of those that are new.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FolderCare {
    /// The folder, or nothing if there is none.
    pub sounds: String,
    /// The list of the client, or nothing.
    pub manifest: String,
    /// The category new ones are in, or nothing for the first there is.
    pub category: String,
    /// The lowest rank that may press their pads.
    pub rank: i32,
    /// How many seconds somebody waits before they press the same again.
    pub pause: i32,
}

/// Why the folder could not be gone through.
#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    /// It is not there, or is something else.
    #[error("Not a folder: {}", .0.display())]
    NoFolder(PathBuf),
    /// The list is not one.
    #[error("The sound manifest is not a JSON object: {}", .0.display())]
    NoObject(PathBuf),
    /// The list cannot be read.
    #[error("The sound manifest is not JSON: {0}")]
    Unreadable(serde_json::Error),
    /// Something in the list is no text.
    #[error("Something in the sound manifest has a \"{0}\" that is no text")]
    NoText(String),
    /// A file cannot be read, written or called something else.
    #[error("{0}")]
    File(#[from] io::Error),
}

/// What came of a new pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Added {
    /// There is one.
    Done,
    /// There is none for this sound.
    Skipped,
    /// There is none, and there will be none for any other.
    Stopped,
}

/// What has changed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// The files that are called something else, with what they are called now.
    pub renamed: Vec<String>,
    /// The sounds the client's list has now.
    pub listed: Vec<String>,
    /// The sounds there is a pad for now.
    pub added: Vec<String>,
    /// How many files were as they should be.
    pub unchanged: usize,
    /// Whether there was no pad for some because there can be no more.
    pub has_stopped: bool,
}

/// Goes through the folder. `has_pad` says whether there is one for a sound already, and `add` makes one, given what the
/// client knows the sound by and what is to be on the pad.
///
/// # Errors
///
/// [`SyncError`] when it cannot be gone through. What has been done by then stays done, as in the emulator.
pub fn sync(
    care: &FolderCare,
    has_pad: impl Fn(&str) -> bool,
    mut add: impl FnMut(&str, &str) -> Added,
) -> Result<Report, SyncError> {
    let (folder, path) = (Path::new(&care.sounds), Path::new(&care.manifest));
    if !folder.is_dir() {
        return Err(SyncError::NoFolder(folder.to_owned()));
    }
    let mut manifest = manifest::read(path)?;
    let mut list = Listed::new(&manifest)?;
    let category = category_in(&manifest, &care.category)?;
    let mut report = Report::default();
    for file in files_in(folder)? {
        let Some((stem, ending)) = file.rsplit_once('.') else {
            continue;
        };
        let title = title_for(stem);
        let is_listed = list.files.contains(&file.to_lowercase());
        let name = if is_listed {
            list.name_of(&file)?
        } else {
            let ending = ending.to_lowercase();
            let name = list.free_name(&name_for(stem), folder, &ending, &file)?;
            let called = format!("{name}.{ending}");
            if called != file {
                fs::rename(folder.join(&file), folder.join(&called))?;
                report.renamed.push(format!("{file} -> {called}"));
            }
            list.add(&name, &title, called, &category);
            report.listed.push(name.clone());
            Some(name)
        };
        let mut has_changed = !is_listed;
        if let Some(name) = name.filter(|name| !report.has_stopped && !has_pad(name)) {
            match add(&name, &title) {
                Added::Done => {
                    report.added.push(name);
                    has_changed = true;
                }
                Added::Skipped => {}
                Added::Stopped => report.has_stopped = true,
            }
        }
        report.unchanged = report.unchanged.saturating_add(usize::from(!has_changed));
    }
    if !report.listed.is_empty() {
        manifest.put("soundboard", Json::List(list.entries));
        manifest::write(path, &manifest)?;
    }
    Ok(report)
}

/// What the client's list has of sounds.
struct Listed {
    entries: Vec<Json>,
    /// What it knows them by.
    names: HashSet<String>,
    /// The files they are in.
    files: HashSet<String>,
}

impl Listed {
    fn new(manifest: &Json) -> Result<Self, SyncError> {
        let entries = manifest.list("soundboard").to_vec();
        let all = |part| {
            let texts = entries
                .iter()
                .map(|entry| manifest::text(entry, part))
                .filter_map(Result::transpose);
            texts
                .map(|text| Ok(text?.to_lowercase()))
                .collect::<Result<_, SyncError>>()
        };
        let (names, files) = (all("classname")?, all("file")?);
        Ok(Self {
            entries,
            names,
            files,
        })
    }

    /// What the client knows the sound in a file by, if it can.
    fn name_of(&self, file: &str) -> Result<Option<String>, SyncError> {
        let file = file.to_lowercase();
        for entry in &self.entries {
            let is_it =
                manifest::text(entry, "file")?.is_some_and(|its| its.to_lowercase() == file);
            if let Some(name) = manifest::text(entry, "classname")?.filter(|_| is_it) {
                let name = trim(&name).to_lowercase();
                return Ok(is_classname(&name).then_some(name));
            }
        }
        Ok(None)
    }

    /// The first of a name and the same with a number after it that nothing else is called.
    fn free_name(
        &self,
        name: &str,
        folder: &Path,
        ending: &str,
        file: &str,
    ) -> Result<String, SyncError> {
        let others = (2_u32..).map(|number| format!("{name}_{number}"));
        for name in std::iter::once(name.to_owned()).chain(others) {
            if !self.names.contains(&name) && !is_taken(folder, &format!("{name}.{ending}"), file)?
            {
                return Ok(name);
            }
        }
        Err(io::Error::other("there is no name left").into())
    }

    fn add(&mut self, name: &str, title: &str, file: String, category: &str) {
        let text = |text: &str| Json::Text(text.to_owned());
        let mut entry = Json::Object(Vec::new());
        entry.put("classname", text(name));
        entry.put("name", text(title));
        entry.put("file", text(&file));
        if !category.is_empty() {
            entry.put("category", text(category));
        }
        entry.put("tone", text(tone_of(name)));
        let mut keywords = Vec::new();
        for word in title.to_lowercase().split(is_separator) {
            let word = Json::Text(word.to_owned());
            if word != text("") && !keywords.contains(&word) {
                keywords.push(word);
            }
        }
        entry.put("keywords", Json::List(keywords));
        self.entries.push(entry);
        self.names.insert(name.to_owned());
        self.files.insert(file);
    }
}

/// Whether a file could not be called this, for another is.
fn is_taken(folder: &Path, name: &str, file: &str) -> io::Result<bool> {
    let wanted = folder.join(name);
    if name == file || fs::symlink_metadata(&wanted).is_err() {
        return Ok(false);
    }
    // Where large and small letters are the same this may be the very file.
    Ok(fs::canonicalize(wanted)? != fs::canonicalize(folder.join(file))?)
}

/// The names of all files with sounds, sorted as the emulator does.
fn files_in(folder: &Path) -> io::Result<Vec<String>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            tracing::warn!(file = ?entry.file_name(), "a sound is called something that cannot be read");
            continue;
        };
        let is_sound = name.rsplit_once('.').is_some_and(|(stem, ending)| {
            !stem.is_empty() && ENDINGS.contains(&ending.to_lowercase().as_str())
        });
        if is_sound && entry.file_type()?.is_file() {
            files.push(name);
        }
    }
    files.sort_by(|one, other| one.encode_utf16().cmp(other.encode_utf16()));
    Ok(files)
}

fn category_in(manifest: &Json, wanted: &str) -> Result<String, SyncError> {
    if !is_blank(wanted) {
        return Ok(trim(wanted).to_owned());
    }
    for category in manifest.list("categories") {
        if let Some(id) = manifest::text(category, "id")? {
            return Ok(id);
        }
    }
    Ok(String::new())
}

/// What a client knows the sound in a file by that is called this, but for its ending.
#[must_use]
pub fn name_for(stem: &str) -> String {
    let plain = without_number(stem).unwrap_or(stem);
    let plain: String = plain
        .nfd()
        .filter(|sign| !is_combining_mark(*sign))
        .collect();
    let is_sign = |sign: char| sign.is_ascii_lowercase() || sign.is_ascii_digit();
    let plain = plain.to_lowercase();
    let words = plain.split(|sign| !is_sign(sign));
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    if words.is_empty() {
        return "sound".to_owned();
    }
    // There is room left for a number.
    shorten(&words.join("_"), LONGEST_NAME.saturating_sub(4)).to_owned()
}

/// What is on the pad of a sound in a file that is called this, but for its ending.
#[must_use]
pub fn title_for(stem: &str) -> String {
    let plain = without_number(stem).unwrap_or_else(|| trim(stem));
    let words = plain.split(is_separator).filter(|word| !word.is_empty());
    let spaced = words.collect::<Vec<_>>().join(" ");
    let spaced = trim(&spaced);
    let mut signs = spaced.chars();
    let Some(first) = signs.next() else {
        return "Sound".to_owned();
    };
    let name = format!("{}{}", capital(first), signs.as_str());
    let short = shorten(&name, LONGEST_NAME);
    // Where the emulator cuts a sign in two, its database makes a question mark of the half that is left.
    let is_cut = short.len() < name.len() && short.encode_utf16().count() < LONGEST_NAME;
    format!("{}{}", trim(short), if is_cut { "?" } else { "" })
}

/// The large letter for one, if that is one as well and the emulator sees it as one.
fn capital(sign: char) -> char {
    let mut large = sign.to_uppercase();
    match (large.next(), large.next()) {
        (Some(one), None) if sign.len_utf16() == 1 => one,
        _ => sign,
    }
}

/// What a file is called without the long number it may begin with, if anything is left then.
fn without_number(stem: &str) -> Option<&str> {
    let stem = trim(stem);
    let name = stem.trim_start_matches(|sign: char| sign.is_ascii_digit());
    let digits = stem.len().saturating_sub(name.len());
    let name = if digits < LONG_NUMBER {
        stem
    } else {
        name.trim_start_matches(|sign| is_separator(sign) || sign == '.')
    };
    (!is_blank(name)).then_some(name)
}

const fn is_separator(sign: char) -> bool {
    matches!(sign, ' ' | '\t'..='\r' | '_' | '-')
}

/// Whether a sign is blank. Blanks at which no line may end are not.
fn is_a_blank(sign: char) -> bool {
    match sign {
        '\u{85}' | '\u{a0}' | '\u{2007}' | '\u{202f}' => false,
        '\u{1c}'..='\u{1f}' => true,
        _ => sign.is_whitespace(),
    }
}

/// Whether there is nothing to see of a text.
pub(crate) fn is_blank(text: &str) -> bool {
    text.chars().all(is_a_blank)
}

/// Takes off what is blank at both ends.
pub(crate) fn strip(text: &str) -> &str {
    text.trim_matches(is_a_blank)
}

/// The colour of a pad, which goes by the number Java has for a text.
fn tone_of(name: &str) -> &'static str {
    let hash = name.encode_utf16().fold(0_i32, |hash, sign| {
        hash.wrapping_mul(31).wrapping_add(i32::from(sign))
    });
    let at = usize::try_from(hash.rem_euclid(4)).unwrap_or_default();
    TONES.get(at).copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{name_for, title_for};

    #[test]
    fn a_file_is_called_something_a_client_can_find() {
        assert_eq!(name_for("1234567 - Caffè  Però!"), "caffe_pero");
        assert_eq!(name_for("12345 bells"), "12345_bells");
        assert_eq!(name_for("123456"), "123456");
        assert_eq!(name_for("???"), "sound");
        assert_eq!(name_for(&"x".repeat(80)).len(), 60);
    }

    #[test]
    fn a_pad_says_what_the_file_did() {
        assert_eq!(title_for("1234567_big__bell-ring"), "Big bell ring");
        assert_eq!(title_for("ß"), "ß");
        assert_eq!(title_for("--"), "Sound");
        assert_eq!(title_for("123456"), "123456");
    }
}
