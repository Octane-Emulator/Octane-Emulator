//! What a client may ask about wired.

use std::time::Duration;

use polaris_game::furniture::window::Order;
use polaris_game::furniture::wired::contract::Draft;
use polaris_game::furniture::wired::{Family, Form};
use polaris_game::{
    BoardWish, ItemId, LinkWish, LogQuery, MenuOf, MonitorWish, Telling, ToolWish, Understanding,
};
use polaris_protocol::{Header, PacketReader, ReadError};

use super::{link, wired_tools};
use crate::account::Menu;
use crate::wired::{Masks, form};

const TROUBLES: Header = Header::new(1132);
const KEEP_MENU: Header = Header::new(1226);
const CLEAR: Header = Header::new(1632);
const SET_RULES: Header = Header::new(1936);
const STATS: Header = Header::new(1957);
const SKIP_SCENE: Header = Header::new(628);
const SHUT_WINDOW: Header = Header::new(727);
const ANSWER_WINDOW: Header = Header::new(1372);
const CONCLUDE_SPEECH: Header = Header::new(1992);
const SET_WINDOW: Header = Header::new(2196);
const WRITE_LABEL: Header = Header::new(2638);
const SET_LABEL: Header = Header::new(2970);
const ASK_WINDOW: Header = Header::new(9487);
const APPLY_SNAPSHOT: Header = Header::new(3373);
const REOPEN: Header = Header::new(3761);
const PAGE: Header = Header::new(3882);
const EVERYTHING: Header = Header::new(10021);
const SHOW_RULES: Header = Header::new(10022);
const SET_RULES_OF_OLD: Header = Header::new(10023);
const OPEN_BOX: Header = Header::new(768);
const COMPARE_VARIABLES: Header = Header::new(1497);
const SET_TRIGGER: Header = Header::new(1520);
const SUM_UP_VARIABLES: Header = Header::new(1735);
const SET_EXTRA: Header = Header::new(1883);
const SET_EFFECT: Header = Header::new(2281);
const SET_MAKER: Header = Header::new(2310);
const SET_CONDITION: Header = Header::new(3203);
const SET_SELECTOR: Header = Header::new(3883);
const CHOOSE: Header = Header::new(1390);
const TAP_FOR_MENU: Header = Header::new(3122);
const PRESS_KEY: Header = Header::new(9311);
const SHOW_CONTRACT: Header = Header::new(9346);
const SET_CONTRACT: Header = Header::new(9347);
const TAP: Header = Header::new(10020);
const UNDERSTAND: Header = Header::new(10029);
const DRAW_UP: Header = Header::new(10_096);
const BUILD: Header = Header::new(10_097);
const DONATE: Header = Header::new(2499);

/// How many bytes there are in what a client of old says of who may do what.
const RULES_OF_OLD: usize = 8;

/// How many variables a client can say it knows of. What comes after them is not read.
const MOST_VARIABLES: usize = 4_096;

/// The number of the client's for having boxes built from where somebody stands. All others are for where they were.
const AT_THEIR_FEET: i32 = 1;

/// What counts as the same thing for how soon a client may ask it again.
pub(super) const fn counted_as(header: Header) -> Header {
    match header {
        BUILD => DRAW_UP,
        _ => link::counted_as(header),
    }
}

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    let pause = match header {
        SUM_UP_VARIABLES | TAP_FOR_MENU => 50,
        CHOOSE | PRESS_KEY | ASK_WINDOW => 100,
        SET_TRIGGER | SET_EFFECT | SET_CONDITION | SET_EXTRA | SET_SELECTOR | SET_MAKER
        | EVERYTHING | STATS | TROUBLES | SET_WINDOW => 200,
        OPEN_BOX | SHOW_CONTRACT | SET_CONTRACT | PAGE | SHOW_RULES | SET_RULES
        | SET_RULES_OF_OLD | COMPARE_VARIABLES | WRITE_LABEL | SET_LABEL => 250,
        UNDERSTAND | CLEAR | APPLY_SNAPSHOT | SKIP_SCENE => 500,
        DONATE => 1_000,
        DRAW_UP => 2_000,
        BUILD => 3_000,
        REOPEN => 5_000,
        _ if link::has_pause(header) => link::PAUSE,
        _ => match wired_tools::pause_after(header) {
            Some(pause) => pause,
            None => return None,
        },
    };
    Some(Duration::from_millis(pause))
}

