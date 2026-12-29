//! People, rooms, furniture bots and pets to test with: nothing about them stands out.

use std::collections::BTreeMap;
use std::sync::Arc;

use polaris_game::furniture::{Drawing, Kind, Mount, Owner};
use polaris_game::room::bot::{Bot, BotId, Patter, Trade};
use polaris_game::room::pet::{Looks, Needs, Pet, PetId, Species};
use polaris_game::room::profile::{Backdrop, Gender, NameStyle, Pose};
use polaris_game::{Definition, Item, ItemId};

use crate::account::{Account, Allowance, Preferences, Rank, Respect};
use crate::achievement::Progress;
use crate::chat::ChatRecord;
use crate::club::Membership;
use crate::friend::FriendList;
use crate::furniture::{Article, Category, Place, StoredItem};
use crate::lending::Allotment;
use crate::navigator::Personal;
use crate::newcomer::Tour;
use crate::profile::Flourish;
use crate::purse::Purse;
use crate::quest::Pursuits;
use crate::room::{Access, Chat, Idling, Model, Moderation, Papers, RoomRecord};
use crate::soundboard::Pressers;
use crate::talent::Standing;
use crate::task::Efforts;
use crate::track::Journeys;

/// Somebody called `user-<id>`.
#[must_use]
pub fn account(id: i32) -> Account {
    Account {
        id,
        name: format!("user-{id}"),
        motto: String::new(),
        tags: Vec::new(),
        figure: "hd-180-1".to_owned(),
        gender: Gender::Male,
        rank: Rank {
            id: 1,
            name: "User".to_owned(),
            level: 1,
            badge: String::new(),
            prefix: String::new(),
            prefix_colour: String::new(),
            logs_commands: false,
            effect: 0,
            most_rooms: 0,
            most_favourites: 0,
            most_friends: 0,
            sound_pause: 60,
            allowance: Allowance::default(),
            permissions: BTreeMap::new(),
        },
        own: Vec::new(),
        home_room: 0,
        favourites: Vec::new(),
        clothing: Vec::new(),
        collected_parts: Vec::new(),
        recipes: Vec::new(),
        effects: Vec::new(),
        badges: Vec::new(),
        icons: None,
        tour: Tour::left(true, 1, true),
        is_new: false,
        backdrop: Backdrop::default(),
        flourish: Flourish::default(),
        pose: Pose::default(),
        name_style: NameStyle::default(),
        badge_rank: None,
        favourite_group: None,
        guilds: Vec::new(),
        invitations: 0,
        purse: Purse::default(),
        space: (0, 0),
        achievement_score: 0,
        progress: Progress::default(),
        quests: Pursuits::default(),
        efforts: Efforts::default(),
        journeys: Journeys::default(),
        talents: Standing::default(),
        respect: Respect::default(),
        joined: 0,
        last_here: 0,
        club: Membership::default(),
        builders: Membership::default(),
        allotment: Allotment::default(),
        club_gifts: 0,
        may_change_name: false,
        may_trade: true,
        sanctions: Vec::new(),
        tool_window: [0; 4],
        has_earned_trading: false,
        is_safety_locked: false,
        preferences: Preferences::default(),
        navigator: Personal::default(),
        chat: ChatRecord::default(),
        friends: FriendList {
            most: 300,
            ..FriendList::default()
        },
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
        feeds_pets: false,
        silences_pets: false,
        trade_mode: 0,
        group: None,
        event: None,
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
        poll: 0,
        soundboard: Pressers::Off,
        shows_videos: false,
        hides_walls: false,
        wall_thickness: 0,
        floor_thickness: 0,
        wall_height: -1,
        chat: Chat::default(),
        moderation: Moderation::default(),
        allows_walkthrough: true,
        allows_diagonals: true,
        hides_wired: false,
        roller_speed: 4,
        allows_underpass: false,
        leaves_by_door: true,
        idling: Idling::default(),
        is_locked_for_loans: false,
        timezone: String::new(),
        wired: None,
    }
}

/// A box for the floor, one square wide and one high, with two states. It takes things on top, and
/// everything may be done with it.
#[must_use]
pub fn article(id: i32) -> Article {
    Article {
        definition: Arc::new(Definition {
            id,
            sprite: id.saturating_add(1000),
            name: format!("box-{id}"),
            title: String::new(),
            mount: Mount::Floor,
            width: 1,
            length: 1,
            height: 1.0,
            heights: Vec::new(),
            allows_stacking: true,
            allows_walking: false,
            allows_sitting: false,
            allows_lying: false,
            is_invisible: false,
            states: 2,
            kind: Kind::named("default"),
            service: polaris_game::furniture::Service::default(),
            drawing: Drawing::default(),
        }),
        title: format!("Box {id}"),
        category: Category::Plain,
        is_tradable: true,
        is_recyclable: true,
        is_sellable: true,
        is_stackable: true,
        is_giftable: true,
        is_storable: true,
        is_of_a_guild: false,
        is_for_pets: false,
        behaviour: "default".to_owned(),
        sort: crate::furniture::Sort::Floor,
        details: String::new(),
        effect: 0,
        effect_on_women: 0,
        make: crate::furniture::Make::Plain,
    }
}

/// A copy of [`article`] 1 that belongs to somebody.
#[must_use]
pub fn item(id: i32, owner: i32) -> Item {
    Item {
        id: ItemId::new(id),
        borrower: None,
        definition: article(1).definition,
        owner: Owner {
            id: owner,
            name: format!("user-{owner}").into(),
        },
        state: "0".to_owned(),
        limited: None,
        rented_for: -1,
        allows_underpass: false,
        stage: polaris_game::furniture::Stage::default(),
        leads_to: None,
        crest: None,
        colour: None,
        video: None,
        growth: None,
        chest: None,
        scores: None,
        window: None,
    }
}

/// [`item`] as it is stored while its owner has it.
#[must_use]
pub fn stored(id: i32, owner: i32) -> StoredItem {
    StoredItem {
        id,
        article: 1,
        owner,
        owner_name: format!("user-{owner}"),
        borrower: None,
        place: Place {
            room: 0,
            x: 0,
            y: 0,
            z: 0.0,
            rotation: 0,
            wall: String::new(),
        },
        state: "0".to_owned(),
        leads_to: None,
        crest: None,
        chest: None,
        scores: None,
        setup: String::new(),
        limited: None,
        rented_until: None,
        allows_underpass: false,
    }
}

/// A bot called `bot-<id>` that belongs to somebody and has nothing to say.
#[must_use]
pub fn bot(id: i32, owner: i32) -> Bot {
    Bot {
        id: BotId::new(id),
        name: format!("bot-{id}"),
        motto: String::new(),
        figure: "hd-180-1".to_owned(),
        gender: Gender::Male,
        owner: Owner {
            id: owner,
            name: format!("user-{owner}").into(),
        },
        trade: Trade::None,
        dance: 0,
        effect: 0,
        bubble: 31,
        roams: false,
        patter: Patter::default(),
    }
}

/// A pet called `pet<id>` that belongs to somebody, is content and can do nothing.
#[must_use]
pub fn pet(id: i32, owner: i32) -> Pet {
    Pet {
        id: PetId::new(id),
        name: format!("pet{id}"),
        owner: Owner {
            id: owner,
            name: format!("user-{owner}").into(),
        },
        species: Species::default().into(),
        breed: 1,
        colour: "FFFFFF".to_owned(),
        looks: Looks::Plain,
        needs: Needs::default(),
        experience: 0,
        respect: 0,
        born: 0,
    }
}
