//! What a client is told about invitations, and about the groups there are.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::super::{Guild, Tie};
use super::{Extra, Found, Invitation, Openness, Outcome, PER_CHUNK, Withdrawn};
use crate::date::DateFormat;

const CHANGED: Header = Header::new(1022);
const COUNT: Header = Header::new(1937);
const SENT: Header = Header::new(2326);
const RESULT: Header = Header::new(2354);
const SETTINGS: Header = Header::new(3946);
const FOUND: Header = Header::new(9501);

/// What somebody has done about an invitation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    /// They want to join.
    Accept,
    /// They do not.
    Reject,
    /// They have asked somebody and do not any more.
    Cancel,
    /// They want none of those they have.
    RejectAll,
}

/// What came of what somebody has done about an invitation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report<'a> {
    /// The invitation.
    pub invitation: i32,
    /// The group.
    pub guild: i32,
    /// What they have done.
    pub deed: Deed,
    /// What came of it.
    pub outcome: Outcome,
    /// Whether there still is such an invitation.
    pub is_there: bool,
    /// How many invitations they have, if that is known and theirs to know.
    pub left: Option<i32>,
    /// The group once more, with what they are to it.
    pub group: Option<(&'a Guild, Option<Tie>)>,
}

/// Writes down what a group is, in short.
fn sum_up(packet: &mut PacketWriter, guild: &Guild, tie: Option<Tie>) -> Result<(), WriteError> {
    packet.write_i32(guild.id);
    packet.write_string(&guild.name)?;
    packet.write_string(&guild.description)?;
    packet.write_string(&guild.badge)?;
    packet.write_i32(guild.members);
    packet.write_i32(match tie {
        None | Some(Tie::Asking | Tie::Blocked) => 0,
        Some(Tie::Member) => 1,
        Some(Tie::Admin) => 2,
        Some(Tie::Owner) => 3,
    });
    packet.write_i32(guild.room);
    Ok(())
}

/// What came of what somebody has done about an invitation.
///
/// # Errors
///
/// [`WriteError`] when the group has something too long to send.
pub fn result(report: Report<'_>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RESULT);
    packet.write_i32(report.invitation);
    packet.write_i32(report.guild);
    packet.write_i32(match report.deed {
        Deed::Accept => 0,
        Deed::Reject => 1,
        Deed::Cancel => 2,
        Deed::RejectAll => 3,
    });
    packet.write_i32(report.outcome.number());
    packet.write_bool(report.is_there);
    packet.write_bool(report.left.is_some());
    if let Some(left) = report.left {
        packet.write_i32(left);
    }
    packet.write_bool(report.group.is_some());
    if let Some((guild, tie)) = report.group {
        sum_up(&mut packet, guild, tie)?;
    }
    Packet::seal(packet)
}

/// Somebody has been asked to join a group, and has this many invitations.
///
/// # Errors
///
/// [`WriteError`] when the group has something too long to send.
pub fn invited(asked: &Invitation, guild: &Guild, count: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CHANGED);
    packet.write_i32(0);
    packet.write_i32(asked.id);
    packet.write_i32(asked.guild);
    packet.write_i32(count);
    packet.write_i32(asked.room);
    sum_up(&mut packet, guild, None)?;
    packet.write_i32(asked.inviter);
    packet.write_string(&asked.inviter_name)?;
    Packet::seal(packet)
}

/// Somebody is not asked to join a group any more.
///
/// # Errors
///
/// None: the packet always fits.
pub fn withdrawn(gone: Withdrawn) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CHANGED);
    packet.write_i32(1);
    packet.write_i32(gone.id);
    packet.write_i32(gone.guild);
    packet.write_i32(gone.left);
    Packet::seal(packet)
}

/// How many invitations somebody has, when they come in.
///
/// # Errors
///
/// None: the packet always fits.
pub fn count(count: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(COUNT);
    packet.write_i32(count);
    Packet::seal(packet)
}

/// What came of asking somebody to join a group.
///
/// # Errors
///
/// None: the packet always fits.
pub fn sent(guild: i32, user: i32, outcome: Outcome) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SENT);
    packet.write_i32(guild);
    packet.write_i32(user);
    packet.write_i32(outcome.number());
    Packet::seal(packet)
}

/// Who may ask somebody to join a group.
///
/// # Errors
///
/// None: the packet always fits.
pub fn settings(outcome: Outcome, by: Openness) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SETTINGS);
    packet.write_i32(outcome.number());
    packet.write_i32(by.number());
    Packet::seal(packet)
}

/// Some of the groups somebody wanted to see.
///
/// # Errors
///
/// [`WriteError`] when they do not fit.
pub fn found(found: &Found, timezone: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FOUND);
    packet.write_i32(found.search.request);
    packet.write_i32(found.outcome.number());
    packet.write_i32(found.search.shelf);
    packet.write_i32(found.search.chunk.max(0));
    packet.write_i32(PER_CHUNK);
    packet.write_string(&found.search.query)?;
    packet.write_i32(found.count);
    packet.write_i32(i32::try_from(found.rows.len()).unwrap_or(i32::MAX));
    let date = DateFormat::new("dd-MM-yyyy");
    for row in &found.rows {
        sum_up(&mut packet, &row.guild, row.tie)?;
        match &row.extra {
            Extra::None => {}
            Extra::Invitation(asked) => {
                packet.write_i32(asked.id);
                packet.write_i32(asked.inviter);
                packet.write_string(&asked.inviter_name)?;
            }
            Extra::Joined(count) => packet.write_i32(*count),
            Extra::Made(at) => packet.write_string(&date.write(*at, timezone))?,
        }
    }
    Packet::seal(packet)
}
