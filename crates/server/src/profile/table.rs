//! What is known of somebody, in the database.

use mysql::{Row, params};
use polaris_game::room::profile::Backdrop;

use super::records::ProfileRecords;
use super::{Bond, Flourish, Gallery, Part, Portrait, Reserve, Setting, stood};
use crate::account::Preferences;
use crate::finery::records::FineryRecords as _;
use crate::friend::Whom;
use crate::guild::records::GuildRecords as _;
use crate::store::{Columns, MySqlStore, StoreError};

/// What somebody has picked, from their row of `users`.
pub(crate) fn setting(row: &mut Columns) -> Result<Setting, StoreError> {
    Ok(Setting {
        backdrop: Backdrop {
            background: row.get("background_id")?,
            stand: row.get("background_stand_id")?,
            overlay: row.get("background_overlay_id")?,
            card: row.get("background_card_id")?,
            border: row.get("background_border_id")?,
        },
        flourish: Flourish {
            banner: row.get("profile_banner_id")?,
            accent: row.get("profile_accent_id")?,
        },
        pose: stood([
            row.get("profile_avatar_direction")?,
            row.get("profile_avatar_offset_x")?,
            row.get("profile_avatar_offset_y")?,
        ]),
    })
}

impl ProfileRecords for MySqlStore {
    fn person_in_full(&self, whom: &Whom, viewer: i32) -> Result<Option<Portrait>, StoreError> {
        let (condition, value) = match whom {
            Whom::User(id) => ("u.id = :whom", id.to_string()),
            Whom::Called(name) => ("u.username = :whom", name.clone()),
        };
        let row: Option<Row> = self.conn()?.exec_first(
            format!(
                "SELECT u.id, u.username, u.look, u.motto, u.account_created, u.last_online, \
                     u.background_id, u.background_stand_id, u.background_overlay_id, u.background_card_id, \
                     u.background_border_id, u.profile_banner_id, u.profile_accent_id, \
                     u.profile_avatar_direction, u.profile_avatar_offset_x, u.profile_avatar_offset_y, \
                     u.profile_banner_image, u.profile_background_image, u.profile_background_style, \
                     s.achievement_score, s.hide_profile, \
                     (SELECT COUNT(*) FROM messenger_friendships WHERE user_one_id = u.id) AS friends, \
                     EXISTS(SELECT 1 FROM messenger_friendrequests \
                         WHERE user_to_id = u.id AND user_from_id = :viewer) AS is_asked, \
                     (SELECT COUNT(DISTINCT badge_code) FROM users_badges WHERE user_id = u.id) AS badges \
                 FROM users u LEFT JOIN users_settings s ON s.user_id = u.id WHERE {condition} LIMIT 1"
            ),
            params! { "whom" => value, "viewer" => viewer },
        )?;
        let Some(row) = row else { return Ok(None) };
        let mut row = Columns(row);
        let id = row.get("id")?;
        let member_of: Vec<i32> = self.conn()?.exec(
            "SELECT guild_id FROM guilds_members WHERE user_id = ? AND level_id <= 2 ORDER BY member_since",
            (id,),
        )?;
        let mut guilds = self.guilds(&member_of)?;
        guilds.sort_by_key(|guild| member_of.iter().position(|&id| id == guild.id));
        let hides: String = row.get_or("hide_profile", String::new())?;
        Ok(Some(Portrait {
            id,
            name: row.get("username")?,
            figure: row.get("look")?,
            motto: row.get("motto")?,
            joined: row.get_or("account_created", 0)?,
            score: row.get_or("achievement_score", 0)?,
            is_hidden: hides == "1",
            friends: row.get("friends")?,
            is_asked: row.flag("is_asked")?,
            guilds,
            last_here: row.get("last_online")?,
            setting: setting(&mut row)?,
            name_style: self.finery(id)?.style(),
            badges: row.get("badges")?,
            pictures: [
                row.get_or("profile_banner_image", String::new())?,
                row.get_or("profile_background_image", String::new())?,
            ],
            mixture: row.get("profile_background_style")?,
            ..Portrait::default()
        }))
    }

