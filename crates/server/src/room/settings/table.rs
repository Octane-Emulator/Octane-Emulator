//! How a room is set.

use mysql::{PooledConn, params};
use polaris_persistence::Prepared;

use crate::room::RoomRecord;
use crate::store::StoreError;

/// Writes down everything about a room that its owner can set in its window.
pub(crate) fn save(conn: &mut Prepared<PooledConn>, room: &RoomRecord) -> Result<(), StoreError> {
    let flag = |is_set: bool| if is_set { "1" } else { "0" };
    Ok(conn.exec_drop(
        "UPDATE rooms SET name = :name, description = :description, state = :access, \
             password = :password, users_max = :max_users, category = :category, tags = :tags, \
             trade_mode = :trade_mode, allow_other_pets = :pets, \
             allow_other_pets_eat = :feeds, mute_all_pets = :silences, \
             allow_walkthrough = :walkthrough, allow_underpass = :underpass, \
             leave_on_door_tile = :door, \
             allow_hidewall = :hides, thickness_wall = :wall, \
             thickness_floor = :floor, chat_mode = :mode, chat_weight = :weight, \
             chat_speed = :speed, chat_hearing_distance = :distance, \
             chat_protection = :protection, who_can_mute = :mute, who_can_kick = :kick, \
             who_can_ban = :ban, idle_sleep_enabled = :sleeps, \
             idle_sleep_timeout_seconds = :sleeps_after, idle_autokick_enabled = :leaves, \
             idle_autokick_timeout_seconds = :leaves_after \
         WHERE id = :room",
        params! {
            "name" => &room.name,
            "description" => &room.description,
            "access" => room.access.name(),
            "password" => &room.password,
            "max_users" => room.max_users,
            "category" => room.category,
            "tags" => joined(&room.tags),
            "trade_mode" => room.trade_mode,
            "pets" => flag(room.allows_pets),
            "feeds" => flag(room.feeds_pets),
            "silences" => room.silences_pets,
            "walkthrough" => flag(room.allows_walkthrough),
            "underpass" => flag(room.allows_underpass),
            "door" => room.leaves_by_door,
            "hides" => flag(room.hides_walls),
            "wall" => room.wall_thickness,
            "floor" => room.floor_thickness,
            "mode" => room.chat.mode,
            "weight" => room.chat.weight,
            "speed" => room.chat.speed,
            "distance" => room.chat.distance,
            "protection" => room.chat.protection,
            "mute" => room.moderation.mute,
            "kick" => room.moderation.kick,
            "ban" => room.moderation.ban,
            "sleeps" => room.idling.sleeps,
            "sleeps_after" => room.idling.sleeps_after,
            "leaves" => room.idling.leaves,
            "leaves_after" => room.idling.leaves_after,
            "room" => room.id,
        },
    )?)
}

/// Tags as they are kept in one text.
pub(super) fn joined(tags: &[String]) -> String {
    tags.iter().flat_map(|tag| [tag.as_str(), ";"]).collect()
}
