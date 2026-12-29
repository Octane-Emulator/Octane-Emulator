//! A room as it stands in the database.

use polaris_game::IdleChoice;

use crate::soundboard::Pressers;
use crate::wired::Masks;

/// Who a room is open to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Everybody.
    Open,
    /// Whoever is let in when they ring.
    Doorbell,
    /// Whoever knows the password.
    Password,
    /// Nobody who does not already have a right to it, and it is not listed.
    Invisible,
    /// The owner's friends.
    Friends,
}

impl Access {
    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Open => 0,
            Self::Doorbell => 1,
            Self::Password => 2,
            Self::Invisible => 3,
            Self::Friends => 7,
        }
    }

    /// Reads the number the client knows it by.
    #[must_use]
    pub const fn from_number(number: i32) -> Option<Self> {
        Some(match number {
            0 => Self::Open,
            1 => Self::Doorbell,
            2 => Self::Password,
            3 => Self::Invisible,
            7 => Self::Friends,
            _ => return None,
        })
    }

    /// What the database calls it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Doorbell => "locked",
            Self::Password => "password",
            Self::Invisible => "invisible",
            Self::Friends => "friends_only",
        }
    }

    /// Reads what the database calls it.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "open" => Self::Open,
            "locked" => Self::Doorbell,
            "password" => Self::Password,
            "invisible" => Self::Invisible,
            "friends_only" => Self::Friends,
            _ => return None,
        })
    }
}

/// The floor plan of a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    /// What it is called.
    pub name: String,
    /// Where the door is, across.
    pub door_x: i32,
    /// Where the door is, down.
    pub door_y: i32,
    /// Which way somebody faces who comes in.
    pub door_direction: i32,
    /// The squares.
    pub squares: String,
}

/// What a room is advertised with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Promotion {
    /// What it is called.
    pub title: String,
    /// What is said of it.
    pub text: String,
    /// Since when, in seconds since 1970.
    pub since: i64,
    /// Until when, likewise.
    pub until: i64,
    /// What it is listed under.
    pub category: i32,
}

/// The papers on the walls, the floor and outside the window, as the client numbers them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Papers {
    /// On the walls.
    pub wall: String,
    /// On the floor.
    pub floor: String,
    /// Outside the window.
    pub landscape: String,
}

impl RoomRecord {
    /// Sets the room as this one is, but for what has its own way of changing and may have done so since: how many like it,
    /// its papers, its poll, who may press pads in it, what holds for its wired boxes, whether they are hidden, and whether
    /// there are videos.
    pub(crate) fn revise(&mut self, revised: &Self) {
        let (score, papers) = (self.score, self.papers.clone());
        let (poll, soundboard) = (self.poll, self.soundboard);
        let (wired, timezone) = (self.wired, std::mem::take(&mut self.timezone));
        let switches = (self.shows_videos, self.hides_wired);
        self.clone_from(revised);
        (self.score, self.papers) = (score, papers);
        (self.poll, self.soundboard) = (poll, soundboard);
        (self.wired, self.timezone) = (wired, timezone);
        (self.shows_videos, self.hides_wired) = switches;
    }
}

impl Papers {
    /// The one where there is none.
    pub const NONE: &'static str = "0.0";

    /// What is on this.
    #[must_use]
    pub fn on(&self, surface: Surface) -> &str {
        match surface {
            Surface::Wall => &self.wall,
            Surface::Floor => &self.floor,
            Surface::Landscape => &self.landscape,
        }
    }

    /// Puts something else on it.
    pub fn put(&mut self, surface: Surface, paper: String) {
        *match surface {
            Surface::Wall => &mut self.wall,
            Surface::Floor => &mut self.floor,
            Surface::Landscape => &mut self.landscape,
        } = paper;
    }
}

/// What a paper goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// The walls.
    Wall,
    /// The floor.
    Floor,
    /// Outside the window.
    Landscape,
}

impl Surface {
    /// What the paper of this name goes on, if it is a paper. Furniture and clients have the same names for them.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        Some(match name {
            "wallpaper" => Self::Wall,
            "floor" => Self::Floor,
            "landscape" => Self::Landscape,
            _ => return None,
        })
    }

    /// What its paper is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Wall => "wallpaper",
            Self::Floor => "floor",
            Self::Landscape => "landscape",
        }
    }
}

/// How chat works in a room; the numbers are the client's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Chat {
    /// Freely or in lines.
    pub mode: i32,
    /// How wide the bubbles are.
    pub weight: i32,
    /// How fast they scroll.
    pub speed: i32,
    /// How far somebody is heard.
    pub distance: i32,
    /// How strictly a flood is stopped.
    pub protection: i32,
}

