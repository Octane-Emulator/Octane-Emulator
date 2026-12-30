//! What somebody's client is told of themselves.

use octane_game::room::profile::Gender;
use octane_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Account, Grant};
use crate::house::House;

const PERMISSIONS: Header = Header::new(411);
const PREFERENCES: Header = Header::new(513);
const ACHIEVEMENT_SCORE: Header = Header::new(1968);
const SAFETY: Header = Header::new(1243);
const PERKS: Header = Header::new(2586);
const LOOKS_LIKE: Header = Header::new(2429);
const USER_DATA: Header = Header::new(2725);
const BUBBLES: Header = Header::new(946);
const HOME_ROOM: Header = Header::new(2875);

/// Whether an account is locked for safety, which a client keeps showing for as long as it is.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn safety(is_locked: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SAFETY);
    packet.write_i32(i32::from(!is_locked));
    Packet::seal(packet)
}

/// Something the client offers those who may have it.
struct Perk {
    code: &'static str,
    /// Why somebody does not have it, as the client's texts name it.
    refusal: &'static str,
    lies_with: LiesWith,
}

/// Whom a perk is for.
enum LiesWith {
    /// Whoever holds the permission. The answer is for a hotel that does not have it.
    Permission(&'static str, bool),
    /// Whoever may trade.
    Trading,
}

const fn perk(code: &'static str, permission: &'static str, unknown: bool) -> Perk {
    perk_with_refusal(code, "", permission, unknown)
}

const fn perk_with_refusal(
    code: &'static str,
    refusal: &'static str,
    permission: &'static str,
    unknown: bool,
) -> Perk {
    Perk {
        code,
        refusal,
        lies_with: LiesWith::Permission(permission, unknown),
    }
}

const ALL_PERKS: [Perk; 14] = [
    perk_with_refusal(
        "USE_GUIDE_TOOL",
        "requirement.unfulfilled.helper_level_4",
        "acc_helper_use_guide_tool",
        false,
    ),
    perk("GIVE_GUIDE_TOURS", "acc_helper_give_guide_tours", false),
    perk_with_refusal(
        "JUDGE_CHAT_REVIEWS",
        "requirement.unfulfilled.helper_level_6",
        "acc_helper_judge_chat_reviews",
        false,
    ),
    perk_with_refusal(
        "VOTE_IN_COMPETITIONS",
        "requirement.unfulfilled.helper_level_2",
        "acc_perk_vote_in_competitions",
        true,
    ),
    perk("CALL_ON_HELPERS", "acc_perk_call_on_helpers", true),
    perk("CITIZEN", "acc_perk_citizen", true),
    Perk {
        code: "TRADE",
        refusal: "requirement.unfulfilled.no_trade_lock",
        lies_with: LiesWith::Trading,
    },
    perk_with_refusal(
        "HEIGHTMAP_EDITOR_BETA",
        "requirement.unfulfilled.feature_disabled",
        "acc_floorplan_editor",
        false,
    ),
    perk("BUILDER_AT_WORK", "acc_perk_builder_at_work", true),
    perk("CAMERA", "acc_camera", false),
    perk(
        "NAVIGATOR_PHASE_TWO_2014",
        "acc_perk_navigator_phase_two",
        true,
    ),
    perk("MOUSE_ZOOM", "acc_perk_mouse_zoom", true),
    perk(
        "NAVIGATOR_ROOM_THUMBNAIL_CAMERA",
        "acc_perk_navigator_thumbnail_camera",
        true,
    ),
    perk(
        "HABBO_CLUB_OFFER_BETA",
        "acc_perk_habbo_club_offer_beta",
        true,
    ),
];

/// Whether somebody may trade in this hotel.
pub(crate) const fn may_trade(account: &Account, house: &House) -> bool {
    account.may_trade && (account.has_earned_trading || !house.trading_is_earned)
}

/// The room somebody calls home, and the one to show them now. Either may be 0, for none.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn home_room(account: &Account, house: &House, goes_on: bool) -> Result<Packet, WriteError> {
    let starts_at_home =
        !account.tour.is_over || (house.starts_in_a_room && account.home_room != 0);
    let start = if goes_on {
        0
    } else if starts_at_home {
        account.home_room
    } else if house.starts_in_a_room {
        house.home_room.max(0)
    } else {
        0
    };

    home(account.home_room, start)
}

/// The room somebody calls home, which is the one to show them now as well.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn home_of(account: &Account) -> Result<Packet, WriteError> {
    home(account.home_room, account.home_room)
}

/// The room somebody calls home, and the one to show them now. Either may be 0, for none.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn home(home: i32, start: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(HOME_ROOM);
    packet.write_i32(home);
    packet.write_i32(start);
    Packet::seal(packet)
}

