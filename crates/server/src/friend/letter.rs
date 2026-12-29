//! What friends write to each other, and what is kept of it.

use std::collections::HashSet;

use super::STAFF;
use crate::habbicon::Habbicon;
use crate::store::{Store, StoreError};

/// How long something written may be, as the client counts.
pub(crate) const LONGEST: usize = 255;
/// How much a client may add to it that is not to be read.
const MOST_EXTRA: usize = 1024;
/// How many lines are read at once at most: the client refuses more.
const PAGE: i32 = 50;
/// A plain text, as the client numbers what is written.
pub const TEXT: i32 = 0;
/// A habbicon, of which only the number is sent.
pub const HABBICON: i32 = 4;
/// How many figures its number has at most.
const MOST_FIGURES: usize = 9;

/// Something that was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letter {
    /// Its number. Later ones have higher ones.
    pub id: i32,
    /// In which conversation.
    pub conversation: i32,
    /// Who wrote it.
    pub from: i32,
    /// What it is: [`TEXT`] or [`HABBICON`].
    pub kind: i32,
    /// What it says.
    pub text: String,
    /// What the client of whoever wrote it has added.
    pub extra: String,
    /// When.
    pub at: i64,
}

/// Something that waits for somebody who was away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// Its number.
    pub id: i32,
    /// Who wrote it.
    pub from: i32,
    /// What it says.
    pub text: String,
    /// When.
    pub at: i64,
}

/// A conversation, as one of those in it sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversation {
    /// Its number.
    pub id: i32,
    /// Whether it is of a group, and not of two people.
    pub is_group: bool,
    /// The other one, or 0 for a group.
    pub with: i32,
    /// What it is called: a name of its own, or the other's.
    pub name: String,
    /// The last thing written in it, or 0.
    pub last: i32,
    /// How much of what others have written is not read yet.
    pub unread: i32,
    /// When something last happened in it.
    pub at: i64,
}

/// Some of what was written in a conversation, the oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Page {
    /// What.
    pub letters: Vec<Letter>,
    /// Whether there is anything older.
    pub has_more: bool,
}

/// How far somebody has read, and who is to know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    /// In which conversation.
    pub conversation: i32,
    /// Up to what.
    pub letter: i32,
    /// Everybody in it, themselves included.
    pub members: Vec<i32>,
}

/// Why something is not sent, as the client numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Unsent {
    /// It is nothing that can be sent.
    Unfit = 1,
    /// It is not theirs to send there.
    NotAllowed = 6,
    /// They are muted, or write too fast, or it could not be written down.
    Failed = 7,
}

/// Why something does not reach whom it is for, as the client numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Undelivered {
    /// Whoever wrote it is muted.
    Muted = 4,
    /// The other is no friend.
    NoFriend = 6,
    /// They write too fast.
    TooFast = 10,
}

/// Whom something is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Addressee {
    /// Everybody in a conversation.
    Conversation(i32),
    /// Somebody.
    User(i32),
    /// All the staff.
    Staff,
}

impl Addressee {
    /// Whom these numbers of the client's mean. `None` is nobody.
    #[must_use]
    pub const fn new(conversation: i32, user: i32, is_staff: bool) -> Option<Self> {
        match (conversation, user) {
            (1.., _) => Some(Self::Conversation(conversation)),
            (0, 1..) => Some(Self::User(user)),
            (0, STAFF) if is_staff => Some(Self::Staff),
            _ => None,
        }
    }
}

/// Something to be sent, once it is known whether it may be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// Who writes it.
    pub from: i32,
    /// What it is: [`TEXT`] or [`HABBICON`].
    pub kind: i32,
    /// What it says.
    pub text: String,
    /// What their client has added, if it has anything to add.
    pub extra: Option<String>,
}

/// Something that was sent, and to whom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    /// What.
    pub letter: Letter,
    /// To whom, without whoever wrote it.
    pub to: Vec<i32>,
    /// The habbicon it is, if it is one.
    pub habbicon: Option<Habbicon>,
}

/// Whether this is the number of a habbicon as it is written down: without anything before it.
fn is_plain_number(text: &str) -> bool {
    text.len() <= MOST_FIGURES
        && !text.starts_with('0')
        && text.bytes().all(|sign| sign.is_ascii_digit())
}

impl Draft {
    /// The same with nothing blank at its ends, if it can be written down then.
    fn fit(&self) -> Result<Self, Unsent> {
        let text = self.text.trim();
        let extra = self.extra.as_deref().unwrap_or_default();
        if text.is_empty()
            || text.encode_utf16().count() > LONGEST
            || extra.encode_utf16().count() > MOST_EXTRA
            || (self.kind == HABBICON && !(is_plain_number(text) && extra.is_empty()))
        {
            return Err(Unsent::Unfit);
        }
        Ok(Self {
            text: text.to_owned(),
            ..self.clone()
        })
    }

    /// The habbicon this is, if it is one. Whoever sends it has to have it.
    fn habbicon(&self, store: &dyn Store) -> Result<Result<Option<Habbicon>, Unsent>, StoreError> {
        if self.kind != HABBICON {
            return Ok(Ok(None));
        }
        let Ok(number) = self.text.parse() else {
            return Ok(Err(Unsent::Unfit));
        };
        let album = store.habbicons(self.from)?;
        Ok(match album.get(number) {
            None => Err(Unsent::Unfit),
            Some(habbicon) if habbicon.state.is_owned() && self.has_no_extra() => {
                Ok(Some(habbicon.clone()))
            }
            Some(_) => Err(Unsent::NotAllowed),
        })
    }

