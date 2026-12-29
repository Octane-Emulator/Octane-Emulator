/// How far a call for help is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Condition {
    /// It has been seen to.
    Closed,
    /// Nobody has taken it yet.
    #[default]
    Open,
    /// Somebody is at it.
    Picked,
}

impl Condition {
    /// Its number.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Closed => 0,
            Self::Open => 1,
            Self::Picked => 2,
        }
    }

    /// The condition of this number. Whatever else there is, is closed.
    #[must_use]
    pub const fn numbered(number: i32) -> Self {
        match number {
            1 => Self::Open,
            2 => Self::Picked,
            _ => Self::Closed,
        }
    }
}

/// What kind of call for help it is, by the number it has everywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Kind(pub i32);

impl Kind {
    /// About somebody.
    pub const NORMAL: Self = Self(1);
    /// The hotel itself has noticed something.
    pub const AUTOMATIC: Self = Self(3);
    /// About a guide, or by one.
    pub const GUIDES: Self = Self(5);
    /// About what somebody writes to a friend.
    pub const LETTERS: Self = Self(6);
    /// About a room.
    pub const ROOM: Self = Self(7);
    /// Guardians could not decide.
    pub const GUARDIANS: Self = Self(9);
    /// About what is written in a forum.
    pub const FORUM: Self = Self(11);
    /// About a photo.
    pub const PHOTO: Self = Self(14);
}

/// Where an appeal stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Appeal {
    /// There is none.
    #[default]
    None,
    /// Nobody has answered it yet.
    Waiting,
    /// Something was done after all.
    Heeded,
    /// It stays as it was.
    Dismissed,
}

impl Appeal {
    /// The one with this number in the database.
    #[must_use]
    pub const fn numbered(number: i32) -> Self {
        match number {
            1 => Self::Waiting,
            2 => Self::Heeded,
            3 => Self::Dismissed,
            _ => Self::None,
        }
    }

    /// Its number there.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::None => 0,
            Self::Waiting => 1,
            Self::Heeded => 2,
            Self::Dismissed => 3,
        }
    }
}

/// A call for help.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ticket {
    /// Its number, or 0 when it could not be written down.
    pub id: i32,
    /// How far it is.
    pub condition: Condition,
    /// What kind of call it is.
    pub kind: Kind,
    /// What it is about.
    pub topic: i32,
    /// When it was made, in seconds since 1970.
    pub made: i64,
    /// How pressing it is.
    pub priority: i32,
    /// Who made it, and what they are called.
    pub sender: (i32, String),
    /// Whom it is about.
    pub reported: (i32, String),
    /// Who is at it. Of one nobody has had yet the number is -1.
    pub moderator: (i32, String),
    /// Which room it is about, or 0.
    pub room: i32,
    /// What whoever made it has to say.
    pub text: String,
    /// The lines of chat they have picked: who said what. Nothing is known of them once the hotel
    /// has been closed.
    pub picked: Vec<(i32, String)>,
    /// The forum of which group it is about, or -1.
    pub guild: i32,
    /// Which thread, or -1.
    pub thread: i32,
    /// Which post, or -1.
    pub post: i32,
    /// Which photo, or -1.
    pub photo: i32,
    /// When it was closed, or 0.
    pub closed: i64,
    /// Whether something was done about it.
    pub is_acted_on: bool,
    /// Whether whoever made it has appealed against what came of it.
    pub appeal: Appeal,
    /// When there was an answer to that, or 0.
    pub appeal_closed: i64,
}

impl Ticket {
    /// A new one, that nobody has taken yet.
    #[must_use]
    pub fn new(kind: Kind, sender: (i32, String), reported: (i32, String), now: i64) -> Self {
        Self {
            kind,
            sender,
            reported,
            made: now,
            topic: 1,
            moderator: (-1, String::new()),
            guild: -1,
            thread: -1,
            post: -1,
            photo: -1,
            ..Self::default()
        }
    }

    /// Whether somebody is at it.
    #[must_use]
    pub const fn is_with(&self, moderator: i32) -> bool {
        self.moderator.0 == moderator
    }

    /// How long ago it was made, in milliseconds, as far as the client can count.
    #[must_use]
    pub fn age(&self, now: i64) -> i32 {
        let age = now.saturating_sub(self.made).max(0).saturating_mul(1000);
        i32::try_from(age).unwrap_or(i32::MAX)
    }

    /// Whether it is back with the moderators, as whoever made it has appealed.
    #[must_use]
    pub const fn is_appealed(&self) -> bool {
        matches!(self.appeal, Appeal::Waiting)
    }

    /// Closes it, which answers an appeal.
    pub const fn close(&mut self, is_acted_on: bool, now: i64) {
        self.condition = Condition::Closed;
        self.closed = now;
        self.is_acted_on = is_acted_on;
        if self.is_appealed() {
            self.appeal = if is_acted_on {
                Appeal::Heeded
            } else {
                Appeal::Dismissed
            };
            self.appeal_closed = now;
        }
    }

    /// Whoever made it appeals: it is open again, and nobody's.
    pub fn reopen(&mut self) {
        self.appeal = Appeal::Waiting;
        self.appeal_closed = 0;
        self.condition = Condition::Open;
        self.moderator = (-1, String::new());
    }
}

#[cfg(test)]
mod tests {
    use super::{Appeal, Condition, Kind, Ticket};

    #[test]
    fn closing_a_ticket_answers_an_appeal_and_nothing_else() {
        let mut ticket = Ticket::default();
        ticket.close(false, 5);
        assert_eq!((ticket.appeal, ticket.appeal_closed), (Appeal::None, 0));
        for (is_acted_on, right) in [(true, Appeal::Heeded), (false, Appeal::Dismissed)] {
            ticket.reopen();
            assert_eq!(ticket.condition, Condition::Open);
            assert_eq!(ticket.moderator.0, -1);
            ticket.close(is_acted_on, 9);
            assert_eq!((ticket.appeal, ticket.appeal_closed), (right, 9));
            assert_eq!(Appeal::numbered(right.number()), right);
        }
    }

    #[test]
    fn a_ticket_is_never_older_than_the_client_can_count() {
        let ticket = Ticket::new(
            Kind::NORMAL,
            (1, String::new()),
            (2, String::new()),
            1_000_000,
        );
        assert_eq!(ticket.age(1_000_005), 5000);
        assert_eq!(ticket.age(999_999), 0);
        assert_eq!(ticket.age(9_000_000), i32::MAX);
    }

    #[test]
    fn what_is_neither_open_nor_picked_is_closed() {
        for condition in [Condition::Closed, Condition::Open, Condition::Picked] {
            assert_eq!(Condition::numbered(condition.number()), condition);
        }
        assert_eq!(Condition::numbered(7), Condition::Closed);
    }
}