/// Who may do what to whom in a room; the numbers are the client's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Moderation {
    /// Who may mute.
    pub mute: i32,
    /// Who may show somebody out.
    pub kick: i32,
    /// Who may ban.
    pub ban: i32,
}

impl Moderation {
    /// The client's number for whoever is there.
    pub const EVERYBODY: i32 = 2;
}

/// What the owner of a room chose about people who do nothing. A time stays known while it is switched
/// off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Idling {
    /// Whether they fall asleep after a time of the room's own.
    pub sleeps: bool,
    /// After how many seconds.
    pub sleeps_after: i32,
    /// Whether they are sent out after a time of the room's own.
    pub leaves: bool,
    /// After how many seconds.
    pub leaves_after: i32,
}

impl Idling {
    /// What of it is switched on.
    #[must_use]
    pub fn choice(self) -> IdleChoice {
        let seconds = |seconds: i32| u32::try_from(seconds).unwrap_or(0);
        IdleChoice {
            sleep_after_seconds: self.sleeps.then(|| seconds(self.sleeps_after)),
            leave_after_seconds: self.leaves.then(|| seconds(self.leaves_after)),
        }
    }
}

/// The group a room belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomGroup {
    /// Which group.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// The code of its badge.
    pub badge: String,
    /// Whether its members may decorate the room.
    pub members_decorate: bool,
}

/// A room as it stands in the database.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "they are that many switches in the room settings"
)]
pub struct RoomRecord {
    /// Which room.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// What its owner says of it.
    pub description: String,
    /// Whose it is.
    pub owner_id: i32,
    /// What they are called.
    pub owner_name: String,
    /// Whom it is open to.
    pub access: Access,
    /// The password, where it takes one.
    pub password: String,
    /// How many people fit in.
    pub max_users: i32,
    /// Which category it is listed under.
    pub category: i32,
    /// How many have liked it.
    pub score: i32,
    /// What it can be found by.
    pub tags: Vec<String>,
    /// Whether it is the hotel's own.
    pub is_public: bool,
    /// Whether staff have picked it.
    pub is_staff_pick: bool,
    /// Whether others may bring pets.
    pub allows_pets: bool,
    /// Whether the pets of others may eat what there is in it.
    pub feeds_pets: bool,
    /// Whether no pet in it says anything.
    pub silences_pets: bool,
    /// Who may trade in it.
    pub trade_mode: i32,
    /// The group it belongs to.
    pub group: Option<RoomGroup>,
    /// Its floor plan.
    pub model: Model,
    /// Its papers.
    pub papers: Papers,
    /// The poll that whoever comes in is asked, or 0.
    pub poll: i32,
    /// Who may press pads of the soundboard in it.
    pub soundboard: Pressers,
    /// Whether people watch videos together in it.
    pub shows_videos: bool,
    /// Whether whoever comes in does not see its wired boxes.
    pub hides_wired: bool,
    /// What it is advertised with, if it ever was.
    pub promotion: Option<Promotion>,
    /// Whether the walls are not drawn.
    pub hides_walls: bool,
    /// How thick the walls are, from -2 to 1.
    pub wall_thickness: i32,
    /// How thick the floor is, from -2 to 1.
    pub floor_thickness: i32,
    /// How high the walls are, or -1 for as high as the floor makes them.
    pub wall_height: i32,
    /// How chat works.
    pub chat: Chat,
    /// Who may do what to whom.
    pub moderation: Moderation,
    /// Whether people walk through each other.
    pub allows_walkthrough: bool,
    /// Whether they walk diagonally.
    pub allows_diagonals: bool,
    /// How many cycles its rollers rest between two turns, or `-1` for them to stand still.
    pub roller_speed: i32,
    /// Whether they walk under whatever is high enough.
    pub allows_underpass: bool,
    /// Whether stepping onto the door leaves.
    pub leaves_by_door: bool,
    /// How long its people may do nothing.
    pub idling: Idling,
    /// Whether it is hidden for what is in it on loan from a builders' club.
    pub is_locked_for_loans: bool,
    /// By which clocks its wired boxes go, by the name of the place, or nothing for the hotel's.
    pub timezone: String,
    /// Whom its owner lets at its wired boxes, if they have said so.
    pub wired: Option<Masks>,
}

#[cfg(test)]
mod tests {
    use super::Surface;
    use crate::sample;

    #[test]
    fn a_room_that_is_set_keeps_the_papers_put_up_meanwhile() {
        let mut room = sample::room(1);
        let mut revised = room.clone();
        revised.name = "another".to_owned();
        room.papers.put(Surface::Wall, "101".to_owned());
        room.score = 3;
        room.revise(&revised);
        assert_eq!((room.name.as_str(), room.score), ("another", 3));
        assert_eq!(room.papers.on(Surface::Wall), "101");
    }
}
