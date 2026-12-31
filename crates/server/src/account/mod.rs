//! The people of the hotel: their accounts, what their rank lets them do, and what their client is
//! told of themselves.

pub mod packet;

mod rank;
mod ranks;
pub(crate) mod table;

use octane_game::room::profile::{Backdrop, Gender, Group, GroupRole, NameStyle, Pose};
use octane_game::{Keys, Profile, Rights};

use crate::achievement::Progress;
use crate::badge::Badge;
use crate::chat::ChatRecord;
use crate::club::Membership;
use crate::effect::Owned;
use crate::friend::FriendList;
use crate::habbicon::Album;
use crate::lending::Allotment;
use crate::moderation::records::Sanction;
use crate::navigator::Personal;
use crate::newcomer::Tour;
use crate::permission::Own;
use crate::profile::{Flourish, Setting};
use crate::purse::Purse;
use crate::quest::Pursuits;
use crate::talent::Standing;
use crate::task::Efforts;
use crate::track::Journeys;
pub use rank::{Allowance, Grant, Rank};
pub use ranks::{RankChange, Ranks};

/// Whoever holds this may go through the gates of every group.
const OPENS_GUILD_GATES: &str = "acc_guildgate";

/// An account, as it is when its user comes in.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a switch of its own in the database"
)]
pub struct Account {
    /// Which user.
    pub id: i32,
    /// Their name.
    pub name: String,
    /// Their motto.
    pub motto: String,
    /// The tags they have.
    pub tags: Vec<String>,
    /// What they look like, as a figure string.
    pub figure: String,
    /// Which of the two the figure is drawn as.
    pub gender: Gender,
    /// What they may do: what their rank says, with what they have of their own over it.
    pub rank: Rank,
    /// What they may do or not whatever their rank says, by the names of the permissions.
    pub own: Vec<Own>,
    /// The room they call home, or 0.
    pub home_room: i32,
    /// The rooms they like to come back to.
    pub favourites: Vec<i32>,
    /// The clothing they have that is sold.
    pub clothing: Vec<i32>,
    /// The parts of a figure they may wear for the collectibles they have.
    pub collected_parts: Vec<i32>,
    /// The recipes they have found out.
    pub recipes: Vec<i32>,
    /// The effects they have.
    pub effects: Vec<Owned>,
    /// The badges they have.
    pub badges: Vec<Badge>,
    /// The habbicons they had when they came in, if that could be read.
    pub icons: Option<Box<Album>>,
    /// How far they are with the tour a new user gets.
    pub tour: Tour,
    /// Whether they are here for the first time.
    pub is_new: bool,
    /// What is behind them on their profile and info stand.
    pub backdrop: Backdrop,
    /// What else is around them on their profile.
    pub flourish: Flourish,
    /// How they stand on their profile picture.
    pub pose: Pose,
    /// How their name is written.
    pub name_style: NameStyle,
    /// Their place among everybody by how many badges they have, as it was when they last went into a room.
    pub badge_rank: Option<i32>,
    /// The group they show.
    pub favourite_group: Option<Group>,
    /// The groups they are in, by their numbers.
    pub guilds: Vec<i32>,
    /// How many groups they have been asked to join.
    pub invitations: i32,
    /// Their money.
    pub purse: Purse,
    /// Their achievement points.
    pub achievement_score: i32,
    /// How far they are with everything there is to achieve.
    pub progress: Progress,
    /// What they have become by that.
    pub talents: Standing,
    /// How far they are with quests.
    pub quests: Pursuits,
    /// How far they are with the tasks of the day.
    pub efforts: Efforts,
    /// How far they are on reward tracks.
    pub journeys: Journeys,
    /// Their respects.
    pub respect: Respect,
    /// When they first came to the hotel, in seconds since 1970.
    pub joined: i64,
    /// When they were last here before now, in seconds since 1970, or 0 when they never were.
    pub last_here: i64,
    /// How they stand with the club.
    pub club: Membership,
    /// How they stand with the builders' club.
    pub builders: Membership,
    /// How much they may have on loan from it more than others.
    pub allotment: Allotment,
    /// Which space in a room they rent, by its number as a piece of furniture, and until when, in seconds since 1970.
    pub space: (i32, i64),
    /// How many of its gifts they have taken.
    pub club_gifts: i32,
    /// Whether they may change their name.
    pub may_change_name: bool,
    /// Whether they have been let trade at all.
    pub may_trade: bool,
    /// Whether they have earned the right to trade, where a hotel asks that.
    pub has_earned_trading: bool,
    /// Whether they have locked their account against being emptied.
    pub is_safety_locked: bool,
    /// What was done to them, the oldest first. It is seen to when they come in.
    pub sanctions: Vec<Sanction>,
    /// Where the window with the calls for help is, for those who have one: how far from the left and
    /// the top, and how wide and high.
    pub tool_window: [i32; 4],
    /// How they like their client.
    pub preferences: Preferences,
    /// How they have their navigator.
    pub navigator: Personal,
    /// How they take part in chat.
    pub chat: ChatRecord,
    /// Who their friends are.
    pub friends: FriendList,
}