/// Something a client asks about wired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WiredRequest {
    /// Somebody wants to know what a box is set to.
    Open(ItemId),
    /// Somebody sets a box, with a form for one of some family. `None` is no form at all.
    Set(ItemId, Family, Option<Box<Form>>),
    /// It says what it understands of what wired does.
    Understand(Understanding),
    /// It wants to know whether the list it has of the variables in a room is still right.
    SumUpVariables,
    /// It has this list of them, each by its name and its number, and wants to know what is not right about it.
    CompareVariables(Vec<(String, i32)>),
    /// Its own window for contracts wants to know what is in one.
    Contract(ItemId),
    /// Somebody changes a contract in that window.
    SetContract(Box<Draft>),
    /// Somebody wants something with a Link.
    Link(ItemId, LinkWish),
    /// Somebody has pressed a key, by the client's number.
    PressKey(i32),
    /// Somebody has clicked whoever goes by this number in the room.
    Tap(i32, Telling),
    /// Somebody has chosen a button in one of the menus that boxes make.
    Choose(MenuOf, ItemId),
    /// Somebody wants to know what is in the window of a piece, to set it.
    AskWindow(ItemId),
    /// Somebody sets one.
    SetWindow(Box<Order>),
    /// Somebody has done something in one: the number their client gives that, what it is, and what goes with it.
    AnswerWindow(ItemId, i32, String, String),
    /// Somebody has shut one.
    ShutWindow(ItemId),
    /// Somebody writes this on a label.
    WriteLabel(ItemId, String),
    /// Somebody gives one a colour, and has some people read it, be it open all the time or not.
    SetLabel(ItemId, (i32, i32), bool),
    /// Something that was said on somebody's view in the room of this number is over: which it was, and how it ended.
    ConcludeSpeech(i32, (i32, i32)),
    /// Somebody wants to have their view back that wired shows around.
    SkipScene,
    /// Somebody wants to know who may do what with the boxes in a room, and by which clocks they go.
    ShowRules,
    /// Somebody says so. A client of old says nothing of the clocks.
    SetRules(Masks, Option<String>),
    /// Somebody wants to see how the wired of a room gets on.
    Watch(MonitorWish),
    /// Somebody has the furniture of a box put back as it was when that was set.
    ApplySnapshot(ItemId),
    /// Somebody has the room closed and opened again.
    Reopen {
        /// Whether everything is to be as it was when it opened.
        rolls_back: bool,
    },
    /// Somebody likes the creator tools like this.
    KeepMenu(Menu),
    /// Somebody wants another key for programs in a box of theirs.
    ChangeKey {
        /// The box.
        item: ItemId,
        /// Whether it is the one for reading.
        reads: bool,
    },
    /// Somebody wants a code for the boxes of the room, written in the way of this number.
    DrawUp(i32),
    /// Somebody wants the boxes in a code built in the room.
    Build(Box<BuildOrder>),
    /// Somebody wants furniture for nothing, to try something with it.
    Donate(Donation),
    /// A client wants something with the boards beside variables.
    Board(BoardWish),
    /// Somebody wants something in them with the variables of a room, or with what has them.
    Tool(ToolWish),
}

/// The boxes in a code that somebody wants built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildOrder {
    /// The code.
    pub code: String,
    /// Whether they begin where somebody stands, and not where they were.
    pub is_at_their_feet: bool,
    /// Whether they may come out of the inventory as well.
    pub takes_from_inventory: bool,
    /// Whether it is meant. If not it is only a question.
    pub is_meant: bool,
}

