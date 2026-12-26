//! People and rooms to test with: nothing about them stands out.

use std::collections::BTreeMap;

use polaris_game::IdleChoice;
use polaris_game::room::profile::{Backdrop, Gender, NameStyle, Pose};

use crate::account::{Account, Preferences, Rank, Respect};
use crate::room::{Access, Chat, Model, Moderation, Papers, RoomRecord};

/// Somebody called `user-<id>`.
#[must_use]
pub fn account(id: i32) -> Account {
    Account {
        id,
        name: format!("user-{id}"),
        motto: String::new(),
        figure: "hd-180-1".to_owned(),
        gender: Gender::Male,
        rank: Rank {
            id: 1,
            name: "User".to_owned(),
            level: 1,
            badge: String::new(),
            prefix: String::new(),
            prefix_colour: String::new(),
            permissions: BTreeMap::new(),
        },
        home_room: 0,
        has_seen_the_tour: true,
        backdrop: Backdrop::default(),
        pose: Pose::default(),
        name_style: NameStyle::default(),
        favourite_group: None,
        achievement_score: 0,
        respect: Respect::default(),
        club_until: 0,
        may_change_name: false,
        may_trade: true,
        has_earned_trading: false,
        is_safety_locked: false,
        preferences: Preferences::default(),
    }
}

/// An open room of three by three, with its door at the left, belonging to user 1.
#[must_use]
pub fn room(id: i32) -> RoomRecord {
    RoomRecord {
        id,
        name: format!("room-{id}"),
        description: String::new(),
        owner_id: 1,
        owner_name: "user-1".to_owned(),
        access: Access::Open,
        password: String::new(),
        max_users: 25,
        category: 0,
        score: 0,
        tags: Vec::new(),
        is_public: false,
        is_staff_pick: false,
        allows_pets: false,
        trade_mode: 0,
        group: None,
        model: Model {
            name: "model_a".to_owned(),
            door_x: 0,
            door_y: 1,
            door_direction: 2,
            squares: "xxxx\r0000\rx000\rx000".to_owned(),
        },
        papers: Papers {
            wall: "0.0".to_owned(),
            floor: "0.0".to_owned(),
            landscape: "0.0".to_owned(),
        },
        hides_walls: false,
        wall_thickness: 0,
        floor_thickness: 0,
        wall_height: -1,
        chat: Chat::default(),
        moderation: Moderation::default(),
        allows_walkthrough: true,
        allows_diagonals: true,
        leaves_by_door: true,
        idling: IdleChoice::default(),
    }
}
