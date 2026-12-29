//! What a room shows of the people in it.
//!
//! These are the user's own things, read from the database before they enter. The room passes them on
//! to the other clients and decides nothing by them, except that one user is in it only once.

/// A user, as the others in the room see them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// The user's id in the database.
    pub id: i32,
    /// Their name.
    pub name: String,
    /// Their motto.
    pub motto: String,
    /// What they wear, as a figure string.
    pub figure: String,
    /// Which set of clothes the figure is drawn from.
    pub gender: Gender,
    /// What their profile picture is dressed up with.
    pub backdrop: Backdrop,
    /// How they stand in it.
    pub pose: Pose,
    /// What their name is dressed up with.
    pub name_style: NameStyle,
    /// The group they show with their name.
    pub favourite_group: Option<Group>,
    /// Their place in the group the room belongs to.
    pub group_role: GroupRole,
    /// The numbers of all the groups they are in.
    pub groups: Vec<i32>,
    /// Their achievement score.
    pub achievement_score: i32,
    /// Their place on the leaderboard of badges, if they are on it.
    pub badge_rank: Option<i32>,
    /// The tags they have.
    pub tags: Vec<String>,
}

/// Which set of clothes a figure is drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gender {
    /// `M`.
    Male,
    /// `F`.
    Female,
}

impl Gender {
    /// The letter it goes by.
    #[must_use]
    pub const fn letter(self) -> &'static str {
        match self {
            Self::Male => "M",
            Self::Female => "F",
        }
    }
}

/// What a profile picture is dressed up with, each by its number; zero is nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Backdrop {
    /// Behind the avatar.
    pub background: i32,
    /// Under its feet.
    pub stand: i32,
    /// In front of it.
    pub overlay: i32,
    /// Behind the whole card.
    pub card: i32,
    /// Around it.
    pub border: i32,
}

/// How an avatar stands in its profile picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pose {
    /// Which way it faces, as a rotation.
    pub direction: i32,
    /// How far right of the middle, in pixels.
    pub offset_x: i32,
    /// How far below its usual place, in pixels.
    pub offset_y: i32,
}

impl Default for Pose {
    fn default() -> Self {
        Self {
            direction: 2,
            offset_x: 0,
            offset_y: 0,
        }
    }
}

/// What is different about somebody. The rest stays as it is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Introduction {
    /// What they are called.
    pub name: Option<String>,
    /// What they say about themselves.
    pub motto: Option<String>,
    /// What they look like.
    pub figure: Option<String>,
    /// Whether that is only put on over what they look like of their own, which is to come back.
    pub is_costume: bool,
    /// As which of the two they are drawn.
    pub gender: Option<Gender>,
    /// What their name is dressed up with.
    pub name_style: Option<NameStyle>,
    /// What is behind them on their picture, and how they stand there.
    pub picture: Option<(Backdrop, Pose)>,
    /// How many points they have for what they have achieved. By itself nobody is told of that.
    pub achievement_score: Option<i32>,
}

/// What a name is dressed up with. Empty texts are nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameStyle {
    /// The icon beside the name.
    pub icon: String,
    /// The text before it.
    pub prefix: String,
    /// The colours of that text.
    pub prefix_colour: String,
    /// The icon beside that text.
    pub prefix_icon: String,
    /// How that text moves.
    pub prefix_effect: String,
    /// The font of that text.
    pub prefix_font: String,
    /// In which order the three are shown, such as `icon-prefix-name`.
    pub order: String,
}

impl Default for NameStyle {
    fn default() -> Self {
        Self {
            icon: String::new(),
            prefix: String::new(),
            prefix_colour: String::new(),
            prefix_icon: String::new(),
            prefix_effect: String::new(),
            prefix_font: String::new(),
            order: "icon-prefix-name".to_owned(),
        }
    }
}

/// A group, as shown with a user.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Group {
    /// The group's id.
    pub id: i32,
    /// Its name; empty for a group that has been deleted since.
    pub name: String,
    /// The code of its badge.
    pub badge: String,
    /// Who may join it, by the client's number for that.
    pub state: i32,
}

/// Somebody's place in the group a room belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GroupRole {
    /// Not a member, or not a group's room.
    #[default]
    None,
    /// An administrator.
    Admin,
    /// The owner.
    Owner,
    /// A member.
    Member,
}
