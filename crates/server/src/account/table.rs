//! Accounts, their tickets and the bans on them.

use std::collections::BTreeMap;

use mysql::{PooledConn, Row};
use polaris_game::room::profile::{Backdrop, Gender, Group, NameStyle, Pose};
use polaris_persistence::Prepared;
use polaris_session::Ticket;

use super::{Account, Allowance, Ban, Grant, Preferences, Privacy, Rank, Ranks, Respect, Volumes};
use crate::achievement::{Progress, table as achievements};
use crate::badge::{Badge, table as badges};
use crate::chat::{ChatRecord, table as chat};
use crate::clothing::table as clothing;
use crate::club::{Club, Membership, table as club};
use crate::collectible::table as collectibles;
use crate::craft::table as crafts;
use crate::effect::{Owned, table as effects};
use crate::friend::{FriendList, table as friends};
use crate::guild::invitation::table as invitations;
use crate::guild::table as guilds;
use crate::habbicon::{Album, table as habbicons};
use crate::moderation::records::Sanction;
use crate::moderation::table as moderation;
use crate::navigator::{Personal, table as navigator};
use crate::purse::{Purse, table as money};
use crate::quest::{Pursuits, table as quests};
use crate::room::estate::table as estate;
use crate::store::{Caller, Columns, StoreError};
use crate::talent::Standing;
use crate::task::{Efforts, table as tasks};
use crate::track::{Journeys, table as tracks};

type Conn = Prepared<PooledConn>;

/// The columns of a rank `r`, under names no other table uses.
const RANK: &str = "r.id AS rank_id, r.rank_name, r.level AS rank_level, r.badge AS rank_badge, \
     r.prefix AS rank_prefix, r.prefix_color AS rank_prefix_colour, \
     r.log_commands AS rank_logs_commands, r.room_effect AS rank_effect, r.max_rooms AS rank_rooms, \
     r.max_favourite_rooms AS rank_favourites, r.max_friends AS rank_friends, \
     COALESCE(r.soundboard_cooldown_seconds, -1) AS rank_sound_pause, \
     COALESCE(r.auto_credits_amount, 0) AS rank_credits, \
     COALESCE(r.auto_pixels_amount, 0) AS rank_duckets, \
     COALESCE(r.auto_points_amount, 0) AS rank_points, \
     COALESCE(r.auto_gotw_amount, 0) AS rank_week";

/// Finds whose ticket this is, and spends it unless it is to be kept.
///
/// A ticket's expiry is deliberately not looked at, as in the reference implementation: websites
/// write tickets without one, and leave whatever stood there before.
pub(crate) fn redeem(
    conn: &mut Conn,
    ticket: &Ticket,
    keep: bool,
) -> Result<Option<i32>, StoreError> {
    let holders: Vec<(i32, String)> = conn.exec(
        "SELECT id, auth_ticket FROM users WHERE auth_ticket = ?",
        (ticket.as_str(),),
    )?;
    // The column compares without regard to case or accents, and a ticket is a secret: only the very
    // same one will do.
    let Some((user, _)) = holders
        .into_iter()
        .find(|(_, held)| held == ticket.as_str())
    else {
        return Ok(None);
    };
    if keep {
        return Ok(Some(user));
    }

    // Two connections may hold the same ticket at the same moment. Only one of them spends it.
    let spent = conn
        .exec_iter(
            "UPDATE users SET auth_ticket = '', auth_ticket_expires_at = NULL \
             WHERE id = ? AND auth_ticket = ?",
            (user, ticket.as_str()),
        )?
        .affected_rows();
    Ok((spent == 1).then_some(user))
}

/// The ban on a user, their address or their machine. One on the user comes first: it has a reason
/// to tell them.
pub(crate) fn ban(
    conn: &mut Conn,
    user: i32,
    caller: &Caller,
    now: i64,
) -> Result<Option<Ban>, StoreError> {
    let address = caller.address.to_string();
    let ban: Option<(bool, String, i64)> = conn.exec_first(
        "SELECT user_id = ? AND type IN ('account', 'super') AS on_user, ban_reason, ban_expire \
         FROM bans \
         WHERE ban_expire >= ? AND ( \
             (user_id = ? AND type IN ('account', 'super')) \
             OR (ip = ? AND type IN ('ip', 'super')) \
             OR (machine_id = ? AND machine_id <> '' AND type IN ('machine', 'super'))) \
         ORDER BY on_user DESC, ban_expire DESC LIMIT 1",
        (user, now, user, address, &caller.machine),
    )?;
    Ok(ban.map(|(on_user, reason, until)| Ban {
        user: on_user.then_some(user),
        reason,
        until,
    }))
}

