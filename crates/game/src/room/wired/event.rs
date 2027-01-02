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

/// The number the client knows a whisper by.
const WHISPERED: i32 = 2;

/// What sort of thing has happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::room) enum Cause {
    /// Somebody has said something.
    Said,
    /// Somebody has walked onto some furniture.
    WalkedOn,
    /// Somebody has taken a step on some furniture, the first onto it or a later one.
    SteppedOn,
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
    /// Somebody has fallen asleep.
    DozedOff,
    /// Somebody has woken up.
    WokeUp,
    /// Somebody has begun to dance.
    BeganDancing,
    /// Somebody has stopped dancing.
    StoppedDancing,
    /// Somebody has got something in their hand.
    TookItem,
    /// A dice has come to rest.
    Rolled,
    /// Somebody has pressed a key.
    Pressed,
    /// The room has been opened.
    Opened,
    /// Somebody has said something, which may have their own name in it.
    SaidName,
    /// Somebody has clicked a tile that is there for that.
    ClickedTile,
    /// Somebody has clicked somebody.
    Tapped,
    /// Somebody has come to be in a group, or is not in it any more.
    ChangedGroup,
    /// Somebody has chosen a button in a menu.
    Chose,
    /// Somebody has skipped it that their view is shown around.
    Skipped,
    /// Somebody has done something in a window.
    Answered,
    /// Somebody is done with one.
    EndedWindow,
}

/// What else there is to know of some of these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::room) enum Detail {
    /// The key that was pressed, by the client's number.
    Key(i32),
    /// The button that was chosen.
    Button {
        /// Whether it is in the menu about people.
        is_for_people: bool,
        /// What triggers know it by.
        name: Arc<str>,
    },
    /// The group, and whether somebody is not in it any more.
    Group(i32, bool),
    /// What somebody has done in a window, as triggers know it.
    Input(Arc<str>),
}

impl Cause {
    /// Whether wired sets itself off with it where wired has done it, as with a signal. All of that is counted together.
    pub(super) const fn is_of_wired(self) -> bool {
        matches!(
            self,
            Self::Signalled | Self::Varied | Self::Changed | Self::Message | Self::Frame
        )
    }

    /// Whether wired that has it happen sees to it once it is done with what it is doing, and so not in the middle of that.
    pub(super) const fn is_put_off(self) -> bool {
        matches!(
            self,
            Self::Signalled | Self::Collided | Self::Varied | Self::Dealt | Self::Undealt
        )
    }

    /// What the creator tools call it. What time does they call by the trigger.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Said => "USER_SAYS",
            Self::WalkedOn | Self::SteppedOn => "USER_WALKS_ON",
            Self::WalkedOff => "USER_WALKS_OFF",
            Self::Clicked => "USER_CLICKS_FURNI",
            Self::Toggled => "FURNI_STATE_CHANGED",
            Self::Changed => "FURNI_STATE_UPDATED",
            Self::Time => "TIMER_REPEAT",
            Self::Entered => "USER_ENTERS_ROOM",
            Self::Left => "USER_LEAVES_ROOM",
            Self::Collided => "BOT_COLLISION",
            Self::Arrived => "BOT_REACHED_FURNI",
            Self::Met => "BOT_REACHED_USER",
            Self::Signalled => "SIGNAL_RECEIVED",
            Self::Varied => "VARIABLE_CHANGED",
            Self::Message => "LINK_MESSAGE_RECEIVED",
            Self::Frame => "LINK_DATAFRAME_RECEIVED",
            Self::Dealt => "TRANSACTION_COMPLETE",
            Self::Undealt => "TRANSACTION_FAIL",
            Self::Began => "GAME_STARTS",
            Self::Over => "GAME_ENDS",
            Self::Won => "TEAM_WINS",
            Self::Lost => "TEAM_LOSES",
            Self::Scored => "SCORE_ACHIEVED",
            Self::Ticked => "CLOCK_COUNTER_REACHED",
            Self::Acted => "USER_PERFORMS_ACTION",
            Self::DozedOff => "USER_IDLES",
            Self::WokeUp => "USER_UNIDLES",
            Self::BeganDancing => "USER_STARTS_DANCING",
            Self::StoppedDancing => "USER_STOPS_DANCING",
            Self::TookItem => "USER_GETS_HANDITEM",
            Self::Rolled => "DICE_ROLLED",
            Self::Pressed => "PRESS_KEYBIND",
            Self::Opened => "ROOM_INITIALIZED",
            Self::SaidName => "USER_SAYS_USERNAME",
            Self::ClickedTile => "USER_CLICKS_TILE",
            Self::Tapped => "USER_CLICKS_USER",
            Self::ChangedGroup
            | Self::Chose
            | Self::Skipped
            | Self::Answered
            | Self::EndedWindow => "CUSTOM",
        }
    }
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
    /// The person a bot has got to, or whom somebody has clicked, if that is what happened.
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
    /// What else there is to know of it.
    pub(super) detail: Option<Detail>,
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
            detail: None,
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

    /// The same, with somebody it was done to.
    pub(in crate::room) fn to(self, whom: Who) -> Self {
        Self {
            target: Some(whom),
            ..self
        }
    }

    /// The same, with what else there is to know.
    pub(super) fn detailed(self, detail: Detail) -> Self {
        Self {
            detail: Some(detail),
            ..self
        }
    }

    /// What somebody has said, for those that wait for their name in it.
    pub(super) fn as_name(&self) -> Self {
        Self {
            cause: Cause::SaidName,
            ..self.clone()
        }
    }

    /// Whether it was whispered. Then nothing says what it was.
    pub(super) const fn is_whispered(&self) -> bool {
        matches!(self.speech, Some((WHISPERED, _)))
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
            Voice::Whisper(_) => WHISPERED,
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