/// Respects given and received.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Respect {
    /// How many others have given them.
    pub received: i32,
    /// How many they have left to give to people today.
    pub for_people: i32,
    /// How many they have left to give to pets today.
    pub for_pets: i32,
    /// How often they may still fill that up.
    pub replenishes_left: i32,
}

/// How somebody likes their client.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a switch of its own in the database"
)]
pub struct Preferences {
    /// How loud things are, in percent.
    pub volumes: Volumes,
    /// What others may see of them and do with them.
    pub privacy: Privacy,
    /// Whether chat is drawn the old way.
    pub old_chat: bool,
    /// Whether the room stays put when they walk.
    pub still_camera: bool,
    /// Which windows are open; the client's own bits.
    pub ui_flags: i32,
    /// Which chat bubble they use.
    pub chat_bubble: i32,
    /// Whether whispers from wired furniture are off.
    pub no_wired_whispers: bool,
    /// How chat moves: freely or in lines.
    pub chat_mode: i32,
    /// How wide chat bubbles are.
    pub chat_width: i32,
    /// How fast chat scrolls.
    pub chat_speed: i32,
    /// How large its text is, from 0 up to 4. The client keeps its own until they choose.
    pub chat_text_size: Option<i32>,
    /// How they hear of friends coming online.
    pub online_notices: i32,
    /// How they left the wired menu; the client's own text.
    pub wired_menu: String,
    /// Whether they try rooms out as anybody would find them who comes in, and build nothing. That stands in the text as well,
    /// but nobody begins to because they did when they were last here: they would not know why nothing is theirs.
    pub tries_rooms: bool,
    /// Whether they do not want to be told what the hotel tells everybody.
    pub blocks_alerts: bool,
    /// Whether they want to hear nothing of what bots say.
    pub ignores_bots: bool,
    /// Whether they want to hear nothing of what pets say.
    pub ignores_pets: bool,
    /// Whether they are not told when somebody names them in what is said.
    pub shuns_mentions: bool,
    /// Whether they are not told when that names many at once.
    pub shuns_crowds: bool,
}

/// How somebody likes the creator tools, as their client says it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a switch of its own in the menu"
)]
pub struct Menu {
    /// Whether there is a button for them.
    pub has_button: bool,
    /// Whether there is one to look into furniture.
    pub inspects: bool,
    /// Whether they try rooms out as anybody would find them.
    pub tries_rooms: bool,
    /// Whether whispers from wired furniture are off.
    pub mutes_whispers: bool,
    /// Whether they are told of everything that comes up.
    pub shows_all: bool,
    /// What their client calls the way boxes look.
    pub style: String,
}

impl Menu {
    /// How long the name of a style may be.
    const LONGEST_STYLE: usize = 24;

    /// The same with a style that is a name and nothing else.
    #[must_use]
    pub fn in_style(self, style: &str) -> Self {
        let style = style
            .chars()
            .filter(|letter| letter.is_ascii_alphanumeric() || *letter == '_');
        Self {
            style: style.take(Self::LONGEST_STYLE).collect(),
            ..self
        }
    }

    /// The text the client gets back, in which the whispers have no part.
    #[must_use]
    pub fn text(&self) -> String {
        let [button, inspects, tries, all] = [
            self.has_button,
            self.inspects,
            self.tries_rooms,
            self.shows_all,
        ]
        .map(i32::from);
        format!("{button},{inspects},{tries},{all},{}", self.style)
    }
}

