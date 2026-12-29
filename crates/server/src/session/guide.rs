//! What guides, guardians and those who need them ask.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::guide::{Request, Vote};

const VISIT: Header = Header::new(1052);
const ANSWER: Header = Header::new(1424);
const DUTY: Header = Header::new(1922);
const INVITE: Header = Header::new(234);
const CLOSE_CASE: Header = Header::new(2501);
const CANCEL: Header = Header::new(291);
const ANSWER_CALL: Header = Header::new(3365);
const ASK: Header = Header::new(3338);
const SAY: Header = Header::new(3899);
const VOTE: Header = Header::new(3961);
const REPORT: Header = Header::new(3969);
const RECOMMEND: Header = Header::new(477);
const TYPES: Header = Header::new(519);
const CLOSE: Header = Header::new(887);

/// How long a client has to wait before it asks for help again.
pub(super) fn pause_after(header: Header) -> Option<Duration> {
    (header == ASK).then_some(Duration::from_secs(2))
}

/// What is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuideRequest {
    /// Somebody goes on duty.
    OnDuty {
        /// To show people around.
        shows: bool,
        /// To help them.
        helps: bool,
        /// To judge.
        judges: bool,
    },
    /// Somebody goes off duty.
    OffDuty,
    /// Somebody asks for help.
    Help(Request),
    /// They need none any more.
    Cancel,
    /// A guide takes them, or does not.
    Answer(bool),
    /// Either says something.
    Say(String),
    /// Either types, or no longer does.
    Types(bool),
    /// Either has had enough.
    Close,
    /// Whether a newcomer would recommend their guide.
    Recommend(bool),
    /// Either reports the other.
    Report(String),
    /// A guide wants to go where the newcomer is.
    Visit,
    /// A guide wants the newcomer to come.
    Invite,
    /// A guardian takes a case, or does not.
    Judge(bool),
    /// How a guardian votes. `None` is no vote there is.
    Vote(Option<Vote>),
    /// A guardian has closed the window.
    CloseCase,
}

impl GuideRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            DUTY if !body.read_bool()? => Self::OffDuty,
            DUTY => Self::OnDuty {
                shows: body.read_bool()?,
                helps: body.read_bool()?,
                judges: body.read_bool()?,
            },
            ASK => Self::Help(Request {
                kind: body.read_i32()?,
                text: body.read_string()?.into_owned(),
            }),
            CANCEL => Self::Cancel,
            ANSWER => Self::Answer(body.read_bool()?),
            SAY => Self::Say(body.read_string()?.into_owned()),
            TYPES => Self::Types(body.read_bool()?),
            CLOSE => Self::Close,
            RECOMMEND => Self::Recommend(body.read_bool()?),
            REPORT => Self::Report(body.read_string()?.into_owned()),
            VISIT => Self::Visit,
            INVITE => Self::Invite,
            ANSWER_CALL => Self::Judge(body.read_bool()?),
            VOTE => Self::Vote(Vote::given(body.read_i32()?)),
            CLOSE_CASE => Self::CloseCase,
            _ => return Ok(None),
        }))
    }
}