/// Makes settings for somebody who has none.
pub(crate) fn add_settings(conn: &mut Conn, user: i32) -> Result<(), StoreError> {
    conn.exec_drop(
        // In a hotel that is old enough, nothing in the table keeps somebody from having two rows.
        "INSERT IGNORE INTO users_settings (user_id) SELECT id FROM users WHERE id = ? \
         AND NOT EXISTS (SELECT 1 FROM users_settings WHERE user_id = ?)",
        (user, user),
    )?;
    Ok(())
}

/// Everything about a user that the hotel needs while they are in it.
pub(crate) fn find(conn: &mut Conn, user: i32) -> Result<Option<Account>, StoreError> {
    let mut found = row(conn, user)?;
    if found.is_none() {
        // Websites make an account without its settings, and leave it to the hotel to add them.
        add_settings(conn, user)?;
        found = row(conn, user)?;
    }
    let Some(row) = found else {
        return Ok(None);
    };
    let mut row = Columns(row);
    let rank = rank(conn, &mut row)?;
    let chat = chat::record(conn, user, row.get("mute_end_timestamp")?)?;
    let navigator = navigator::personal(conn, user)?;
    let favourites = estate::favourites(conn, user)?;
    let badges = badges::of(conn, user, rank.id)?;
    let wardrobe = Wardrobe {
        clothing: clothing::of(conn, user)?,
        parts: collectibles::parts(conn, user)?,
        effects: effects::of(conn, user)?,
        // Nobody stays outside for these.
        habbicons: habbicons::album(conn, user)
            .inspect_err(|error| tracing::error!(user, %error, "nobody knows their habbicons"))
            .ok(),
    };
    let friends = friends::list(conn, user, row.get_or("max_friends", 0)?, &rank)?;
    let clubs = [
        club::membership(conn, user, Club::Habbo)?,
        club::membership(conn, user, Club::Builders)?,
    ];
    let guilds = (guilds::of(conn, user)?, invitations::count(conn, user)?);
    let purse = money::purse(conn, user, row.get("credits")?)?;
    let known = Known {
        purse,
        rank,
        favourites,
        wardrobe,
        badges,
        recipes: crafts::found_by(conn, user)?,
        navigator,
        chat,
        friends,
        clubs,
        guilds,
        progress: achievements::progress(
            conn,
            user,
            (
                row.get_or("login_streak", 0)?,
                row.get_or("online_time", 0)?,
            ),
        )?,
        quests: quests::of(conn, user)?,
        efforts: tasks::of(conn, user)?,
        journeys: tracks::of(conn, user)?,
        sanctions: moderation::sanctions(conn, user)?,
    };
    account(&mut row, known).map(Some)
}

/// One row of it all. The user comes first: a name that their settings use as well is then theirs.
///
/// The settings have a column for the end of the club as well, which nothing writes any more.
fn row(conn: &mut Conn, user: i32) -> Result<Option<Row>, StoreError> {
    Ok(conn.exec_first(
        format!(
            "SELECT u.id, u.username, u.motto, u.look, u.gender, u.home_room, u.credits, \
                 u.account_created, u.last_online, \
             u.background_id, u.background_stand_id, u.background_overlay_id, \
             u.background_card_id, u.background_border_id, \
             u.profile_avatar_direction, u.profile_avatar_offset_x, u.profile_avatar_offset_y, \
             s.*, \
             {RANK}, \
             g.id AS group_id, g.name AS group_name, g.badge AS group_badge, \
             g.state AS group_state, \
             i.icon_key, v.display_order, \
             p.text AS prefix_text, p.color AS prefix_colour, p.icon AS prefix_icon, \
             p.effect AS prefix_effect, p.font AS prefix_font \
         FROM users u \
         JOIN users_settings s ON s.user_id = u.id \
         JOIN permission_ranks r ON r.id = u.`rank` \
         LEFT JOIN guilds g ON g.id = s.guild_id \
         LEFT JOIN user_nick_icons i ON i.user_id = u.id AND i.active = 1 \
         LEFT JOIN user_prefixes p ON p.user_id = u.id AND p.active = 1 \
         LEFT JOIN user_visual_settings v ON v.user_id = u.id \
         WHERE u.id = ? LIMIT 1"
        ),
        (user,),
    )?)
}

