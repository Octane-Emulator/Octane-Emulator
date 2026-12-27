//! What a client is told of the clubs.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::payday::{Due, Payday};
use super::{A_DAY, ClubCare, Extension, Membership, Plan, Plans, Sort, window};
use crate::account::Account;
use crate::furniture::{Article, Sort as ArticleSort};
use crate::shop::packet::{Counter, write_offer};

const STANDING: Header = Header::new(954);
const PLANS: Header = Header::new(2405);
const GIFTS: Header = Header::new(619);
const GIFT_TAKEN: Header = Header::new(659);
const GIFTS_WAIT: Header = Header::new(2188);
const CENTRE: Header = Header::new(3277);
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

/// How many gifts of the club somebody may choose, which there are, and in how many days there is
/// another.
///
/// # Errors
///
/// [`WriteError`] when there are more than fit in a packet.
pub fn gifts(counter: Counter<'_>, account: &Account) -> Result<Packet, WriteError> {
    let (club, now) = (&account.club, counter.now);
    let days = club.spent(now).div_euclid(A_DAY);
    let (until_next, are_left) = if club.runs(now) {
        (
            club.until_gift(now).div_euclid(A_DAY),
            club.gifts(now).saturating_sub(account.club_gifts.into()),
        )
    } else {
        (0, 0)
    };
    let mut packet = PacketWriter::new(GIFTS);
    packet.write_i32(short(until_next));
    packet.write_i32(short(are_left));
    let offers = counter.shop.club_gifts();
    packet.write_i32(short_length(offers.len()));
    for offer in &offers {
        write_offer(&mut packet, counter, offer)?;
    }
    packet.write_i32(short_length(offers.len()));
    for offer in &offers {
        let after = offer.record.details.parse().unwrap_or(0);
        packet.write_i32(offer.record.id);
        packet.write_bool(offer.record.is_for_the_club);
        packet.write_i32(after);
        packet.write_bool(i64::from(after) <= days);
    }
    Packet::seal(packet)
}

/// Somebody has a gift of the club, which they asked for by this name.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn gift_taken(name: &str, articles: &[&Article]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(GIFT_TAKEN);
    packet.write_string(name)?;
    packet.write_i32(short_length(articles.len()));
    for article in articles {
        let name = article.definition.name.as_str();
        packet.write_string(article.sort.letter())?;
        if article.sort == ArticleSort::Badge {
            packet.write_string(&article.details)?;
            continue;
        }
        packet.write_i32(article.definition.sprite);
        let papers = ["wallpaper_single", "floor_single", "landscape_single"];
        packet.write_string(if papers.iter().any(|paper| name.contains(paper)) {
            name.split('_').nth(2).unwrap_or_default()
        } else if article.sort == ArticleSort::Robot
            || name.eq_ignore_ascii_case("poster")
            || name.starts_with("SONG ")
        {
            &article.details
        } else {
            ""
        })?;
        packet.write_i32(1);
        packet.write_bool(false);
    }
    Packet::seal(packet)
}

/// There are gifts of the club for somebody to choose.
///
/// # Errors
///
/// None that a number could cause.
pub fn gifts_wait(how_many: i64) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(GIFTS_WAIT);
    packet.write_i32(short(how_many));
    Packet::seal(packet)
}

/// Since when somebody has been in the club, what they are due on the next payday, and when that is.
///
/// # Errors
///
/// None that these could cause.
pub fn centre(
    club: &Membership,
    due: &Due,
    payday: &Payday,
    timezone: &str,
    now: i64,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CENTRE);
    packet.write_i32(due.days);
    let first = club.first.map(|first| {
        super::payday::at(first, timezone)
            .strftime("%d-%m-%Y")
            .to_string()
    });
    packet.write_string(&first.unwrap_or_default())?;
    packet.write_f64(payday.share());
    packet.write_i32(0);
    packet.write_i32(0);
    packet.write_i32(due.spent);
    packet.write_i32(due.for_staying);
    packet.write_i32(due.for_spending);
    packet.write_i32(short(if payday.is_held {
        payday.minutes_left(now)
    } else {
        0
    }));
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

fn short_length(length: usize) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}
