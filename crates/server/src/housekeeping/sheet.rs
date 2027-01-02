//! The sheets the window has: tables of what there is to know of somebody, a room or the hotel.

/// A sheet that is in the database.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sheet {
    /// What somebody said in rooms.
    SaidBy,
    /// What was said in a room.
    SaidIn,
    /// Where somebody was.
    VisitsOf,
    /// Who was in a room.
    VisitsTo,
    /// Who else is at somebody's address.
    Doubles,
    /// What somebody has been called.
    Names,
    /// What was done to somebody.
    Sanctions,
    /// How often anything was done to somebody, whoever did it and with what.
    Punishments,
    /// What staff have noted about somebody.
    Notes,
    /// The rank somebody has for a while. It has no names of ranks yet.
    TemporaryRank,
    /// The tours somebody has given or been given.
    ToursOf,
    /// Where somebody is and what their mail is, with their rank behind it.
    Private,
    /// The bans there are.
    Bans,
    /// Who gives tours.
    Guides,
    /// The pictures on people's profiles, by the page.
    Pictures,
    /// How many people there were each hour, and how many bans each day.
    Statistics,
    /// The words the hotel does not want to read.
    Words,
}

impl Sheet {
    /// The one with this name, if it is in the database.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "user.chatlog" => Self::SaidBy,
            "room.chatlog" => Self::SaidIn,
            "user.visits" => Self::VisitsOf,
            "room.visits" => Self::VisitsTo,
            "user.clones" => Self::Doubles,
            "user.names" => Self::Names,
            "user.sanctions" => Self::Sanctions,
            "user.punishments" => Self::Punishments,
            "user.notes" => Self::Notes,
            "user.temp_rank" => Self::TemporaryRank,
            "user.guide_tours" => Self::ToursOf,
            "user.private" => Self::Private,
            "hotel.bans" => Self::Bans,
            "hotel.guide_tours" => Self::Guides,
            "hotel.profile_images" => Self::Pictures,
            "hotel.stats" => Self::Statistics,
            "hotel.wordfilter" => Self::Words,
            _ => return None,
        })
    }

    /// What its columns are called.
    #[must_use]
    pub const fn columns(self) -> &'static [&'static str] {
        match self {
            Self::SaidBy => &["time", "message"],
            Self::SaidIn => &["time", "user", "message"],
            Self::VisitsOf => &["enter", "room", "room_id"],
            Self::VisitsTo => &["enter", "user"],
            Self::Doubles => &["id", "user", "last_online", "ip"],
            Self::Names => &["time", "name"],
            Self::Sanctions => &[
                "level",
                "reason",
                "probation_until",
                "trade_locked_until",
                "mute_minutes",
            ],
            Self::Punishments => &["count"],
            Self::Notes => &["note_id", "note", "staff", "staff_id", "time"],
            Self::TemporaryRank => &[
                "rank",
                "rank_name",
                "previous_rank",
                "previous_rank_name",
                "expires",
                "staff",
                "reason",
            ],
            Self::ToursOf => &[
                "time",
                "role",
                "id",
                "user",
                "recommended",
                "duration",
                "messages",
                "message",
            ],
            Self::Private => &["ip_login", "ip_register", "email"],
            Self::Bans => &[
                "id", "user", "type", "reason", "expires", "staff", "time", "ip", "ban_id",
            ],
            Self::Guides => &["id", "user", "tours", "yes", "no", "time"],
            Self::Pictures => &["id", "user_id", "username", "kind", "file", "created_at"],
            Self::Statistics => &["series", "bucket", "value"],
            Self::Words => &["word", "replacement", "hide", "report", "mute", "prefix"],
        }
    }

    /// Whether it is of somebody or of a room.
    #[must_use]
    pub const fn is_of_one(self) -> bool {
        !matches!(
            self,
            Self::Bans | Self::Guides | Self::Pictures | Self::Statistics | Self::Words
        )
    }

    /// Why there is none, when there is nobody and nothing it could be of.
    #[must_use]
    pub const fn missing(self) -> &'static str {
        match self {
            Self::VisitsTo => "housekeeping.error.room_not_found",
            _ => "housekeeping.error.user_not_found",
        }
    }

    /// Whether the window is told when it cannot be read. The others are empty then.
    #[must_use]
    pub const fn fails(self) -> bool {
        matches!(
            self,
            Self::Punishments | Self::Notes | Self::ToursOf | Self::Guides
        )
    }
}
