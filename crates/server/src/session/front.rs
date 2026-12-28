//! What clients ask of what people see who are in no room, and of what everybody works for together.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::front::config::kept;
use crate::front::{Fame, Slot, is_request};
use crate::navigator::{cut, trim};

const GOING_ON: Header = Header::new(2912);
const NEWS: Header = Header::new(1827);
const BONUS: Header = Header::new(957);
const TAKE_BADGE: Header = Header::new(3077);
const HAS_BADGE: Header = Header::new(1364);
const BADGE: Header = Header::new(2318);
const NEXT_RARE: Header = Header::new(410);
const SECONDS: Header = Header::new(271);
const LANDING: Header = Header::new(9410);
const ARRANGE_SLOT: Header = Header::new(9411);
const ARRANGE_SCENE: Header = Header::new(9412);
const CHOOSE: Header = Header::new(9413);
const FORGET_CHOICES: Header = Header::new(9414);
const GOAL: Header = Header::new(1145);
const CROWD: Header = Header::new(1343);
const CROWD_BADGE: Header = Header::new(3872);
const LEADERS: Header = Header::new(2167);
const PRIZES: Header = Header::new(2688);
const FETCH: Header = Header::new(90);
const CHOOSE_FOR_GOAL: Header = Header::new(3536);

/// How long the address of a picture or a link may be.
const LONGEST_ADDRESS: usize = 512;
/// How long a title may be, and what is on a button.
const LONGEST_TITLE: usize = 100;
/// How long what something says may be.
const LONGEST_TEXT: usize = 500;
/// How long the name of what something is may be.
const LONGEST_KIND: usize = 48;

/// Something about what people see who are in no room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrontRequest {
    /// What goes on now, by these dates.
    GoingOn(String),
    /// Somebody wants the news.
    News,
    /// Somebody wants to know what they get for spending enough.
    Bonus,
    /// Somebody wants the badge that is asked for by this name.
    TakeBadge(String),
    /// Somebody wants to know whether they have it.
    HasBadge(String),
    /// Somebody wants to know which it is, as clients asked of old.
    Badge(String),
    /// When the next rare thing is there.
    NextRare,
    /// How long it is until then.
    SecondsUntil(String),
    /// What it looks like.
    Landing,
    /// Somebody has something else in front.
    ArrangeSlot(Box<Slot>),
    /// Somebody has something else behind it.
    ArrangeScene(Box<NewScene>),
    /// Somebody chooses this of that thing in front.
    Choose {
        /// Which thing.
        slot: i32,
        /// What.
        option: i32,
    },
    /// Somebody wants it forgotten what everybody has chosen there.
    ForgetChoices(i32),
    /// Something that is not answered.
    Nothing,
    /// How far everybody has come with what they work for.
    Goal,
    /// How it stands with everybody being in at the same time.
    Crowd,
    /// Somebody wants the badge for that.
    CrowdBadge,
    /// Who have done most for the goal that is called this.
    Leaders(String),
    /// What somebody has won.
    Prizes,
    /// Somebody fetches what they have won with this goal.
    Fetch(i32),
    /// Somebody chooses this for the goal.
    ChooseForGoal(i32),
}

/// What somebody wants behind it all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewScene {
    /// The pictures.
    pub pictures: [String; 4],
    /// Where things are.
    pub places: [i32; 8],
    /// Whether people are to be seen.
    pub shows_people: bool,
    /// Which.
    pub fame: Fame,
    /// Of what they have most.
    pub currency: i32,
    /// Whether it goes on behind the bar. An older client does not say.
    pub is_under_bar: Option<bool>,
    /// Whether there is snow. An older client does not say.
    pub is_festive: Option<bool>,
}

/// How long a client has to wait before it asks the same again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        TAKE_BADGE | LANDING | ARRANGE_SLOT | ARRANGE_SCENE | FORGET_CHOICES | CROWD
        | CROWD_BADGE | FETCH | CHOOSE_FOR_GOAL => Some(Duration::from_secs(1)),
        HAS_BADGE | CHOOSE | GOAL | LEADERS | PRIZES => Some(Duration::from_millis(500)),
        _ => None,
    }
}

fn text(body: &mut PacketReader<'_>, longest: usize) -> Result<String, ReadError> {
    let text = body.read_string()?;
    Ok(cut(trim(&text), longest).to_owned())
}

fn slot(body: &mut PacketReader<'_>) -> Result<Slot, ReadError> {
    Ok(Slot {
        id: body.read_i32()?,
        is_on: body.read_bool()?,
        kind: text(body, LONGEST_KIND)?,
        title: text(body, LONGEST_TITLE)?,
        text: text(body, LONGEST_TEXT)?,
        picture: text(body, LONGEST_ADDRESS)?,
        button: text(body, LONGEST_TITLE)?,
        link: text(body, LONGEST_ADDRESS)?,
        progress: body.read_i32()?,
        progress_text: text(body, LONGEST_TITLE)?,
        config: kept(&body.read_string()?),
    })
}

fn scene(body: &mut PacketReader<'_>) -> Result<NewScene, ReadError> {
    let mut pictures: [String; 4] = Default::default();
    for picture in &mut pictures {
        *picture = text(body, LONGEST_ADDRESS)?;
    }
    let mut places = [0; 8];
    for place in &mut places {
        *place = body.read_i32()?;
    }
    let mut scene = NewScene {
        pictures,
        places,
        shows_people: body.read_bool()?,
        fame: Fame::called(&body.read_string()?),
        currency: body.read_i32()?,
        is_under_bar: None,
        is_festive: None,
    };
    if body.remaining() > 0 {
        scene.is_under_bar = Some(body.read_bool()?);
    }
    if body.remaining() > 0 {
        scene.is_festive = Some(body.read_bool()?);
    }
    Ok(scene)
}

impl FrontRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        let request = |name: String| Some(name).filter(|name| is_request(name));
        Ok(Some(match header {
            GOING_ON => Self::GoingOn(body.read_string()?.into_owned()),
            NEWS => Self::News,
            BONUS => Self::Bonus,
            TAKE_BADGE => {
                request(body.read_string()?.into_owned()).map_or(Self::Nothing, Self::TakeBadge)
            }
            HAS_BADGE => {
                request(body.read_string()?.into_owned()).map_or(Self::Nothing, Self::HasBadge)
            }
            BADGE => Self::Badge(body.read_string()?.into_owned()),
            NEXT_RARE => Self::NextRare,
            SECONDS => Self::SecondsUntil(body.read_string()?.into_owned()),
            LANDING => Self::Landing,
            ARRANGE_SLOT => Self::ArrangeSlot(Box::new(slot(body)?)),
            ARRANGE_SCENE => Self::ArrangeScene(Box::new(scene(body)?)),
            CHOOSE => Self::Choose {
                slot: body.read_i32()?,
                option: body.read_i32()?,
            },
            FORGET_CHOICES => Self::ForgetChoices(body.read_i32()?),
            GOAL => Self::Goal,
            CROWD => Self::Crowd,
            CROWD_BADGE => Self::CrowdBadge,
            LEADERS => Self::Leaders(trim(&body.read_string()?).to_owned()),
            PRIZES => Self::Prizes,
            FETCH => Self::Fetch(body.read_i32()?),
            CHOOSE_FOR_GOAL => Self::ChooseForGoal(body.read_i32()?),
            _ => return Ok(None),
        }))
    }
}
