//! What happens in a room that wired may have been waiting for.

use std::sync::Arc;

use super::links::Arrival;
use super::signals::Carried;
use super::variables::Varied;
use super::variables::scopes::ScopeId;
use super::wording::Glossary;
use crate::furniture::ItemId;
use crate::furniture::wired::Action;
use crate::furniture::wired::contract::Outcome;
use crate::room::bot::BotId;
use crate::room::chat::Voice;
use crate::room::games::Points;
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
    /// A bot has walked onto some furniture.
    Arrived,
    /// A bot has got to somebody it has walked up to.
    Met,
    /// A signal has come to an antenna.
    Signalled,
    /// Something got a variable or lost it, or it changed.
    Varied,
    /// A message has come out of a Link.
    Message,
    /// A frame has.
    Frame,
    /// Something has come of a deal.
    Dealt,
    /// Nothing has.
    Undealt,
    /// A clock has begun a round of the games.
    Began,
    /// One has ended it.
    Over,
    /// Somebody is in a team that has won.
    Won,
    /// They are in one that has not, where another has.
    Lost,
    /// Somebody has scored.
    Scored,
    /// A clock that counts up has come to another time.
    Ticked,
    /// Somebody has done something that can be seen.
    Acted,
}

/// Somebody in the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Who {
    /// A visitor.
    Visitor(VisitId),
    /// A bot.
    Bot(BotId),
    /// A pet.
    Pet(PetId),
}

/// Something that has happened.
#[derive(Debug, Clone)]
pub(in crate::room) struct Event {
    pub(super) cause: Cause,
    /// Who did it, if anybody.
    pub(super) who: Option<Who>,
    /// The person a bot has got to, if that is what happened.
    pub(super) target: Option<Who>,
    /// The furniture it happened to, or with.
    pub(super) item: Option<ItemId>,
    /// What was said.
    pub(super) said: Option<Arc<str>>,
    /// How that was said, and in which bubble, by the client's numbers.
    pub(super) speech: Option<(i32, i32)>,
    /// What came along with it, if it is a signal.
    pub(super) signal: Option<Arc<Carried>>,
    /// Where it comes from, if it came out of a Link.
    pub(super) arrival: Option<Arc<Arrival>>,
    /// What has become of a variable, if that is what happened.
    pub(super) varied: Option<Varied>,
    /// What has come of a deal, if that is what happened.
    pub(super) outcome: Option<Outcome>,
    /// What has become of the score of their team, if somebody has scored.
    pub(super) points: Option<Points>,
    /// What somebody has done, if that is what happened.
    pub(super) acted: Option<Action>,
    /// The variables of the stack that did it, if those it sets off have them too.
    pub(super) scope: Option<ScopeId>,
    /// What stands for some names in the messages of those it sets off, if a stack did it.
    pub(super) glossary: Glossary,
    /// Whether wired did it.
    pub(super) is_by_wired: bool,
}

impl Event {
    /// Something of some sort that somebody did.
    pub(in crate::room) fn new(cause: Cause, who: Option<Who>) -> Self {
        Self {
            cause,
            who,
            target: None,
            item: None,
            said: None,
            speech: None,
            signal: None,
            arrival: None,
            varied: None,
            outcome: None,
            points: None,
            acted: None,
            scope: None,
            glossary: Glossary::default(),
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

    /// There are words from somebody that are in no bubble yet, or never will be.
    pub(in crate::room) fn uttered(who: Who, words: &str) -> Self {
        Self {
            said: Some(words.into()),
            ..Self::new(Cause::Said, Some(who))
        }
    }

    /// Somebody has said something, and how.
    pub(in crate::room) fn said(who: Who, words: &str, voice: Voice, bubble: i32) -> Self {
        let voice = match voice {
            Voice::Talk => 0,
            Voice::Shout => 1,
            Voice::Whisper(_) => 2,
        };
        Self {
            said: Some(words.into()),
            speech: Some((voice, bubble)),
            ..Self::new(Cause::Said, Some(who))
        }
    }

    /// Somebody has scored, and that has become of the score of their team.
    pub(in crate::room) fn scored(who: Who, points: Points) -> Self {
        Self {
            points: Some(points),
            ..Self::new(Cause::Scored, Some(who))
        }
    }

    /// Somebody has done something that can be seen.
    pub(in crate::room) fn acted(who: Who, action: Action) -> Self {
        Self {
            acted: Some(action),
            ..Self::new(Cause::Acted, Some(who))
        }
    }

    /// Whether it is that somebody has done this.
    pub(super) fn is_of(&self, who: Who, action: Action) -> bool {
        self.who == Some(who) && self.acted.is_some_and(|acted| action.is_done_by(acted))
    }

    /// A signal about somebody, or about nobody, has come to an antenna.
    pub(super) fn signal(antenna: ItemId, who: Option<Who>, carried: Arc<Carried>) -> Self {
        Self {
            scope: carried.scope,
            item: Some(antenna),
            signal: Some(carried),
            ..Self::new(Cause::Signalled, who)
        }
    }

    /// Whether something has come of a deal, or nothing.
    pub(super) const fn is_of_a_deal(&self) -> bool {
        matches!(self.cause, Cause::Dealt | Cause::Undealt)
    }

    /// The same, as something that wired did.
    pub(in crate::room) fn by_wired(self) -> Self {
        Self {
            is_by_wired: true,
            ..self
        }
    }
}
