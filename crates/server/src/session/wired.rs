//! What a client may ask about wired.

use std::time::Duration;

use polaris_game::furniture::wired::contract::Draft;
use polaris_game::furniture::wired::{Family, Form};
use polaris_game::{ItemId, LinkWish, Understanding};
use polaris_protocol::{Header, PacketReader, ReadError};

use super::link;
use crate::wired::form;

const OPEN_BOX: Header = Header::new(768);
const COMPARE_VARIABLES: Header = Header::new(1497);
const SET_TRIGGER: Header = Header::new(1520);
const SUM_UP_VARIABLES: Header = Header::new(1735);
const SET_EXTRA: Header = Header::new(1883);
const SET_EFFECT: Header = Header::new(2281);
const SET_MAKER: Header = Header::new(2310);
const SET_CONDITION: Header = Header::new(3203);
const SET_SELECTOR: Header = Header::new(3883);
const SHOW_CONTRACT: Header = Header::new(9346);
const SET_CONTRACT: Header = Header::new(9347);
const UNDERSTAND: Header = Header::new(10029);

/// How many variables a client can say it knows of. What comes after them is not read.
const MOST_VARIABLES: usize = 4_096;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    let pause = match header {
        SUM_UP_VARIABLES | COMPARE_VARIABLES => 50,
        SET_TRIGGER | SET_EFFECT | SET_CONDITION | SET_EXTRA | SET_SELECTOR | SET_MAKER => 200,
        OPEN_BOX | SHOW_CONTRACT | SET_CONTRACT => 250,
        UNDERSTAND => 500,
        _ if link::has_pause(header) => link::PAUSE,
        _ => return None,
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
            SHOW_CONTRACT => Self::Contract(ItemId::new(body.read_i32()?)),
            SET_CONTRACT => {
                return Ok(Draft::read(body)?.map(|draft| Self::SetContract(Box::new(draft))));
            }
            _ => return Ok(link::read(header, body)?.map(|(link, wish)| Self::Link(link, wish))),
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
