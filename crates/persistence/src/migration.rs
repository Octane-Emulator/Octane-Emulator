//! What a migration is: a version, a description, and the text that was run.

use std::fmt;

use crate::checksum::{self, Checksum};
use crate::version::{DIGITS, Version, VersionError};

/// The letter a versioned migration's file name starts with, as the reference implementation's
/// files do.
pub const PREFIX: char = 'V';

/// What separates a version from its description.
pub const SEPARATOR: &str = "__";

/// The extension a migration file has.
pub const EXTENSION: &str = ".sql";

/// A migration, read from a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migration {
    version: Version,
    description: String,
    checksum: Checksum,
}

impl Migration {
    /// A migration from its file name and its text.
    ///
    /// # Errors
    ///
    /// [`NameError`] when the file name is not a migration's.
    pub fn new(file_name: &str, text: &str) -> Result<Self, NameError> {
        let (version, description) = parse_file_name(file_name)?;

        Ok(Self {
            version,
            description,
            checksum: checksum::of(text),
        })
    }

    /// Which migration this is, and where it sorts.
    #[must_use]
    pub const fn version(&self) -> Version {
        self.version
    }

    /// What it says it does.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// The fingerprint of its text.
    #[must_use]
    pub const fn checksum(&self) -> Checksum {
        self.checksum
    }

    /// The file name it would have.
    #[must_use]
    pub fn file_name(&self) -> String {
        format!(
            "{PREFIX}{}{SEPARATOR}{}{EXTENSION}",
            self.version, self.description
        )
    }
}

impl fmt::Display for Migration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.version, self.description)
    }
}

/// Why a file name is not a migration's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NameError {
    /// It does not start with [`PREFIX`].
    ///
    /// Not necessarily a mistake: a migration directory also holds a README, and a caller walking
    /// one treats this as "not a migration" rather than as a fault.
    #[error("a migration's name starts with `{PREFIX}`")]
    NotAMigration,
    /// It does not end with [`EXTENSION`].
    #[error("a migration's name ends with `{EXTENSION}`")]
    NotSql,
    /// The version is missing or malformed.
    #[error("the version is wrong: {0}")]
    Version(#[from] VersionError),
    /// [`SEPARATOR`] is missing after the version.
    #[error("a migration's version is followed by `{SEPARATOR}`")]
    NoSeparator,
    /// Nothing follows the separator.
    #[error("a migration has a description after its version")]
    NoDescription,
    /// The description has something other than letters, digits and underscores in it.
    #[error("a description is letters, digits and underscores")]
    BadDescription,
}

/// Reads a migration's version and description from its file name.
///
/// # Errors
///
/// [`NameError`], which distinguishes "this is not a migration at all" — a README in the same
/// directory — from "this is a migration and it is wrong".
pub fn parse_file_name(file_name: &str) -> Result<(Version, String), NameError> {
    let Some(without_prefix) = file_name.strip_prefix(PREFIX) else {
        return Err(NameError::NotAMigration);
    };
    let Some(body) = without_prefix.strip_suffix(EXTENSION) else {
        return Err(NameError::NotSql);
    };

    let Some(version) = body.get(..DIGITS) else {
        return Err(NameError::Version(VersionError::Length));
    };
    let version = Version::parse(version)?;

    let Some(rest) = body.get(DIGITS..) else {
        return Err(NameError::NoSeparator);
    };
    let Some(description) = rest.strip_prefix(SEPARATOR) else {
        return Err(NameError::NoSeparator);
    };

    if description.is_empty() {
        return Err(NameError::NoDescription);
    }
    if !description
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err(NameError::BadDescription);
    }

    Ok((version, description.to_owned()))
}