/// Furniture that somebody wants for nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Donation {
    /// Whether it is for walls.
    pub hangs: bool,
    /// The number its drawing has for clients.
    pub sprite: i32,
    /// Which poster it is, if it is one.
    pub poster: String,
    /// How many.
    pub amount: i32,
}

impl WiredRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            OPEN_BOX => Self::Open(ItemId::new(body.read_i32()?)),
            SET_TRIGGER => Self::set(body, Family::Trigger)?,
            SET_EFFECT => Self::set(body, Family::Effect)?,
            SET_CONDITION => Self::set(body, Family::Condition)?,
            SET_EXTRA => Self::set(body, Family::Extra)?,
            SET_SELECTOR => Self::set(body, Family::Selector)?,
            SET_MAKER => Self::set(body, Family::Maker)?,
            UNDERSTAND => Self::Understand(understanding(body)?),
            SUM_UP_VARIABLES => Self::SumUpVariables,
            COMPARE_VARIABLES => Self::CompareVariables(variables(body)?),
            PRESS_KEY => Self::PressKey(body.read_i32()?),
            TAP => Self::Tap(body.read_i32()?, Telling::Always),
            TAP_FOR_MENU => Self::Tap(body.read_i32()?, Telling::ForMenu),
            CHOOSE => {
                let is_about_somebody = body.read_bool()?;
                let number = body.read_i32()?;
                let of = if is_about_somebody {
                    MenuOf::Somebody(number)
                } else {
                    MenuOf::Piece(number)
                };
                Self::Choose(of, ItemId::new(body.read_i32()?))
            }
            SHOW_RULES => Self::ShowRules,
            SET_RULES => {
                let (modify, inspect) = (body.read_i32()?, body.read_i32()?);
                let timezone = body.read_string()?.into_owned();
                Self::SetRules(Masks { inspect, modify }, Some(timezone))
            }
            // Without anything in it, it asks what they are.
            SET_RULES_OF_OLD if body.remaining() < RULES_OF_OLD => Self::ShowRules,
            SET_RULES_OF_OLD => {
                let (inspect, modify) = (body.read_i32()?, body.read_i32()?);
                Self::SetRules(Masks { inspect, modify }, None)
            }
            STATS => Self::Watch(MonitorWish::Stats),
            TROUBLES => Self::Watch(MonitorWish::Troubles),
            CLEAR => Self::Watch(MonitorWish::Clear),
            EVERYTHING => {
                let wish = if body.remaining() < 4 {
                    0
                } else {
                    body.read_i32()?
                };
                Self::Watch(MonitorWish::Everything { clears: wish == 1 })
            }
            PAGE => Self::Watch(MonitorWish::Page(LogQuery {
                page: body.read_i32()?,
                size: body.read_i32()?,
                level: body.read_i32()?,
                source: body.read_i32()?,
                text: body.read_string()?.into_owned(),
            })),
            APPLY_SNAPSHOT => Self::ApplySnapshot(ItemId::new(body.read_i32()?)),
            REOPEN => Self::Reopen {
                rolls_back: body.read_bool()?,
            },
            KEEP_MENU => Self::KeepMenu(menu(body)?),
            DRAW_UP => Self::DrawUp(body.read_i32()?),
            BUILD => Self::Build(Box::new(BuildOrder {
                code: body.read_string()?.into_owned(),
                is_at_their_feet: body.read_i32()? == AT_THEIR_FEET,
                takes_from_inventory: body.read_bool()?,
                is_meant: body.read_bool()?,
            })),
            DONATE => Self::Donate(Donation {
                hangs: body.read_bool()?,
                sprite: body.read_i32()?,
                poster: body.read_string()?.into_owned(),
                amount: body.read_i32()?,
            }),
            SHOW_CONTRACT => Self::Contract(ItemId::new(body.read_i32()?)),
            SET_CONTRACT => {
                return Ok(Draft::read(body)?.map(|draft| Self::SetContract(Box::new(draft))));
            }
            _ => {
                if let Some(request) = Self::read_scene(header, body)? {
                    return Ok(Some(request));
                }
                if let Some((item, reads)) = wired_tools::read_key(header, body)? {
                    return Ok(Some(Self::ChangeKey { item, reads }));
                }
                if let Some(wish) = wired_tools::read_board(header, body)? {
                    return Ok(Some(Self::Board(wish)));
                }
                if let Some(wish) = wired_tools::read(header, body)? {
                    return Ok(Some(Self::Tool(wish)));
                }
                return Ok(link::read(header, body)?.map(|(link, wish)| Self::Link(link, wish)));
            }
        }))
    }

    /// The same for windows, for labels, and for what goes with somebody's view being shown around.
    fn read_scene(header: Header, body: &mut PacketReader<'_>) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            ASK_WINDOW => Self::AskWindow(ItemId::new(body.read_i32()?)),
            SET_WINDOW => Self::SetWindow(Box::new(Order::read(body)?)),
            ANSWER_WINDOW => Self::AnswerWindow(
                ItemId::new(body.read_i32()?),
                body.read_i32()?,
                body.read_string()?.into_owned(),
                body.read_string()?.into_owned(),
            ),
            SHUT_WINDOW => Self::ShutWindow(ItemId::new(body.read_i32()?)),
            WRITE_LABEL => Self::WriteLabel(
                ItemId::new(body.read_i32()?),
                body.read_string()?.into_owned(),
            ),
            SET_LABEL => {
                let label = ItemId::new(body.read_i32()?);
                let looks = (body.read_i32()?, body.read_i32()?);
                Self::SetLabel(label, looks, body.read_bool()?)
            }
            CONCLUDE_SPEECH => {
                let room = body.read_i32()?;
                Self::ConcludeSpeech(room, (body.read_i32()?, body.read_i32()?))
            }
            SKIP_SCENE => Self::SkipScene,
            _ => return Ok(None),
        }))
    }

    /// A form for a box, after which box it is for.
    fn set(body: &mut PacketReader<'_>, family: Family) -> Result<Self, ReadError> {
        let item = ItemId::new(body.read_i32()?);
        Ok(Self::Set(
            item,
            family,
            form::read(body, family).map(Box::new),
        ))
    }
}

