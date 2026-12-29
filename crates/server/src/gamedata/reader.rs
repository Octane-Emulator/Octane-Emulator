//! Reading what the client knows of furniture: from one file, or from a folder with several of them, of which the
//! later count for more.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use polaris_game::furniture::Mount;

use super::jsonc::{self, Unreadable, is_supported};
use super::tree::{Fields, Tree};
use crate::clothing::sets_in;

/// The folders within a folder, when it does not say itself which there are.
const TIERS: [&str; 3] = ["core", "custom", "seasonal"];

/// What a file is called that says which others there are.
const MANIFESTS: [&str; 2] = ["manifest.jsonc", "manifest.json"];

/// The two parts of a file, and which furniture they are of.
pub(super) const SECTIONS: [(&str, Mount); 2] = [
    ("roomitemtypes", Mount::Floor),
    ("wallitemtypes", Mount::Wall),
];

/// The number that says that something is clothing.
const CLOTHING: i32 = 23;

/// What the client knows of a piece of furniture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its number, by which its drawing is found.
    pub id: i32,
    /// What it is called in the database.
    pub classname: String,
    /// Whether it stands or hangs.
    pub mount: Mount,
    /// What people call it.
    pub name: String,
    /// What is said of it.
    pub description: String,
}

/// Everything that was read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reading {
    /// The furniture.
    pub entries: Vec<Entry>,
    /// Which way what stands usually faces.
    pub ways: HashMap<String, i32>,
    /// Which clothing is in what, each once.
    pub clothing: Vec<(String, String)>,
    /// The colour of what stands or hangs and has one, by its name in small letters.
    pub colours: HashMap<String, [u8; 3]>,
}

/// The name of a piece without its colour, written small. Nothing is no name.
pub(super) fn without_colour(classname: &str) -> Option<String> {
    let name = classname.split('*').next().unwrap_or_default();
    small(name)
}

/// The name of a piece, written small. Nothing is no name.
pub(crate) fn small(classname: &str) -> Option<String> {
    let name = crate::soundboard::trim(classname).to_lowercase();
    (!name.is_empty()).then_some(name)
}

/// Reads all there is, of which no file may be longer than so many bytes. What cannot be read is left out.
#[must_use]
pub fn read(source: &Path, longest: u64) -> Reading {
    let mut reading = Reading::default();
    if source.is_dir() {
        for file in files_in(source, |file| capped(file, longest)) {
            if let Err(error) = file_into(&file, longest, &mut reading) {
                tracing::warn!(file = %file.display(), %error, "a file about furniture is not read to its end");
            }
        }
    } else if source.exists()
        && is_supported(source)
        && let Err(error) = file_into(source, longest, &mut reading)
    {
        tracing::warn!(file = %source.display(), %error, "the file about furniture cannot be read");
        reading.entries.clear();
    }
    reading
}

/// The files of a folder that has several, in the order in which they count. `look` reads those that say which.
pub(super) fn files_in(
    folder: &Path,
    look: impl Fn(&Path) -> Result<Option<String>, Unreadable>,
) -> Vec<PathBuf> {
    let tiers = listed(folder, "tiers", &look).unwrap_or_else(|| TIERS.map(str::to_owned).into());
    let base = plain(folder);
    let mut files = Vec::new();
    for tier in tiers {
        let Some(tier) = within(&base, folder, &tier).filter(|tier| tier.is_dir()) else {
            continue;
        };
        files.extend(files_of(&base, &tier, &look));
    }
    files
}

/// The files of one folder in such a folder.
pub(super) fn files_of(
    base: &Path,
    tier: &Path,
    look: impl Fn(&Path) -> Result<Option<String>, Unreadable>,
) -> Vec<PathBuf> {
    let names = listed(tier, "files", look).unwrap_or_default();
    let files = names.iter().filter_map(|name| within(base, tier, name));
    files
        .filter(|file| file.is_file() && is_supported(file))
        .collect()
}

/// Something in a folder, unless it leads out of that.
pub(super) fn within(base: &Path, folder: &Path, name: &str) -> Option<PathBuf> {
    let path = plain(&folder.join(name));
    path.starts_with(base).then_some(path)
}

/// A path from the root on, without steps back in it.
pub(super) fn plain(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                plain.pop();
            }
            _ => plain.push(part),
        }
    }
    plain
}

/// What a folder says is in it. Nothing when it says nothing.
fn listed(
    folder: &Path,
    what: &'static str,
    look: impl Fn(&Path) -> Result<Option<String>, Unreadable>,
) -> Option<Vec<String>> {
    let named = |file: &Path| -> Result<Option<Vec<String>>, Unreadable> {
        let Some(text) = look(file)? else {
            return Ok(None);
        };
        let manifest = jsonc::read(&text)?;
        let Some(all) = manifest.get(what).and_then(Tree::list) else {
            return Ok(None);
        };
        let all: Option<Vec<String>> = all.iter().map(Tree::text).collect();
        let all = all.ok_or(Unreadable::Odd(what))?;
        Ok((!all.is_empty()).then_some(all))
    };
    let files = MANIFESTS.map(|name| folder.join(name));
    let mut files = files.into_iter().filter(|file| file.exists());
    files.find_map(|file| {
        named(&file).unwrap_or_else(|error| {
            tracing::warn!(file = %file.display(), %error, "a list of files about furniture cannot be read");
            None
        })
    })
}

