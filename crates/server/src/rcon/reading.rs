//! What a website can have the hotel read again.

use super::Reply;
use crate::knowledge::Subject;

/// What there is to read, or what else comes of a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    /// Something the hotel goes by.
    Of(Subject),
    /// Its settings, for what is taken off when somebody buys many of a thing.
    Discounts,
    /// The playlists for screens.
    Playlists,
}

/// By what names a website asks, in the order it is told of them.
const NAMES: [(&str, Content); 21] = [
    ("achievements", Content::Of(Subject::Achievements)),
    ("bots", Content::Of(Subject::Menu)),
    ("calendar", Content::Of(Subject::Calendars)),
    ("campaigns", Content::Of(Subject::Campaigns)),
    ("catalog", Content::Of(Subject::Assortment)),
    ("chatbubbles", Content::Of(Subject::Bubbles)),
    ("config", Content::Of(Subject::Rules)),
    ("dailytasks", Content::Of(Subject::Tasks)),
    ("discounts", Content::Discounts),
    ("guildparts", Content::Of(Subject::GuildParts)),
    ("hotelview", Content::Of(Subject::Front)),
    ("items", Content::Of(Subject::Furniture)),
    ("navigator", Content::Of(Subject::Directory)),
    ("permissions", Content::Of(Subject::Ranks)),
    ("petdata", Content::Of(Subject::Fauna)),
    ("polls", Content::Of(Subject::Polls)),
    ("quests", Content::Of(Subject::Quests)),
    ("rewardtracks", Content::Of(Subject::Tracks)),
    ("texts", Content::Of(Subject::Texts)),
    ("wordfilter", Content::Of(Subject::Words)),
    ("youtube", Content::Playlists),
];

fn unknown(names: &[&str]) -> Reply {
    let names = names.join(", ");
    Reply::refused(format!("Unknown target. Use one of: {names}"))
}

/// Something to read again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    /// What.
    pub content: Content,
    /// By which name it was asked for. Only then it is written down, and only then a website hears that it failed.
    pub name: Option<&'static str>,
}

impl Reading {
    /// Something that has an order of its own.
    pub(super) const fn unasked(subject: Subject) -> Self {
        Self {
            content: Content::Of(subject),
            name: None,
        }
    }

    /// What the staff's own window has read again by this name.
    pub(super) fn in_window(name: &str) -> Result<Self, Reply> {
        const KNOWN: [&str; 7] = [
            "catalog",
            "texts",
            "permissions",
            "items",
            "navigator",
            "config",
            "wordfilter",
        ];
        if KNOWN.contains(&name) {
            Self::named(name)
        } else {
            Err(unknown(&KNOWN))
        }
    }

    /// What goes by this name, however that is written.
    ///
    /// # Errors
    ///
    /// What to answer if nothing does.
    pub fn named(name: &str) -> Result<Self, Reply> {
        let name = crate::navigator::trim(name).to_lowercase();
        let name = name.replace(['_', '-'], "");
        let found = NAMES.iter().find(|(known, _)| *known == name);
        found.map_or_else(
            || {
                let names: Vec<&str> = NAMES.iter().map(|(name, _)| *name).collect();
                Err(unknown(&names))
            },
            |&(name, content)| {
                Ok(Self {
                    content,
                    name: Some(name),
                })
            },
        )
    }
}
