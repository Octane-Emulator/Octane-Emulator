//! What the program can be asked to do about its database when it is started, in the words the emulator has for it.

/// Something that is done instead of opening the hotel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Errand {
    /// Brings the database up to date, whatever the settings say.
    Migrate,
    /// Says how it is.
    Status,
    /// Has its history say what the migrations are now, and forgets those that failed.
    Repair,
    /// Writes down that those have been run of which everything is there.
    Reconcile,
}

/// What the program is started with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Wish {
    /// What it does instead of opening the hotel, if anything.
    pub(crate) errand: Option<Errand>,
    /// Whether the database is brought up to date first, even if the settings say no.
    pub(crate) is_migrated: bool,
}

impl Wish {
    /// Reads it. Whatever is not about the database is passed over.
    pub(crate) fn read(words: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut wish = Self::default();
        let mut has_only = false;
        for word in words {
            if word == "--migrations-only" {
                has_only = true;
            } else if let Some(mode) = word.strip_prefix("--migrations=") {
                let errand = match mode.trim().to_lowercase().as_str() {
                    "apply" => None,
                    "validate" | "status" => Some(Errand::Status),
                    "repair" => Some(Errand::Repair),
                    "reconcile" => Some(Errand::Reconcile),
                    "off" => {
                        return Err(
                            "--migrations=off is not there. Set db.migrate.on_startup=false in \
                                    config.ini instead."
                                .to_owned(),
                        );
                    }
                    _ => return Err(unknown(&word)),
                };
                wish = Self {
                    errand,
                    is_migrated: errand.is_none(),
                };
            } else if word.to_lowercase().starts_with("--migration") {
                // To open the hotel is not what somebody wants who has mistyped one.
                return Err(unknown(&word));
            }
        }
        if has_only {
            wish.errand.get_or_insert(Errand::Migrate);
        }
        Ok(wish)
    }
}

fn unknown(word: &str) -> String {
    format!(
        "{word} is not known. There are --migrations=apply, --migrations=validate, --migrations=repair, \
         --migrations=reconcile and --migrations-only."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(words: &str) -> Result<Wish, String> {
        Wish::read(words.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn a_hotel_opens_unless_it_is_asked_for_something_else() {
        for (words, errand, is_migrated) in [
            ("", None, false),
            ("--other x", None, false),
            ("--migrations=apply", None, true),
            (
                "--migrations=APPLY --migrations-only",
                Some(Errand::Migrate),
                true,
            ),
            ("--migrations-only", Some(Errand::Migrate), false),
            ("--migrations=status", Some(Errand::Status), false),
            (
                "--migrations-only --migrations=validate",
                Some(Errand::Status),
                false,
            ),
            ("--migrations=repair", Some(Errand::Repair), false),
            ("--migrations=reconcile", Some(Errand::Reconcile), false),
        ] {
            let wish = Wish {
                errand,
                is_migrated,
            };
            assert_eq!(read(words), Ok(wish), "{words}");
        }
    }

    #[test]
    fn what_is_mistyped_opens_no_hotel() {
        for words in [
            "--migrations=off",
            "--migrations=now",
            "--migration=apply",
            "--migrations-only=true",
            "--Migrations=apply",
        ] {
            assert!(read(words).is_err(), "{words}");
        }
    }
}
