//! What a client says that somebody has seen or done in it, which the hotel cannot know by itself.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

const ACTIVITY: Header = Header::new(3457);
const ADVERTISEMENT: Header = Header::new(2084);

/// The quiz about safety, as clients number it.
const SAFETY_QUIZ: &str = "7";

/// How soon a client may say such a thing again.
pub(super) fn pause_after(header: Header) -> Option<Duration> {
    match header {
        ACTIVITY => Some(Duration::from_millis(250)),
        ADVERTISEMENT => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// What it counts for that somebody has seen something, by what clients call that.
fn seen(action: &str) -> Option<&'static str> {
    Some(match action {
        "forum.can.read.seen" => "SelfModForumCanReadSeen",
        "forum.can.post.seen" => "SelfModForumCanPostSeen",
        "forum.can.start.thread.seen" => "SelfModForumCanPostThrdSeen",
        "forum.can.moderate.seen" => "SelfModForumCanModerateSeen",
        "room.settings.doormode.seen" => "SelfModDoorModeSeen",
        "room.settings.walkthrough.seen" => "SelfModWalkthroughSeen",
        "room.settings.chat.scrollspeed.seen" => "SelfModChatScrollSpeedSeen",
        "room.settings.chat.hearrange.seen" => "SelfModChatHearRangeSeen",
        "room.settings.chat.floodfilter.seen" => "SelfModChatFloodFilterSeen",
        _ => return None,
    })
}

/// Reads what a client says somebody has done, as the names of the achievements that it counts for.
///
/// # Errors
///
/// Returns [`ReadError`] if the body ends too early.
pub(super) fn read(
    header: Header,
    body: &mut PacketReader<'_>,
) -> Result<Option<Vec<&'static str>>, ReadError> {
    if header == ADVERTISEMENT {
        // They have read what helpers do.
        return Ok(Some(vec!["GuideAdvertisementReader"]));
    }
    if header != ACTIVITY {
        return Ok(None);
    }
    let is_quiz = body.read_string()? == "Quiz";
    let is_quiz = body.read_string()? == SAFETY_QUIZ && is_quiz;
    let quiz = is_quiz.then_some("SafetyQuizGraduate");
    let seen = seen(&body.read_string()?);
    Ok(Some(quiz.into_iter().chain(seen).collect()))
}