/// The rank in a row, with every permission there is.
fn rank(conn: &mut Conn, row: &mut Columns) -> Result<Rank, StoreError> {
    let id: i32 = row.get("rank_id")?;
    Ok(Rank {
        id,
        name: row.get("rank_name")?,
        level: row.get("rank_level")?,
        badge: row.get("rank_badge")?,
        prefix: row.get("rank_prefix")?,
        prefix_colour: row.get("rank_prefix_colour")?,
        logs_commands: row.flag("rank_logs_commands")?,
        effect: row.get("rank_effect")?,
        most_rooms: row.get("rank_rooms")?,
        most_favourites: row.get("rank_favourites")?,
        most_friends: row.get("rank_friends")?,
        sound_pause: row.get("rank_sound_pause")?,
        allowance: Allowance {
            credits: row.get("rank_credits")?,
            duckets: row.get("rank_duckets")?,
            points: row.get("rank_points")?,
            week: row.get("rank_week")?,
        },
        permissions: permissions(conn, id)?,
    })
}

/// What a rank has of each permission. Each rank is a column of its own there.
fn permissions(conn: &mut Conn, rank: i32) -> Result<BTreeMap<String, Grant>, StoreError> {
    // A number read from the database as one, so there is nothing in it but digits.
    let question = format!("SELECT permission_key, `rank_{rank}` FROM permission_definitions");
    let permissions: Vec<(String, u8)> = conn.exec(question, ())?;
    let granted = |(key, value)| {
        let grant = match value {
            1 => Grant::Held,
            2 => Grant::InOwnRooms,
            _ => Grant::Denied,
        };
        (key, grant)
    };
    Ok(permissions.into_iter().map(granted).collect())
}

/// Every rank there is, and which effects are not for all of them.
pub(crate) fn ranks(conn: &mut Conn) -> Result<Ranks, StoreError> {
    let rows: Vec<Row> = conn.exec(
        format!("SELECT {RANK} FROM permission_ranks r ORDER BY r.id"),
        (),
    )?;
    let ranks: Vec<Rank> = rows
        .into_iter()
        .map(|row| rank(conn, &mut Columns(row)))
        .collect::<Result<_, _>>()?;
    let effects: Vec<(i32, i32)> =
        conn.exec("SELECT effect_id, min_rank FROM special_enables", ())?;
    Ok(Ranks::new(ranks, effects.into_iter().collect()))
}

/// The tags in a text that has a `;` between each two. Nothing after the last counts, but where there is nothing at all it is
/// one tag without a name, which is what clients are told.
fn tags(text: &str) -> Vec<String> {
    let tags = text.trim_end_matches(';');
    if tags.is_empty() && !text.is_empty() {
        return Vec::new();
    }
    tags.split(';').map(str::to_owned).collect()
}

/// Writes down the tags somebody has.
pub(crate) fn keep_tags(conn: &mut Conn, user: i32, tags: &[String]) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE users_settings SET tags = ? WHERE user_id = ?",
        (tags.join(";"), user),
    )?)
}

/// Writes down whether somebody wants to be told what the hotel tells everybody.
pub(crate) fn block_alerts(
    conn: &mut Conn,
    user: i32,
    are_blocked: bool,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE users_settings SET block_alerts = ? WHERE user_id = ?",
        (if are_blocked { "1" } else { "0" }, user),
    )?)
}

/// Writes down how somebody likes the creator tools, and whether whispers from wired furniture are off.
pub(crate) fn keep_menu(
    conn: &mut Conn,
    user: i32,
    menu: &str,
    are_whispers_off: bool,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE users_settings SET wired_menu_preferences = ?, wired_whisper_disabled = ? \
         WHERE user_id = ?",
        (menu, if are_whispers_off { "1" } else { "0" }, user),
    )?)
}