/// Their rank, and every permission it has.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn permissions(account: &Account, now: i64) -> Result<Packet, WriteError> {
    let rank = &account.rank;
    let granted: Vec<(&str, i32)> = rank
        .permissions
        .iter()
        .filter_map(|(key, grant)| match grant {
            Grant::Denied => None,
            Grant::Held => Some((key.as_str(), 1)),
            Grant::InOwnRooms => Some((key.as_str(), 2)),
        })
        .collect();

    let mut packet = PacketWriter::new(PERMISSIONS);
    packet.write_i32(if account.is_in_club(now) { 2 } else { 0 });
    packet.write_i32(rank.level);
    packet.write_bool(rank.holds("acc_ambassador"));
    packet.write_i32(rank.id);
    packet.write_string(&rank.name)?;
    packet.write_string(&rank.badge)?;
    packet.write_string(&rank.prefix)?;
    packet.write_string(&rank.prefix_colour)?;
    packet.write_i32(count(granted.len()));
    for (key, value) in granted {
        packet.write_string(key)?;
        packet.write_i32(value);
    }
    Packet::seal(packet)
}

/// Their achievement points.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn achievement_score(account: &Account) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ACHIEVEMENT_SCORE);
    packet.write_i32(account.achievement_score);
    Packet::seal(packet)
}

/// The bubbles they have bought to speak in, with the lowest number first.
///
/// # Errors
///
/// None that can happen, as nobody can buy that many.
pub fn bubbles(account: &Account) -> Result<Packet, WriteError> {
    let mut owned: Vec<i32> = account.chat.owned_bubbles.iter().copied().collect();
    owned.sort_unstable();
    let mut packet = PacketWriter::new(BUBBLES);
    packet.write_i32(i32::try_from(owned.len()).unwrap_or(i32::MAX));
    for bubble in owned {
        packet.write_i32(bubble);
    }
    Packet::seal(packet)
}

/// Who they are.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn user_data(account: &Account, house: &House) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(USER_DATA);
    packet.write_i32(account.id);
    packet.write_string(&account.name)?;
    packet.write_string(&account.figure)?;
    packet.write_string(match account.gender {
        Gender::Male => "M",
        Gender::Female => "F",
    })?;
    packet.write_string(&account.motto)?;
    // A real name, which nobody is asked for, and whether they get post, which nobody does.
    packet.write_string(&account.name)?;
    packet.write_bool(false);
    packet.write_i32(account.respect.received);
    packet.write_i32(account.respect.for_people);
    packet.write_i32(account.respect.for_pets);
    // Whether what they do is published elsewhere, and when they were last here.
    packet.write_bool(false);
    packet.write_string("01-01-1970 00:00:00")?;
    packet.write_bool(account.may_change_name);
    packet.write_bool(account.is_safety_locked);
    packet.write_bool(!may_trade(account, house));
    // The colour of their name.
    packet.write_string("")?;
    packet.write_i32(account.respect.replenishes_left);
    packet.write_i32(house.respect.daily.for_people);
    Packet::seal(packet)
}

/// What somebody looks like now, for themselves.
///
/// # Errors
///
/// When the figure is longer than a packet can say.
pub fn looks_like(figure: &str, gender: Gender) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(LOOKS_LIKE);
    packet.write_string(figure)?;
    packet.write_string(gender.letter())?;
    Packet::seal(packet)
}

/// What the client offers them.
///
/// # Errors
///
/// None that can happen: every text in it is one of ours.
pub fn perks(account: &Account, house: &House) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PERKS);
    packet.write_i32(count(ALL_PERKS.len()));
    for perk in &ALL_PERKS {
        packet.write_string(perk.code)?;
        packet.write_string(perk.refusal)?;
        packet.write_bool(match perk.lies_with {
            LiesWith::Permission(key, unknown) => account.rank.holds_or(key, unknown),
            LiesWith::Trading => may_trade(account, house),
        });
    }
    Packet::seal(packet)
}

/// How they like their client. What others may not do, the client asks the other way round.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn preferences(account: &Account) -> Result<Packet, WriteError> {
    let likes = &account.preferences;
    let mut packet = PacketWriter::new(PREFERENCES);
    packet.write_i32(likes.volumes.system);
    packet.write_i32(likes.volumes.furniture);
    packet.write_i32(likes.volumes.music);
    packet.write_bool(likes.old_chat);
    packet.write_bool(likes.privacy.blocks_room_invites);
    packet.write_bool(likes.still_camera);
    packet.write_i32(likes.ui_flags);
    packet.write_i32(likes.chat_bubble);
    packet.write_bool(!likes.privacy.hides_online);
    packet.write_bool(!likes.privacy.blocks_following);
    packet.write_bool(!likes.privacy.blocks_friend_requests);
    packet.write_i32(likes.volumes.soundboard);
    packet.write_bool(likes.no_wired_whispers);
    packet.write_i32(likes.chat_mode);
    packet.write_i32(likes.chat_width);
    packet.write_i32(likes.chat_speed);
    packet.write_i32(likes.online_notices);
    packet.write_bool(!likes.privacy.hides_profile);
    packet.write_string(&likes.wired_menu)?;
    packet.write_i32(likes.volumes.wired);
    packet.write_i32(likes.chat_text_size.unwrap_or(-1));
    Packet::seal(packet)
}

/// A number of things, as the protocol counts them. One that does not fit would not fit in a packet.
fn count(things: usize) -> i32 {
    i32::try_from(things).unwrap_or(i32::MAX)
}