    fn has_no_extra(&self) -> bool {
        self.extra.as_deref().is_none_or(str::is_empty)
    }

    /// Writes this down as something for one other.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    pub fn send_to(
        &self,
        user: i32,
        store: &dyn Store,
        now: i64,
    ) -> Result<Result<Sent, Unsent>, StoreError> {
        let habbicon = match self.habbicon(store)? {
            Ok(habbicon) => habbicon,
            Err(why) => return Ok(Err(why)),
        };
        let draft = match self.fit() {
            Ok(draft) if user > 0 && user != draft.from => draft,
            Ok(_) => return Ok(Err(Unsent::Unfit)),
            Err(why) => return Ok(Err(why)),
        };
        let letter = store.write_to(user, &draft, now)?;
        Ok(Ok(Sent {
            letter,
            to: vec![user],
            habbicon,
        }))
    }

    /// Writes this down in a conversation, if whoever writes it is in it and a friend of everybody
    /// else who is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    pub fn send_in(
        &self,
        conversation: i32,
        friends: &HashSet<i32>,
        store: &dyn Store,
        now: i64,
    ) -> Result<Result<Sent, Unsent>, StoreError> {
        let mut to = store.members(conversation)?;
        if !to.contains(&self.from) {
            return Ok(Err(Unsent::NotAllowed));
        }
        to.retain(|&member| member != self.from);
        if !to.iter().all(|member| friends.contains(member)) {
            return Ok(Err(Unsent::NotAllowed));
        }
        let habbicon = match self.habbicon(store)? {
            Ok(habbicon) => habbicon,
            Err(why) => return Ok(Err(why)),
        };
        let draft = match self.fit() {
            Ok(draft) => draft,
            Err(why) => return Ok(Err(why)),
        };
        let letter = store.write_in(conversation, &draft, now)?;
        Ok(Ok(Sent {
            letter,
            to,
            habbicon,
        }))
    }
}

/// Some of what was written in a conversation before this, or the last of it. `None` when they are not
/// in it.
///
/// # Errors
///
/// [`StoreError`] when the database cannot say.
pub fn page(
    store: &dyn Store,
    user: i32,
    conversation: i32,
    before: i32,
    most: i32,
) -> Result<Option<Page>, StoreError> {
    if !store.members(conversation)?.contains(&user) {
        return Ok(None);
    }
    let most = most.clamp(1, PAGE);
    let mut letters = store.letters(conversation, user, before, most.saturating_add(1))?;
    let most = usize::try_from(most).unwrap_or(usize::MAX);
    let has_more = letters.len() > most;
    letters.truncate(most);
    letters.reverse();
    Ok(Some(Page { letters, has_more }))
}

/// Notes that somebody has read this far. `None` when it is not theirs to read.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn read(
    store: &dyn Store,
    user: i32,
    conversation: i32,
    letter: i32,
) -> Result<Option<Read>, StoreError> {
    let members = store.members(conversation)?;
    if !members.contains(&user) || !store.mark_read(conversation, user, letter)? {
        return Ok(None);
    }
    Ok(Some(Read {
        conversation,
        letter,
        members,
    }))
}

/// Notes that somebody has read all that another and they have written to each other. `None` when that
/// is nothing.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn read_all_with(store: &dyn Store, user: i32, other: i32) -> Result<Option<Read>, StoreError> {
    let conversations = store.conversations(user)?;
    let with_them = conversations
        .into_iter()
        .find(|conversation| !conversation.is_group && conversation.with == other);
    match with_them {
        Some(conversation) if conversation.last > 0 => {
            read(store, user, conversation.id, conversation.last)
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::{Addressee, Draft, HABBICON, TEXT, Unsent};

    #[test]
    fn numbers_mean_somebody_or_nobody() {
        let whom = |conversation, user| Addressee::new(conversation, user, false);
        assert_eq!(whom(5, -7), Some(Addressee::Conversation(5)));
        assert_eq!(whom(0, 7), Some(Addressee::User(7)));
        assert_eq!(whom(-1, 7), None);
        assert_eq!(whom(0, 0), None);
        assert_eq!(whom(0, -1), None);
        assert_eq!(Addressee::new(0, -1, true), Some(Addressee::Staff));
        assert_eq!(Addressee::new(0, -2, true), None);
    }

    #[test]
    fn a_text_is_as_long_as_the_client_counts() {
        let fit = |text: &str, extra: usize| {
            let draft = Draft {
                from: 1,
                kind: TEXT,
                text: text.to_owned(),
                extra: Some("x".repeat(extra)),
            };
            draft.fit().map(|draft| draft.text)
        };
        assert_eq!(fit(" a b\u{2003}", 1024), Ok("a b".to_owned()));
        assert_eq!(fit("a", 1025), Err(Unsent::Unfit));
        assert_eq!(fit(" \n ", 0), Err(Unsent::Unfit));
        assert!(fit(&"é".repeat(255), 0).is_ok());
        assert_eq!(fit(&"😀".repeat(128), 0), Err(Unsent::Unfit));
    }

    #[test]
    fn a_habbicon_is_a_number_and_nothing_else() {
        let fit = |text: &str, extra: &str| {
            let draft = Draft {
                from: 1,
                kind: HABBICON,
                text: text.to_owned(),
                extra: Some(extra.to_owned()),
            };
            draft.fit().is_ok()
        };
        assert!(fit("61", "") && fit("999999999", ""));
        for odd in ["061", "+61", "-61", "1000000000", "6a", "0"] {
            assert!(!fit(odd, ""), "{odd}");
        }
        assert!(!fit("61", "more"));
    }
}