/// Writes down whether somebody wants to hear nothing of what bots say.
pub(crate) fn ignore_bots(conn: &mut Conn, user: i32, are_ignored: bool) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE users_settings SET ignore_bots = ? WHERE user_id = ?",
        (if are_ignored { "1" } else { "0" }, user),
    )?)
}

/// Writes down whether somebody wants to hear nothing of what pets say.
pub(crate) fn ignore_pets(conn: &mut Conn, user: i32, are_ignored: bool) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE users_settings SET ignore_pets = ? WHERE user_id = ?",
        (if are_ignored { "1" } else { "0" }, user),
    )?)
}

/// Writes down how many respects somebody has left to give to pets today.
pub(crate) fn keep_pet_respects(conn: &mut Conn, user: i32, left: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE users_settings SET daily_pet_respect_points = ? WHERE user_id = ?",
        (left, user),
    )?)
}

/// What somebody can put on.
struct Wardrobe {
    /// The clothing they have that is sold.
    clothing: Vec<i32>,
    /// The parts of a figure they have as collectibles.
    parts: Vec<i32>,
    effects: Vec<Owned>,
    habbicons: Option<Album>,
}

/// What is known of somebody from other tables than their own.
struct Known {
    purse: Purse,
    rank: Rank,
    favourites: Vec<i32>,
    /// The clothing they have that is sold, and their effects.
    badges: Vec<Badge>,
    wardrobe: Wardrobe,
    /// The recipes they have found out.
    recipes: Vec<i32>,
    navigator: Personal,
    chat: ChatRecord,
    friends: FriendList,
    clubs: [Membership; 2],
    /// The groups they are in, and how many they were asked to join.
    guilds: (Vec<i32>, i32),
    progress: Progress,
    quests: Pursuits,
    efforts: Efforts,
    journeys: Journeys,
    /// What was done to them.
    sanctions: Vec<Sanction>,
}

fn account(
    row: &mut Columns,
    Known {
        purse,
        rank,
        favourites,
        badges,
        wardrobe:
            Wardrobe {
                clothing,
                parts: collected_parts,
                effects,
                habbicons,
            },
        recipes,
        navigator,
        chat,
        friends,
        clubs: [club, builders],
        guilds: (guilds, invitations),
        progress,
        quests,
        efforts,
        journeys,
        sanctions,
    }: Known,
) -> Result<Account, StoreError> {
    Ok(Account {
        id: row.get("id")?,
        name: row.get("username")?,
        motto: row.get("motto")?,
        tags: tags(&row.get::<String>("tags")?),
        figure: row.get("look")?,
        gender: if row.get::<String>("gender")? == "F" {
            Gender::Female
        } else {
            Gender::Male
        },
        rank,
        home_room: row.get("home_room")?,
        favourites,
        clothing,
        collected_parts,
        recipes,
        effects,
        habbicons,
        badges,
        has_seen_the_tour: row.flag("nux")?,
        backdrop: Backdrop {
            background: row.get("background_id")?,
            stand: row.get("background_stand_id")?,
            overlay: row.get("background_overlay_id")?,
            card: row.get("background_card_id")?,
            border: row.get("background_border_id")?,
        },
        pose: Pose {
            direction: row.get("profile_avatar_direction")?,
            offset_x: row.get("profile_avatar_offset_x")?,
            offset_y: row.get("profile_avatar_offset_y")?,
        },
        name_style: name_style(row)?,
        favourite_group: group(row)?,
        guilds,
        invitations,
        purse,
        space: (row.get("rent_space_id")?, row.get("rent_space_endtime")?),
        achievement_score: row.get("achievement_score")?,
        progress,
        quests,
        efforts,
        journeys,
        talents: Standing {
            citizen: row.get("talent_track_citizenship_level")?,
            helper: row.get("talent_track_helpers_level")?,
        },
        respect: Respect {
            received: row.get("respects_received")?,
            for_people: row.get("daily_respect_points")?,
            for_pets: row.get("daily_pet_respect_points")?,
            replenishes_left: row.get("daily_respect_replenishes")?,
        },
        joined: row.get_or("account_created", 0)?,
        last_here: row.get("last_online")?,
        club,
        builders,
        club_gifts: row.get_or("hc_gifts_claimed", 0)?,
        may_change_name: row.flag("allow_name_change")?,
        may_trade: row.flag("can_trade")?,
        has_earned_trading: row.flag("perk_trade")?,
        is_safety_locked: row.flag("safety_locked")?,
        sanctions,
        tool_window: [
            row.get("modtool_window_x")?,
            row.get("modtool_window_y")?,
            row.get("modtool_window_width")?,
            row.get("modtool_window_height")?,
        ],
        preferences: preferences(row)?,
        navigator,
        chat,
        friends,
    })
}

