//! The list the client finds sounds in, `SoundData.json`. Somebody writes in it by hand as well, so what is not ours stays
//! as and where it was.

use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::ser::PrettyFormatter;

use super::folder::SyncError;
use crate::json::{Json, escaped};

/// The text of a part of an object, if there is such a part. One that is a number is one as well.
pub(super) fn text(of: &Json, name: &str) -> Result<Option<String>, SyncError> {
    Ok(Some(match of.get(name) {
        None => return Ok(None),
        Some(Json::Text(text)) => text.clone(),
        Some(Json::Number(number)) => number.to_string(),
        Some(Json::Bool(is)) => is.to_string(),
        Some(Json::Null | Json::List(_) | Json::Object(_)) => {
            return Err(SyncError::NoText(name.to_owned()));
        }
    }))
}

/// Reads the list. One that is not there is one with nothing in it.
pub(super) fn read(path: &Path) -> Result<Json, SyncError> {
    if !path.exists() {
        let categories = ("categories".to_owned(), Json::List(Vec::new()));
        return Ok(Json::Object(vec![categories]));
    }
    let text = std::fs::read_to_string(path)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let manifest: Json = serde_json::from_str(text).map_err(SyncError::Unreadable)?;
    match manifest {
        Json::Object(_) => Ok(manifest),
        _ => Err(SyncError::NoObject(path.to_owned())),
    }
}

/// Writes the list, and keeps the one from before beside it. Until it is all written nothing of the old one is gone.
pub(super) fn write(path: &Path, manifest: &Json) -> Result<(), SyncError> {
    let mut written = Vec::new();
    let format = PrettyFormatter::with_indent(b"    ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut written, format);
    manifest
        .without_nothing()
        .serialize(&mut serializer)
        .map_err(SyncError::Unreadable)?;
    let mut text = escaped(&String::from_utf8(written).map_err(io::Error::other)?);
    text.push('\n');
    if path.exists() {
        if std::fs::read_to_string(path)?.contains("\r\n") {
            text = text.replace('\n', "\r\n");
        }
        std::fs::copy(path, beside(path, ".bak"))?;
    }
    let whole = beside(path, ".tmp");
    std::fs::write(&whole, text)?;
    Ok(std::fs::rename(whole, path)?)
}

/// A file in the same folder that is called the same, with this after it.
fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(ending);
    path.with_file_name(name)
}
