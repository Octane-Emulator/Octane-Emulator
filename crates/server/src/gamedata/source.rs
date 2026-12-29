//! Where the files are that say what the client knows of furniture.

use std::path::{Path, PathBuf};

use super::GamedataCare;
use super::download::Downloads;
use super::jsonc::{self, Unreadable, is_supported};
use super::tree::{Fields, Tree};

/// The setting that says where it is, unless the client's own settings do.
const PATH: &str = "items.furnidata.path";

/// How many names in an address are put in.
const MOST_NAMES: usize = 10;

/// How looking for it went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// It is known where it is.
    Resolved,
    /// It should be somewhere, and is not.
    SourceMissing,
    /// No setting says where it is.
    ConfigMissing,
    /// It is called after something that is not known.
    UnresolvedPlaceholder,
    /// Something is wrong with what the settings say.
    Error,
}

impl Status {
    /// What clients are told.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Resolved => "RESOLVED",
            Self::SourceMissing => "SOURCE_MISSING",
            Self::ConfigMissing => "CONFIG_MISSING",
            Self::UnresolvedPlaceholder => "UNRESOLVED_PLACEHOLDER",
            Self::Error => "ERROR",
        }
    }
}

/// Where it is, as far as that is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The file or folder.
    pub path: Option<PathBuf>,
    /// Whether it is a folder with several files.
    pub is_folder: bool,
    /// How looking for it went.
    pub status: Status,
    /// The same in words.
    pub message: String,
}

impl Source {
    /// One that came of looking.
    pub(super) fn new(
        path: Option<PathBuf>,
        is_folder: bool,
        status: Status,
        message: impl Into<String>,
    ) -> Self {
        Self {
            path,
            is_folder,
            status,
            message: message.into(),
        }
    }

    /// The file or folder, if it is there.
    #[must_use]
    pub fn found(&self) -> Option<&Path> {
        let is_known = self.status == Status::Resolved;
        self.path
            .as_deref()
            .filter(|path| is_known && path.exists())
    }
}

/// Looks for it: by what the client's settings say, then in the folder of its assets, and then where the hotel's own
/// setting says.
#[must_use]
pub fn find(care: &GamedataCare, downloads: &Downloads) -> Source {
    let care = Places {
        renderer: &care.renderer,
        assets: &care.assets,
        path: &care.path,
    };
    care.look(downloads)
}

/// What the settings say of where it is.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Places<'a> {
    /// The settings of the client.
    pub(crate) renderer: &'a str,
    /// The folder of its assets.
    pub(crate) assets: &'a str,
    /// The hotel's own setting.
    pub(crate) path: &'a str,
}

impl Places<'_> {
    /// Looks in each of them.
    pub(crate) fn look(self, downloads: &Downloads) -> Source {
        if !self.renderer.is_empty() {
            let assets = (!self.assets.is_empty()).then(|| tidy(self.assets));
            let found = as_the_client(&tidy(self.renderer), assets.as_deref());
            let is_told = found.status == Status::UnresolvedPlaceholder;
            if is_told || found.found().is_some() {
                return found;
            }
        }
        let beside = (!self.assets.is_empty()).then(|| in_assets(&tidy(self.assets)));
        if let Some(found) = beside.as_ref().filter(|found| found.found().is_some()) {
            return found.clone();
        }
        if !self.path.is_empty() {
            return if is_address(self.path) {
                downloads.find(self.path)
            } else {
                where_told(self.path)
            };
        }
        beside.unwrap_or_else(|| {
            let why = "No furnidata source config found";
            Source::new(None, false, Status::ConfigMissing, why)
        })
    }
}

/// A path as the emulator writes it: with one stroke between two names, and none at the end.
fn tidy(path: &str) -> PathBuf {
    let start = if path.starts_with('/') { "/" } else { "" };
    let names: Vec<&str> = path.split('/').filter(|name| !name.is_empty()).collect();
    PathBuf::from(format!("{start}{}", names.join("/")))
}

/// Whether something is an address on the web.
pub(crate) fn is_address(text: &str) -> bool {
    let text = crate::soundboard::trim(text).to_lowercase();
    text.starts_with("http://") || text.starts_with("https://")
}

fn where_told(told: &str) -> Source {
    let path = tidy(told);
    let is_folder = path.is_dir();
    if !is_folder && !is_supported(&path) {
        let why = format!(
            "{PATH} must be a local .json/.jsonc file, a furnidata folder or an http(s) URL, not \"{told}\""
        );
        return Source::new(Some(path), false, Status::Error, why);
    }
    if path.exists() {
        let how = format!("{PATH} fallback");
        return Source::new(Some(path), is_folder, Status::Resolved, how);
    }
    let why = format!("{PATH} fallback does not exist");
    Source::new(Some(path), is_folder, Status::SourceMissing, why)
}