    fn bonds(&self, user: i32) -> Result<(bool, Vec<Bond>), StoreError> {
        let mut conn = self.conn()?;
        let hides: Option<String> = conn.exec_first(
            "SELECT hide_profile FROM users_settings WHERE user_id = ? LIMIT 1",
            (user,),
        )?;
        let bonds: Vec<(i32, i32, String, String)> = conn.exec(
            "SELECT f.relation, u.id, u.username, u.look FROM messenger_friendships f \
             JOIN users u ON u.id = f.user_two_id \
             WHERE f.user_one_id = ? AND f.relation BETWEEN 1 AND 3 ORDER BY f.id",
            (user,),
        )?;
        let bond = |(relation, friend, name, figure)| Bond {
            relation,
            friend,
            name,
            figure,
        };
        Ok((
            hides.as_deref() == Some("1"),
            bonds.into_iter().map(bond).collect(),
        ))
    }

    fn gallery(&self) -> Result<Gallery, StoreError> {
        let parts: Vec<(i32, String, i32, bool, bool)> = self.conn()?.exec(
            "SELECT id, category, min_rank, is_hc_only, is_ambassador_only FROM infostand_backgrounds",
            (),
        )?;
        let part = |(number, name, rank, is_for_club, is_for_ambassadors): (
            i32,
            String,
            i32,
            bool,
            bool,
        )| {
            let reserve = Reserve {
                rank,
                is_for_club,
                is_for_ambassadors,
            };
            Some(((Part::named(&name)?, number), reserve))
        };
        Ok(Gallery::new(parts.into_iter().filter_map(part)))
    }

    fn keep_setting(&self, user: i32, setting: Setting) -> Result<(), StoreError> {
        let Setting {
            backdrop,
            flourish,
            pose,
        } = setting;
        Ok(self.conn()?.exec_drop(
            "UPDATE users SET background_id = :background, background_stand_id = :stand, \
                 background_overlay_id = :overlay, background_card_id = :card, \
                 background_border_id = :border, profile_banner_id = :banner, profile_accent_id = :accent, \
                 profile_avatar_direction = :direction, profile_avatar_offset_x = :right, \
                 profile_avatar_offset_y = :down WHERE id = :user",
            params! {
                "background" => backdrop.background,
                "stand" => backdrop.stand,
                "overlay" => backdrop.overlay,
                "card" => backdrop.card,
                "border" => backdrop.border,
                "banner" => flourish.banner,
                "accent" => flourish.accent,
                "direction" => pose.direction,
                "right" => pose.offset_x,
                "down" => pose.offset_y,
                user,
            },
        )?)
    }

    fn block(&self, user: i32, other: i32, is_blocked: bool) -> Result<(), StoreError> {
        let change = if is_blocked {
            "INSERT IGNORE INTO users_blocked (user_id, target_id) VALUES (?, ?)"
        } else {
            "DELETE FROM users_blocked WHERE user_id = ? AND target_id = ?"
        };
        Ok(self.conn()?.exec_drop(change, (user, other))?)
    }

    fn keep_preferences(&self, user: i32, likes: &Preferences) -> Result<(), StoreError> {
        const fn switch(is_on: bool) -> &'static str {
            if is_on { "1" } else { "0" }
        }
        let privacy = likes.privacy;
        Ok(self.conn()?.exec_drop(
            "UPDATE users_settings SET volume_system = :system, volume_furni = :furniture, \
                 volume_trax = :music, volume_wired = :wired, hide_online = :online, \
                 block_following = :following, block_friendrequests = :requests, \
                 block_roominvites = :invites, hide_profile = :profile, old_chat = :old_chat, \
                 block_camera_follow = :camera, ui_flags = :flags, wired_whisper_disabled = :whispers, \
                 chat_mode = :mode, chat_bubble_width = :width, chat_scroll_speed = :speed, \
                 online_indicator_preference = :notices, wired_menu_preferences = :menu \
             WHERE user_id = :user LIMIT 1",
            params! {
                "system" => likes.volumes.system,
                "furniture" => likes.volumes.furniture,
                "music" => likes.volumes.music,
                "wired" => likes.volumes.wired,
                "online" => switch(privacy.hides_online),
                "following" => switch(privacy.blocks_following),
                "requests" => switch(privacy.blocks_friend_requests),
                "invites" => switch(privacy.blocks_room_invites),
                "profile" => switch(privacy.hides_profile),
                "old_chat" => switch(likes.old_chat),
                "camera" => switch(likes.still_camera),
                "flags" => likes.ui_flags,
                "whispers" => switch(likes.no_wired_whispers),
                "mode" => likes.chat_mode,
                "width" => likes.chat_width,
                "speed" => likes.chat_speed,
                "notices" => likes.online_notices,
                "menu" => &likes.wired_menu,
                user,
            },
        )?)
    }
}
