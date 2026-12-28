//! What a client asks about quests.

use polaris_protocol::{Header, PacketReader, ReadError};

const ACTIVATE: Header = Header::new(793);
const SEASONAL: Header = Header::new(1190);
const START: Header = Header::new(1697);
const REJECT: Header = Header::new(2397);
const OF_TODAY: Header = Header::new(2486);
const TRACKER: Header = Header::new(2750);
const CANCEL_DAILY: Header = Header::new(3133);
const LIST: Header = Header::new(3333);
const ACCEPT: Header = Header::new(3604);
const TASKS: Header = Header::new(4100);
const CLAIM_TASK: Header = Header::new(4101);

/// Something a client asks about quests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuestRequest {
    /// It wants to show what there is.
    List,
    /// It wants to show what there is of a season.
    Seasonal,
    /// It wants to show the so manieth of the easy ones of the day, or of the others.
    OfToday(bool, i32),
    /// Somebody takes this one.
    Accept(i32),
    /// Somebody takes the next of this campaign.
    Start(String),
    /// Somebody goes on with the one they are on, or with the next.
    GoOn,
    /// Somebody does not want to be on this one any more.
    Reject(i32),
    /// Somebody does not want to be on the one of the day any more.
    RejectDaily,
    /// It wants to show the tasks of the day.
    Tasks,
    /// Somebody wants the reward for the one that goes by this number.
    ClaimTask(i32),
}

impl QuestRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            LIST => Self::List,
            SEASONAL => Self::Seasonal,
            OF_TODAY => Self::OfToday(body.read_bool()?, body.read_i32()?),
            ACCEPT | ACTIVATE => Self::Accept(body.read_i32()?),
            START => Self::Start(body.read_string()?.into_owned()),
            TRACKER => Self::GoOn,
            REJECT => Self::Reject(body.read_i32()?),
            CANCEL_DAILY => Self::RejectDaily,
            TASKS => Self::Tasks,
            CLAIM_TASK => Self::ClaimTask(body.read_i32()?),
            _ => return Ok(None),
        }))
    }
}
