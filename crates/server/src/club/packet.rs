//! What a client is told of the clubs.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{A_DAY, ClubCare, Extension, Membership, Plan, Plans, Sort, window};
use crate::account::Account;

const STANDING: Header = Header::new(954);
const PLANS: Header = Header::new(2405);
const EXTENSION: Header = Header::new(3964);

/// Why a client is told how somebody stands with the club.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occasion {
    /// It has asked, or something has changed.
    Any,
    /// They have just come in.
    Arrival,
    /// They have just paid for it.
    Purchase,
}

/// How somebody stands with the club of this name, and for how long they have been in the usual one.
/// `told` is when they were last told.
///
/// # Errors
///
/// [`WriteError`] when the name is too long to send.
pub fn standing(
    account: &Account,
    club: &str,
    occasion: Occasion,
    care: &ClubCare,
    (told, now): (i64, i64),
) -> Result<Packet, WriteError> {
    let nothing = Membership::default();
    let membership = if club.eq_ignore_ascii_case(super::Club::Habbo.name()) {
        &account.club
    } else if club.eq_ignore_ascii_case(super::Club::Builders.name()) {
        &account.builders
    } else {
        &nothing
    };
    let spent = account.club.spent(now);
    let occasion = match occasion {
        Occasion::Purchase => 2,
        _ if care.has_deal_for(membership, now) => 3,
        Occasion::Arrival => 1,
        Occasion::Any => 0,
    };

    let mut packet = PacketWriter::new(STANDING);
    packet.write_string(&club.to_lowercase())?;
    packet.write_i32(short(membership.days_left(now)));
    packet.write_i32(0);
    packet.write_i32(0);
    packet.write_i32(occasion);
    packet.write_bool(spent > 0);
    packet.write_bool(true);
    packet.write_i32(0);
    packet.write_i32(short(spent.div_euclid(A_DAY)));
    packet.write_i32(short(
        membership.left(now).saturating_add(59).div_euclid(60),
    ));
    packet.write_i32(short(now.saturating_sub(told).div_euclid(60)));
    Packet::seal(packet)
}

/// What there is in a window for offers of a club.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn plans(
    plans: &Plans,
    window: i32,
    account: &Account,
    care: &ClubCare,
    now: i64,
) -> Result<Packet, WriteError> {
    let shown: Vec<&Plan> = plans.shown_in(window, care).collect();
    let ends = match window {
        window::BUILDERS => account.builders.ends(now),
        window::MORE_FURNITURE => now,
        _ => account.club.ends(now),
    };
    let mut packet = PacketWriter::new(PLANS);
    packet.write_i32(i32::try_from(shown.len()).unwrap_or(i32::MAX));
    for plan in shown {
        write_plan(&mut packet, plan, ends, now)?;
    }
    packet.write_i32(window);
    Packet::seal(packet)
}

/// What somebody may stay in the club for.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn extension(
    extension: Extension<'_>,
    membership: &Membership,
    now: i64,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(EXTENSION);
    write_plan(&mut packet, extension.plan, membership.ends(now), now)?;
    packet.write_i32(extension.usual.credits);
    packet.write_i32(extension.usual.points);
    packet.write_i32(extension.usual.currency);
    packet.write_i32(short(membership.days_left(now)));
    Packet::seal(packet)
}

/// Writes an offer, with when somebody would be out of the club whose time is over at `ends`.
fn write_plan(
    packet: &mut PacketWriter,
    plan: &Plan,
    ends: i64,
    now: i64,
) -> Result<(), WriteError> {
    let (months, days) = plan.length();
    packet.write_i32(plan.id);
    packet.write_string(&plan.name)?;
    packet.write_bool(false);
    packet.write_i32(plan.credits);
    packet.write_i32(plan.points);
    packet.write_i32(plan.currency);
    packet.write_bool(plan.sort == Sort::Vip);
    packet.write_i32(short(months));
    packet.write_i32(short(days));
    packet.write_bool(plan.is_giftable);
    packet.write_i32(short(days));

    let mut ends = ends.max(now);
    if plan.sort != Sort::MoreFurniture {
        ends = ends.saturating_add(i64::from(plan.days).saturating_mul(A_DAY));
    }
    let day = Timestamp::from_second(ends)
        .unwrap_or_default()
        .to_zoned_datetime(TimeZone::UTC);
    packet.write_i32(day.year().into());
    packet.write_i32(day.month().into());
    packet.write_i32(day.day().into());
    Ok(())
}

fn short(number: i64) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}