/// How somebody likes the creator tools.
fn menu(body: &mut PacketReader<'_>) -> Result<Menu, ReadError> {
    let (has_button, inspects) = (body.read_bool()?, body.read_bool()?);
    let tries_rooms = body.read_bool()?;
    // Nobody knows what this is.
    body.read_i32()?;
    let menu = Menu {
        has_button,
        inspects,
        tries_rooms,
        mutes_whispers: body.read_bool()?,
        shows_all: body.read_bool()?,
        style: String::new(),
    };
    Ok(menu.in_style(&body.read_string()?))
}

/// The variables a client knows of, each by its name and the number that goes with it.
fn variables(body: &mut PacketReader<'_>) -> Result<Vec<(String, i32)>, ReadError> {
    let count = usize::try_from(body.read_i32()?).unwrap_or(0);
    (0..count.min(MOST_VARIABLES))
        .map(|_| Ok((body.read_string()?.into_owned(), body.read_i32()?)))
        .collect()
}

/// What a client understands of what wired does: the version of what it goes by, which is none if that is
/// below one, and a bit for each thing.
fn understanding(body: &mut PacketReader<'_>) -> Result<Understanding, ReadError> {
    const VEILS: i32 = 1;
    const BENDS: i32 = 2;
    const JUMPS: i32 = 4;
    let (version, things) = (body.read_i32()?, body.read_i32()?);
    let has = |thing: i32| version > 0 && things > 0 && things & thing != 0;
    Ok(Understanding {
        bends: has(BENDS),
        jumps: has(JUMPS),
        veils: has(VEILS),
    })
}
