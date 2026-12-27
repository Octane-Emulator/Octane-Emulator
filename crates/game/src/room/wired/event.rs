//! What happens in a room that wired may have been waiting for.

use std::sync::Arc;

use super::signals::Carried;
use crate::furniture::ItemId;
use crate::room::bot::BotId;
use crate::room::pet::PetId;
use crate::room::visitor::VisitId;

/// What sort of thing has happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::room) enum Cause {
    /// Somebody has said something.
    Said,
    /// Somebody has walked onto some furniture.
    WalkedOn,
    /// Somebody has walked off some furniture.
    WalkedOff,
    /// Somebody has clicked some furniture.
    Clicked,
    /// Somebody has changed the state of some furniture by using it.
    Toggled,
    /// The state of some furniture has changed.
    Changed,
    /// Time has gone by.
    Time,
    /// Somebody has come in.
    Entered,
    /// Somebody is about to leave.
    Left,
    /// A piece of furniture that wired moves has run into somebody.
    Collided,
    /// A signal has come to an antenna.
    Signalled,
}

/// Somebody in the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::room) enum Who {
    Visitor(VisitId),
    Bot(BotId),
    Pet(PetId),
}

/// Something that has happened.
#[derive(Debug, Clone)]
pub(in crate::room) struct Event {
    pub(super) cause: Cause,
    /// Who did it, if anybody.
    pub(super) who: Option<Who>,
    /// The furniture it happened to, or with.
    pub(super) item: Option<ItemId>,
    /// What was said.
    pub(super) said: Option<Arc<str>>,
    /// What came along with it, if it is a signal.
    pub(super) signal: Option<Arc<Carried>>,
    /// Whether wired did it.
    pub(super) is_by_wired: bool,
}

impl Event {
    /// Something of some sort that somebody did.
    pub(in crate::room) const fn new(cause: Cause, who: Option<Who>) -> Self {
        Self {
            cause,
            who,
            item: None,
            said: None,
            signal: None,
            is_by_wired: false,
        }
    }

    /// The same, with some furniture.
    pub(in crate::room) fn with(self, item: ItemId) -> Self {
        Self {
            item: Some(item),
            ..self
        }
    }

    /// Somebody has said something.
    pub(in crate::room) fn said(who: Who, words: &str) -> Self {
        Self {
            said: Some(words.into()),
            ..Self::new(Cause::Said, Some(who))
        }
    }

    /// A signal about somebody, or about nobody, has come to an antenna.
    pub(super) fn signal(antenna: ItemId, who: Option<Who>, carried: Arc<Carried>) -> Self {
        Self {
            item: Some(antenna),
            signal: Some(carried),
            ..Self::new(Cause::Signalled, who)
        }
    }

    /// The same, as something that wired did.
    pub(super) fn by_wired(self) -> Self {
        Self {
            is_by_wired: true,
            ..self
        }
    }
}