/// The group they show, if there still is one.
fn group(row: &mut Columns) -> Result<Option<Group>, StoreError> {
    let Some(id) = row.get("group_id")? else {
        return Ok(None);
    };
    Ok(Some(Group {
        id,
        name: row.get("group_name")?,
        badge: row.get("group_badge")?,
        state: row.get("group_state")?,
    }))
}

fn name_style(row: &mut Columns) -> Result<NameStyle, StoreError> {
    let order: String = row.get_or("display_order", String::new())?;
    Ok(NameStyle {
        icon: row.get_or("icon_key", String::new())?,
        prefix: row.get_or("prefix_text", String::new())?,
        prefix_colour: row.get_or("prefix_colour", String::new())?,
        prefix_icon: row.get_or("prefix_icon", String::new())?,
        prefix_effect: row.get_or("prefix_effect", String::new())?,
        prefix_font: row.get_or("prefix_font", String::new())?,
        order: name_order(&order).unwrap_or_else(|| NameStyle::default().order),
    })
}

/// The icon, the prefix and the name, each once, in whichever order.
fn name_order(order: &str) -> Option<String> {
    let order = order.trim().to_ascii_lowercase();
    let mut parts: Vec<&str> = order.split('-').collect();
    parts.sort_unstable();
    (parts == ["icon", "name", "prefix"]).then_some(order)
}

fn preferences(row: &mut Columns) -> Result<Preferences, StoreError> {
    Ok(Preferences {
        volumes: Volumes {
            system: row.get("volume_system")?,
            furniture: row.get("volume_furni")?,
            music: row.get("volume_trax")?,
            soundboard: row.get("volume_soundboard")?,
            wired: row.get("volume_wired")?,
        },
        privacy: Privacy {
            hides_online: row.flag("hide_online")?,
            blocks_following: row.flag("block_following")?,
            blocks_friend_requests: row.flag("block_friendrequests")?,
            blocks_room_invites: row.flag("block_roominvites")?,
            hides_profile: row.flag("hide_profile")?,
        },
        old_chat: row.flag("old_chat")?,
        still_camera: row.flag("block_camera_follow")?,
        ui_flags: row.get("ui_flags")?,
        chat_bubble: row.get("chat_color")?,
        no_wired_whispers: row.flag("wired_whisper_disabled")?,
        chat_mode: row.get("chat_mode")?,
        chat_width: row.get("chat_bubble_width")?,
        chat_speed: row.get("chat_scroll_speed")?,
        chat_text_size: Some(row.get("chat_font_size")?).filter(|size| (0..=4).contains(size)),
        online_notices: row.get("online_indicator_preference")?,
        wired_menu: row.get("wired_menu_preferences")?,
        blocks_alerts: row.flag("block_alerts")?,
        ignores_bots: row.flag("ignore_bots")?,
        ignores_pets: row.flag("ignore_pets")?,
    })
}

/// Writes down what somebody looks like.
pub(crate) fn dress(conn: &mut Conn, user: i32, figure: &str) -> Result<(), StoreError> {
    Ok(conn.exec_drop("UPDATE users SET look = ? WHERE id = ?", (figure, user))?)
}

#[cfg(test)]
mod tests {
    use super::name_order;

    #[test]
    fn a_name_is_written_in_an_order_that_has_every_part_once() {
        assert_eq!(
            name_order(" Name-ICON-prefix ").as_deref(),
            Some("name-icon-prefix")
        );
        for wrong in [
            "",
            "name",
            "name-name-icon",
            "name-icon-prefix-name",
            "a-b-c",
        ] {
            assert_eq!(name_order(wrong), None, "{wrong:?}");
        }
    }
}