/// How loud things are, in percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Volumes {
    /// The client's own sounds.
    pub system: i32,
    /// Furniture.
    pub furniture: i32,
    /// Music.
    pub music: i32,
    /// The soundboard.
    pub soundboard: i32,
    /// Sounds from wired furniture.
    pub wired: i32,
}

/// What others may not see of somebody or do with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "they are that many switches in the client's window"
)]
pub struct Privacy {
    /// Nobody sees that they are online.
    pub hides_online: bool,
    /// Nobody may follow them to a room.
    pub blocks_following: bool,
    /// Nobody may ask to be their friend.
    pub blocks_friend_requests: bool,
    /// Nobody may ask them to a room.
    pub blocks_room_invites: bool,
    /// Others see only the outline of their profile.
    pub hides_profile: bool,
}

/// Whoever holds this moves furniture wherever they are, even while they try a room out.
const MOVES_ANYTHING: &str = "acc_moverotate";

impl Account {
    /// Whether they build nothing for now, as they only try rooms out.
    #[must_use]
    pub fn builds_nothing(&self) -> bool {
        self.preferences.tries_rooms && !self.rank.holds(MOVES_ANYTHING)
    }

    /// They may trade from now on, or not.
    pub fn let_trade(&mut self, is_allowed: bool) {
        self.may_trade = is_allowed;
        if let Some(pocket) = self.purse.shown_in() {
            pocket.let_trade(is_allowed);
        }
    }

    /// Whether they are in the club at this moment.
    #[must_use]
    pub const fn is_in_club(&self, now: i64) -> bool {
        self.club.runs(now)
    }

    /// What their client is told they may do in a room where they may do this much.
    #[must_use]
    pub fn shown_rights(&self, rights: Rights) -> Rights {
        if self.preferences.tries_rooms {
            Rights::None
        } else {
            rights
        }
    }

    /// What opens for them in a room, besides what is for everybody or for their groups. The owner may have given
    /// them rights in it.
    #[must_use]
    pub fn keys(&self, has_rights: bool, now: i64) -> Keys {
        Keys {
            is_in_club: self.is_in_club(now),
            opens_guild_gates: self.rank.holds(OPENS_GUILD_GATES),
            moves_furniture: self.rank.holds("acc_moverotate"),
            owns_any_room: self.rank.holds("acc_anyroomowner"),
            has_rights,
            rank: self.rank.id,
        }
    }

    /// For how many whole days they have had their account at some time.
    #[must_use]
    pub fn days(&self, now: i64) -> i32 {
        const SECONDS_IN_A_DAY: i64 = 86_400;
        let days = now.saturating_sub(self.joined).div_euclid(SECONDS_IN_A_DAY);
        i32::try_from(days).unwrap_or(i32::MAX)
    }

    /// Everything they have picked for their picture.
    #[must_use]
    pub const fn setting(&self) -> Setting {
        Setting {
            backdrop: self.backdrop,
            flourish: self.flourish,
            pose: self.pose,
        }
    }

    /// The number of the group they show, or 0.
    #[must_use]
    pub fn shown_guild(&self) -> i32 {
        self.favourite_group.as_ref().map_or(0, |group| group.id)
    }

    /// They are in this group from now on.
    pub fn enters_guild(&mut self, guild: i32) {
        if !self.guilds.contains(&guild) {
            self.guilds.push(guild);
        }
    }

    /// What the others in a room see of them, given what they are to the room's group.
    #[must_use]
    pub fn profile(&self, group_role: GroupRole) -> Profile {
        Profile {
            id: self.id,
            name: self.name.clone(),
            motto: self.motto.clone(),
            figure: self.figure.clone(),
            gender: self.gender,
            backdrop: self.backdrop,
            pose: self.pose,
            name_style: self.name_style.clone(),
            favourite_group: self.favourite_group.clone(),
            group_role,
            groups: self.guilds.clone(),
            achievement_score: self.achievement_score,
            badge_rank: self.badge_rank,
            tags: self.tags.clone(),
        }
    }
}

/// Why somebody is not let in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ban {
    /// Which user it is on, or `None` when it is on their address or machine.
    pub user: Option<i32>,
    /// What they are told.
    pub reason: String,
    /// When it ends, in seconds since 1970.
    pub until: i64,
}
