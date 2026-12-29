//! The files a client begins with, for one that has them encrypted.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use serde::de::IgnoredAny;

use crate::gamedata::jsonc::without_remarks;
use crate::house::Settings;
use crate::json::Json;

/// Where the files are, and how much may be asked of them.
#[derive(Debug, Clone)]
pub struct Files {
    /// Whether they are to be had at all.
    pub are_there: bool,
    /// How many each address may ask for in a minute.
    pub most: u32,
    /// The folder with what a client has to know about itself.
    pub config: Folder,
    /// The folder with what there is in the hotel.
    pub gamedata: Folder,
    /// How much of them is remembered, in bytes.
    memory: usize,
    known: Arc<Mutex<Known>>,
}

/// A folder of them.
#[derive(Debug, Clone)]
pub struct Folder {
    /// Where it is, if somebody has said so.
    pub at: String,
    /// Where it is looked for otherwise.
    elsewhere: &'static [&'static str],
    /// The longest file to hand out, in bytes.
    pub longest: usize,
}

/// What was read before, with the last that was asked for at the end.
#[derive(Debug, Default)]
struct Known {
    files: HashMap<PathBuf, (SystemTime, Arc<Vec<u8>>)>,
    in_turn: VecDeque<PathBuf>,
    size: usize,
}

/// Why there is no file.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Trouble {
    Refused(String),
    Missing,
}

fn refused(why: &str) -> Trouble {
    Trouble::Refused(why.to_owned())
}

impl Files {
    pub(super) fn new(settings: &Settings) -> Self {
        let above = |number: i32, usual: usize| {
            let number = usize::try_from(number).ok();
            number.filter(|&number| number > 0).unwrap_or(usual)
        };
        let config = settings.number("nitro.secure.config.max_file_bytes", 2_097_152);
        let gamedata = settings.number("nitro.secure.gamedata.max_file_bytes", 16_777_216);
        let memory = settings.number("nitro.secure.cache.max_bytes", 134_217_728);
        let most: i32 = settings.number("nitro.secure.assets.requests_per_minute", 300);
        Self {
            are_there: settings.flag("nitro.secure.assets.enabled", true),
            most: u32::try_from(most)
                .ok()
                .filter(|&most| most > 0)
                .unwrap_or(300),
            config: Folder {
                at: settings.text("nitro.secure.config.root", ""),
                elsewhere: &[
                    "../Octane/public/configuration",
                    "../../Octane/public/configuration",
                    "Octane/public/configuration",
                    "../Nitro-V3/public",
                    "../../Nitro-V3/public",
                    "Nitro-V3/public",
                ],
                longest: above(config, 2_097_152),
            },
            gamedata: Folder {
                at: settings.text("nitro.secure.gamedata.root", ""),
                elsewhere: &[
                    "../Nitro-V3/public/nitro/gamedata",
                    "../../Nitro-V3/public/nitro/gamedata",
                    "Nitro-V3/public/nitro/gamedata",
                ],
                longest: above(gamedata, 16_777_216),
            },
            memory: above(memory, 134_217_728),
            known: Arc::default(),
        }
    }

    /// Reads a file, without the gaps if it is JSON.
    pub(super) fn read(&self, folder: &Folder, name: &str) -> Result<Arc<Vec<u8>>, Trouble> {
        let name = name_of(name)?;
        let file = folder.root().ok_or(Trouble::Missing)?.join(&name);
        // A part that goes up has been refused already, so it cannot be anywhere else.
        if !file.components().all(|part| part != Component::ParentDir) {
            return Err(refused("Invalid file."));
        }
        let about = fs::metadata(&file).map_err(|_| Trouble::Missing)?;
        if !about.is_file() {
            return Err(Trouble::Missing);
        }
        if usize::try_from(about.len()).map_or(true, |length| length > folder.longest) {
            return Err(refused("File too large."));
        }
        let changed = about.modified().map_err(|_| Trouble::Missing)?;
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(bytes) = known.get(&file, changed) {
            return Ok(bytes);
        }
        drop(known);
        let mut bytes = fs::read(&file).map_err(|_| Trouble::Missing)?;
        if name.to_lowercase().ends_with(".json") {
            bytes = without_gaps(bytes);
        }
        let bytes = Arc::new(bytes);
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known.put(file, changed, &bytes, self.memory);
        Ok(bytes)
    }
}

impl Folder {
    fn root(&self) -> Option<PathBuf> {
        let is_there = |path: &&Path| path.is_dir();
        let root = match self.at.as_str() {
            "" => self.elsewhere.iter().map(Path::new).find(is_there),
            at => Some(Path::new(at)),
        };
        let root = root.map(std::path::absolute)?.ok()?;
        // Going up is done here, so that what is left of it can only have come from whoever asks.
        let mut plain = PathBuf::new();
        for part in root.components() {
            match part {
                Component::ParentDir => {
                    plain.pop();
                }
                part => plain.push(part),
            }
        }
        Some(plain)
    }
}