/// What is in a file, unless it is too long.
fn capped(file: &Path, longest: u64) -> Result<Option<String>, Unreadable> {
    let length = std::fs::metadata(file)?.len();
    if length > longest {
        tracing::warn!(file = %file.display(), length, longest, "a file about furniture is too long");
        return Ok(None);
    }
    Ok(Some(std::fs::read_to_string(file)?))
}

fn file_into(file: &Path, longest: u64, reading: &mut Reading) -> Result<(), Unreadable> {
    match capped(file, longest)? {
        Some(text) => all_of(&jsonc::read(&text)?, reading),
        None => Ok(()),
    }
}

/// Goes through what a file has in one of its parts.
pub(super) fn furniture_in<'a>(
    file: &'a Fields,
    section: &'static str,
) -> Result<&'a [Tree], Unreadable> {
    let Some(section_of) = file.get(section) else {
        return Ok(&[]);
    };
    let fields = section_of.fields().ok_or(Unreadable::Odd(section))?;
    fields.get("furnitype").map_or(Ok(&[]), |all| {
        all.list().ok_or(Unreadable::Odd("furnitype"))
    })
}

fn all_of(file: &Fields, reading: &mut Reading) -> Result<(), Unreadable> {
    for (section, mount) in SECTIONS {
        for piece in furniture_in(file, section)? {
            let piece = piece.fields().ok_or(Unreadable::Odd("furnitype"))?;
            let given = |name| piece.get(name).filter(|value| **value != Tree::Nothing);
            let (Some(id), Some(classname)) = (given("id"), given("classname")) else {
                continue;
            };
            // What the emulator does not take for a number or a text ends the file, but only once the two that
            // stand apart have been noted.
            let named = classname.text();
            if let Some(classname) = &named {
                if mount == Mount::Floor {
                    note_way(piece, classname, &mut reading.ways);
                }
                note_clothing(piece, classname, &mut reading.clothing);
                note_colour(piece, classname, &mut reading.colours);
            }
            let text = |name| given(name).map_or(Some(String::new()), Tree::text);
            reading.entries.push(Entry {
                id: id.whole().ok_or(Unreadable::Odd("id"))?,
                classname: named.ok_or(Unreadable::Odd("classname"))?,
                mount,
                name: text("name").ok_or(Unreadable::Odd("name"))?,
                description: text("description").ok_or(Unreadable::Odd("description"))?,
            });
        }
    }
    Ok(())
}

fn note_way(piece: &Fields, classname: &str, ways: &mut HashMap<String, i32>) {
    let way = piece.get("defaultdir").filter(|way| way.is_plain());
    let way = way.and_then(Tree::whole).filter(|way| (0..8).contains(way));
    if let (Some(way), Some(name)) = (way, without_colour(classname)) {
        ways.insert(name, way);
    }
}

/// Of several of the same name the last counts, whether it has a colour or not.
fn note_colour(piece: &Fields, classname: &str, colours: &mut HashMap<String, [u8; 3]>) {
    let Some(name) = small(classname) else {
        return;
    };
    match swatch(piece) {
        Some(colour) => colours.insert(name, colour),
        None => colours.remove(&name),
    };
}

/// The colour the client shows for a piece: of those of its parts the last that is not white, or the first if all are.
fn swatch(piece: &Fields) -> Option<[u8; 3]> {
    const WHITE: [u8; 3] = [255; 3];
    let parts = piece.get("partcolors")?.fields()?.get("color")?.list()?;
    let mut swatch = None;
    for part in parts {
        // What is no text at all makes the emulator give up on the piece.
        let part = part.text()?;
        if let Some(colour) = colour_in(&part).filter(|&c| swatch.is_none() || c != WHITE) {
            swatch = Some(colour);
        }
    }
    swatch
}

/// A colour as it is written: six signs, with or without a `#`.
fn colour_in(text: &str) -> Option<[u8; 3]> {
    let text = crate::soundboard::trim(text);
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([red, green, blue])
}

fn note_clothing(piece: &Fields, classname: &str, clothing: &mut Vec<(String, String)>) {
    let plain = |name| piece.get(name).filter(|value| value.is_plain());
    if plain("specialtype").and_then(Tree::whole) != Some(CLOTHING) {
        return;
    }
    let sets = plain("customparams").and_then(Tree::text);
    let Some(sets) = sets.and_then(|details| sets_in(&details)) else {
        return;
    };
    let name = crate::soundboard::trim(classname);
    // What only has another colour is the same clothing.
    let is_known = clothing.iter().any(|(known, _)| known == name);
    if !name.is_empty() && !name.contains('*') && !is_known {
        clothing.push((name.to_owned(), sets));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_has_the_colour_of_its_last_part_that_is_not_white() {
        let colour = |parts: &str| {
            let file = format!(
                r#"{{"roomitemtypes":{{"furnitype":[{{"id":1,"classname":"Chair*2","partcolors":{parts}}}]}}}}"#
            );
            let mut reading = Reading::default();
            all_of(&jsonc::read(&file).unwrap(), &mut reading).unwrap();
            reading.colours.get("chair*2").copied()
        };
        let of = |colours: &str| colour(&format!(r#"{{"color":[{colours}]}}"#));
        assert_eq!(of(r##""#ff0000","00FF10","#ffffff""##), Some([0, 255, 16]));
        assert_eq!(of(r##""#ffffff","#ffffff""##), Some([255; 3]));
        assert_eq!(of(r##""#fff","","0""##), None);
        assert_eq!(of(r##""#ff0000",null"##), None);
        assert_eq!((of(""), colour("null"), colour("[]")), (None, None, None));
    }
}