fn in_assets(assets: &Path) -> Source {
    let several = assets.join("furnidata");
    if several.is_dir() {
        let how = "asset base split furnidata";
        return Source::new(Some(several), true, Status::Resolved, how);
    }
    let one = assets.join("FurnitureData.json");
    if one.exists() {
        let how = "asset base FurnitureData.json";
        return Source::new(Some(one), false, Status::Resolved, how);
    }
    let why = "No furnidata or FurnitureData.json under asset base";
    Source::new(Some(assets.to_owned()), true, Status::SourceMissing, why)
}

/// Where the settings of the client say that it is.
fn as_the_client(settings: &Path, assets: Option<&Path>) -> Source {
    let at =
        |path: &Path, status, why: &str| Source::new(Some(path.to_owned()), false, status, why);
    let nowhere = |status, why: &str| Source::new(None, false, status, why);
    if !settings.exists() {
        return at(
            settings,
            Status::SourceMissing,
            "renderer-config path does not exist",
        );
    }
    if !is_supported(settings) {
        let why = "Unsupported renderer-config format; use .json or .jsonc";
        return at(settings, Status::Error, why);
    }
    let read = std::fs::read_to_string(settings).map_err(Unreadable::from);
    let address = read
        .and_then(|text| jsonc::read(&text))
        .and_then(|settings| {
            expanded(&settings, "furnidata.url").ok_or(Unreadable::Odd("furnidata.url"))
        });
    let address = match address {
        Ok(address) => address,
        Err(error) => return nowhere(Status::Error, &error.to_string()),
    };
    if crate::soundboard::folder::is_blank(&address) {
        return nowhere(Status::ConfigMissing, "furnidata.url is missing");
    }
    if without_question(&address).contains("${") {
        return nowhere(Status::UnresolvedPlaceholder, &address);
    }
    let Some(found) = on_disk(assets, &address) else {
        return nowhere(
            Status::ConfigMissing,
            "furni.editor.asset.base.path is missing",
        );
    };
    let path = found.path.clone().unwrap_or_default();
    if !found.is_folder && !is_supported(&path) {
        let why = "Unsupported furnidata format; use .json or .jsonc";
        return at(&path, Status::Error, why);
    }
    if !path.exists() {
        let why = "Resolved source does not exist";
        return Source::new(Some(path), found.is_folder, Status::SourceMissing, why);
    }
    found
}

/// A setting of the client, with the others in it that it is called after. Nothing if one of them is no text.
fn expanded(settings: &Fields, name: &str) -> Option<String> {
    let Some(value) = settings.get(name) else {
        return Some(String::new());
    };
    let mut value = value.text()?;
    for _ in 0..MOST_NAMES {
        let Some((front, rest)) = value.split_once("${") else {
            break;
        };
        let Some((name, back)) = rest.split_once('}') else {
            break;
        };
        let Some(other) = settings.get(name) else {
            break;
        };
        value = format!("{front}{}{back}", Tree::text(other)?);
    }
    Some(value)
}

fn without_question(address: &str) -> &str {
    address.split(['?', '#']).next().unwrap_or_default()
}

/// The place of an address among the assets.
fn on_disk(assets: Option<&Path>, address: &str) -> Option<Source> {
    let address = without_question(address);
    let is_folder = address.ends_with('/');
    if !address.starts_with("http") {
        let path = tidy(address);
        let is_folder = is_folder || path.is_dir();
        return Some(Source::new(
            Some(path),
            is_folder,
            Status::Resolved,
            "local furnidata.url",
        ));
    }
    let assets = assets?;
    let behind = address.split_once("://").map_or(address, |(_, rest)| {
        rest.find('/')
            .and_then(|at| rest.get(at..))
            .unwrap_or_default()
    });
    let place = unescaped(behind).replace('\\', "/");
    let marker = assets
        .file_name()
        .map(|name| format!("/{}/", name.to_string_lossy()));
    let inside =
        marker.and_then(|marker| place.split_once(&marker).map(|(_, rest)| rest.to_owned()));
    let last = |path: &str| path.rsplit('/').next().unwrap_or_default().to_owned();
    let name = inside.unwrap_or_else(|| {
        last(if is_folder {
            place.strip_suffix('/').unwrap_or(&place)
        } else {
            &place
        })
    });
    let path = tidy(&assets.join(name.trim_start_matches('/')).to_string_lossy());
    let is_folder = is_folder || path.is_dir();
    let how = "renderer-config furnidata.url";
    Some(Source::new(Some(path), is_folder, Status::Resolved, how))
}

/// A part of an address with the signs that it has the numbers of.
fn unescaped(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, after @ ..] = rest {
        let number = after.get(..2).filter(|_| *first == b'%');
        let number = number.and_then(|digits| std::str::from_utf8(digits).ok());
        if let Some(byte) = number.and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
            bytes.push(byte);
            rest = after.get(2..).unwrap_or_default();
        } else {
            bytes.push(*first);
            rest = after;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}