impl Known {
    fn get(&mut self, file: &Path, changed: SystemTime) -> Option<Arc<Vec<u8>>> {
        let (at, bytes) = self.files.get(file)?;
        let bytes = Arc::clone(bytes);
        let is_current = *at == changed;
        self.in_turn.retain(|known| known != file);
        if is_current {
            self.in_turn.push_back(file.to_path_buf());
            return Some(bytes);
        }
        self.files.remove(file);
        self.size = self.size.saturating_sub(bytes.len());
        None
    }

    fn put(&mut self, file: PathBuf, changed: SystemTime, bytes: &Arc<Vec<u8>>, most: usize) {
        self.forget(&file);
        if bytes.len() > most {
            return;
        }
        self.size = self.size.saturating_add(bytes.len());
        self.files
            .insert(file.clone(), (changed, Arc::clone(bytes)));
        self.in_turn.push_back(file);
        while self.size > most
            && let Some(first) = self.in_turn.front().cloned()
        {
            self.forget(&first);
        }
    }

    fn forget(&mut self, file: &Path) {
        if let Some((_, bytes)) = self.files.remove(file) {
            self.size = self.size.saturating_sub(bytes.len());
        }
        self.in_turn.retain(|known| known != file);
    }
}

/// The name of a file within its folder, of what is asked for.
fn name_of(asked: &str) -> Result<String, Trouble> {
    let name = decoded(asked).map_err(Trouble::Refused)?;
    let name = name.replace('\\', "/");
    let name = name.split(['?', '#']).next().unwrap_or_default();
    let name = name.trim_start_matches('/');
    if name.is_empty() || name.contains("..") || name.contains([':', '\0']) {
        return Err(refused("Invalid file."));
    }
    Ok(name.to_owned())
}

/// JSON without what is only there to look at. What is no JSON stays as it is.
fn without_gaps(bytes: Vec<u8>) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return bytes;
    };
    let is_json = |text: &str| serde_json::from_str::<IgnoredAny>(text).is_ok();
    let text = if is_json(text) {
        text.to_owned()
    } else {
        match without_remarks(text) {
            Ok(text) if is_json(&text) => text,
            _ => return bytes,
        }
    };
    let mut plain = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find('"') {
        let (before, from) = rest.split_at(at);
        plain.extend(before.chars().filter(|&sign| !is_gap(sign)));
        let mut is_escaped = false;
        let end = from.char_indices().skip(1).find(|&(_, sign)| {
            let is_end = sign == '"' && !is_escaped;
            is_escaped = sign == '\\' && !is_escaped;
            is_end
        });
        let end = end.map_or(from.len(), |(at, _)| at.saturating_add(1));
        let (word, after) = from.split_at(end);
        match serde_json::from_str::<String>(word) {
            Ok(word) => plain.push_str(&Json::Text(word).to_string()),
            Err(_) => plain.push_str(word),
        }
        rest = after;
    }
    plain.extend(rest.chars().filter(|&sign| !is_gap(sign)));
    plain.into_bytes()
}

const fn is_gap(sign: char) -> bool {
    matches!(sign, ' ' | '\t' | '\r' | '\n')
}

/// What follows the `?` in what is asked for.
#[derive(Debug)]
pub(crate) struct Asked(Vec<(String, String)>);

impl Asked {
    pub(crate) fn read(target: &str) -> Option<Self> {
        let target = target.split('#').next().unwrap_or_default();
        let asked = target.split_once('?').map_or("", |(_, asked)| asked);
        let parts = asked.split(['&', ';']).filter(|part| !part.is_empty());
        parts
            .map(|part| {
                let (name, value) = part.split_once('=').unwrap_or((part, ""));
                Some((decoded(name).ok()?, decoded(value).ok()?))
            })
            .collect::<Option<_>>()
            .map(Self)
    }

    /// The first of this name, or nothing.
    pub(crate) fn first(&self, name: &str) -> &str {
        self.any(name).unwrap_or_default()
    }

    /// The first of this name, if there is one.
    pub(crate) fn any(&self, name: &str) -> Option<&str> {
        let found = self.0.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str())
    }
}

/// What is meant by a text in an address, or what Java says is wrong with it.
fn decoded(text: &str) -> Result<String, String> {
    const WRONG: &str = "URLDecoder: Incomplete trailing escape (%) pattern";
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        rest = after;
        match byte {
            b'+' => bytes.push(b' '),
            b'%' => {
                let (code, after) = after.split_at_checked(2).ok_or(WRONG)?;
                let mut byte = 0;
                for &sign in code {
                    let sign = char::from(sign);
                    let digit = sign.to_digit(16).and_then(|digit| u8::try_from(digit).ok());
                    let digit = digit.ok_or_else(|| {
                        format!(
                            "URLDecoder: Illegal hex characters in escape (%) pattern - not a hexadecimal digit: \"{sign}\" = {}",
                            u32::from(sign)
                        )
                    })?;
                    byte = byte << 4 | digit;
                }
                bytes.push(byte);
                rest = after;
            }
            byte => bytes.push(byte),
        }
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
