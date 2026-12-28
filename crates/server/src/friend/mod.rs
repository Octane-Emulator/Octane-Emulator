//! Who are friends, and who would like to be.
//!
//! A friendship is two rows, one for each of the two, with what only they decide: under which heading
//! they keep the other, and what the other is to them. Whoever is in the hotel has their half of all of
//! them in their [`FriendList`]. Whether a friend is in, and in a room, is never kept: the hotel sees
//! that for itself each time it is told.

pub mod letter;
pub mod packet;
pub mod post;

pub(crate) mod post_table;
pub(crate) mod table;

use std::collections::{BTreeMap, HashMap, HashSet};

use polaris_game::room::profile::Gender;

use crate::account::{Account, Rank};
use crate::navigator::{is_same, trim};
use crate::store::{Store, StoreError};

/// Whom the client takes the staff for when they talk among themselves.
pub const STAFF: i32 = -1;
/// Whoever holds this is in the staff's talk.
pub(crate) const STAFF_CHAT: &str = "acc_staff_chat";
/// Whoever holds this may have any number of friends.
const ANY_NUMBER: &str = "acc_infinite_friends";
/// How many headings somebody can keep their friends under.
const MOST_HEADINGS: usize = 10;
/// How long the name of a heading may be, as the client counts.
const HEADING_LENGTH: usize = 25;

/// What holds for friends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own"
)]
pub struct FriendCare {
    /// How many somebody may have.
    pub most: i32,
    /// How many in the club.
    pub most_in_club: i32,
    /// How many people a search finds.
    pub results: u32,
    /// Whether words the hotel does not want to read are taken out of what friends write.
    pub filters: bool,
    /// Whether what they write is put in the log.
    pub keeps_log: bool,
    /// Whether they hear of what each other achieve.
    pub tells_achievements: bool,
    /// Whether they hear of the quests each other complete.
    pub tells_quests: bool,
}

/// A friend, as somebody has them in their list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Friend {
    /// Who.
    pub id: i32,
    /// Their name.
    pub name: String,
    /// Which of the two their figure is drawn as.
    pub gender: Gender,
    /// What they look like.
    pub figure: String,
    /// Their motto.
    pub motto: String,
    /// What they are to whoever has them in their list: a heart, a smile, a skull, or 0.
    pub relation: i32,
    /// The heading they are under, or 0.
    pub heading: i32,
}

impl Friend {
    /// Somebody who has just become one.
    #[must_use]
    pub fn new(account: &Account) -> Self {
        Self {
            id: account.id,
            name: account.name.clone(),
            gender: account.gender,
            figure: account.figure.clone(),
            motto: account.motto.clone(),
            relation: 0,
            heading: 0,
        }
    }

    fn staff() -> Self {
        Self {
            id: STAFF,
            name: "Staff Chat".to_owned(),
            gender: Gender::Male,
            figure: "ADM".to_owned(),
            motto: String::new(),
            relation: 0,
            heading: 0,
        }
    }
}

/// A heading somebody keeps friends under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// Its number, or 0 while it is being written down.
    pub id: i32,
    /// What it says.
    pub name: String,
}

/// Somebody who would like to be a friend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asker {
    /// Who.
    pub id: i32,
    /// Their name.
    pub name: String,
    /// What they look like.
    pub figure: String,
}

/// Somebody who has been found by the beginning of their name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// Who.
    pub id: i32,
    /// Their name.
    pub name: String,
    /// What they look like.
    pub figure: String,
}

/// Somebody's friends, by their numbers, and the headings they are under.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FriendList {
    /// Each of them.
    pub friends: BTreeMap<i32, Friend>,
    /// The headings, in the order they were made.
    pub headings: Vec<Heading>,
    /// How many they may have, before their rank is looked at.
    pub most: i32,
}

impl FriendList {
    /// The list of somebody of this rank. Staff have each other in it as one more.
    #[must_use]
    pub fn new(friends: Vec<Friend>, headings: Vec<Heading>, most: i32, rank: &Rank) -> Self {
        let mut friends: BTreeMap<i32, Friend> = friends
            .into_iter()
            .map(|friend| (friend.id, friend))
            .collect();
        if rank.holds(STAFF_CHAT) {
            friends.insert(STAFF, Friend::staff());
        }
        Self {
            friends,
            headings,
            most,
        }
    }

    /// Whether somebody is in it.
    #[must_use]
    pub fn has(&self, user: i32) -> bool {
        self.friends.contains_key(&user)
    }

    /// How many people are in it.
    #[must_use]
    pub fn count(&self) -> i32 {
        let staff = usize::from(self.has(STAFF));
        i32::try_from(self.friends.len().saturating_sub(staff)).unwrap_or(i32::MAX)
    }

    /// Those with this in their name.
    pub fn called<'a>(&'a self, part: &str) -> impl Iterator<Item = &'a Friend> + use<'a> {
        let part = part.to_lowercase();
        self.friends
            .values()
            .filter(move |friend| friend.name.to_lowercase().contains(&part))
    }

    /// The name for a new heading, if there may be one like it. `except` is the heading that is to be
    /// called so.
    #[must_use]
    pub fn heading_called(&self, name: &str, except: Option<i32>) -> Option<String> {
        let name = trim(name);
        let fits = (1..=HEADING_LENGTH).contains(&name.encode_utf16().count());
        let is_taken = self
            .headings
            .iter()
            .any(|heading| Some(heading.id) != except && is_same(&heading.name, name));
        (fits && !is_taken).then(|| name.to_owned())
    }

    /// Whether another heading may be made.
    #[must_use]
    pub const fn has_place_for_heading(&self) -> bool {
        self.headings.len() < MOST_HEADINGS
    }

    /// The heading with this number.
    pub fn heading(&mut self, id: i32) -> Option<&mut Heading> {
        self.headings.iter_mut().find(|heading| heading.id == id)
    }

    /// Does away with a heading. Whoever was under it is under none, and they are returned.
    pub fn drop_heading(&mut self, id: i32) -> Vec<i32> {
        self.headings.retain(|heading| heading.id != id);
        let mut moved = Vec::new();
        for friend in self.friends.values_mut().filter(|f| f.heading == id) {
            friend.heading = 0;
            moved.push(friend.id);
        }
        moved
    }
}

/// How many friends somebody has, and how many they may have. `None` is any number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    /// How many they have.
    pub has: i32,
    /// How many they may have.
    pub most: Option<i32>,
}

impl Room {
    /// That of somebody with this list and this rank.
    #[must_use]
    pub fn of(list: &FriendList, rank: &Rank) -> Self {
        Self {
            has: list.count(),
            most: (!rank.holds(ANY_NUMBER)).then_some(list.most.max(rank.most_friends)),
        }
    }

    /// Whether there is no place for another.
    #[must_use]
    pub fn is_full(self) -> bool {
        self.most.is_some_and(|most| self.has >= most)
    }
}

/// How many friends each rank may have, for those who are not in the hotel.
#[derive(Debug, Clone, Default)]
pub struct Allowances {
    /// How many somebody may have for whom nothing is written down.
    most: i32,
    /// For each rank, or `None` for any number.
    ranks: HashMap<i32, Option<i32>>,
}

impl Allowances {
    /// What these ranks may have, in a hotel with this limit.
    #[must_use]
    pub fn new<'a>(most: i32, ranks: impl IntoIterator<Item = &'a Rank>) -> Self {
        let allowed = |rank: &Rank| (!rank.holds(ANY_NUMBER)).then_some(rank.most_friends);
        Self {
            most,
            ranks: ranks
                .into_iter()
                .map(|rank| (rank.id, allowed(rank)))
                .collect(),
        }
    }

    /// The room somebody has who is not in the hotel.
    #[must_use]
    pub fn room_of(&self, them: &Prospect) -> Room {
        let own = if them.most > 0 { them.most } else { self.most };
        Room {
            has: them.friends,
            most: match self.ranks.get(&them.rank) {
                Some(Some(most)) => Some(own.max(*most)),
                Some(None) => None,
                None => Some(own),
            },
        }
    }
}

/// How somebody is looked for who may become a friend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Whom {
    /// By their number.
    User(i32),
    /// By their name.
    Called(String),
}

/// Somebody who may become a friend, as the database has them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a question of its own, and none follows from another"
)]
pub struct Prospect {
    /// Who.
    pub id: i32,
    /// Their rank.
    pub rank: i32,
    /// How many friends they have.
    pub friends: i32,
    /// How many they may have, before their rank is looked at.
    pub most: i32,
    /// Whether they want nobody to ask.
    pub blocks_requests: bool,
    /// Whether they have blocked whoever asks.
    pub blocks_asker: bool,
    /// Whether they have been asked already.
    pub is_asked: bool,
    /// Whether they have asked themselves.
    pub has_asked: bool,
}

/// Why two people do not become friends, as the client numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Obstacle {
    /// Whoever asks has as many friends as they may have.
    OwnListFull = 1,
    /// The other has.
    TheirListFull = 2,
    /// The other does not want to be asked.
    NotAccepting = 3,
    /// There is no such user.
    NobodyThere = 4,
    /// The other has blocked whoever asks.
    BlockedByThem = 7,
    /// Whoever asks has blocked the other.
    BlockedByYou = 8,
}

/// What comes of asking somebody to be a friend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Approach {
    /// Nothing, and nobody is told.
    Nothing,
    /// It cannot be.
    Refused(Obstacle),
    /// They are asked.
    Asked,
    /// They are friends, as the other had asked already.
    Agreed,
}

/// What comes of somebody asking this user to be their friend. `mine` and `theirs` is the room in the
/// lists of the two.
#[must_use]
pub fn approach(
    asker: &Account,
    them: &Prospect,
    has_blocked_them: bool,
    mine: Room,
    theirs: Room,
) -> Approach {
    if them.id == asker.id || asker.friends.has(them.id) || them.is_asked {
        return Approach::Nothing;
    }
    if has_blocked_them {
        return Approach::Refused(Obstacle::BlockedByYou);
    }
    if them.blocks_asker {
        return Approach::Refused(Obstacle::BlockedByThem);
    }
    if them.blocks_requests && !them.has_asked {
        return Approach::Refused(Obstacle::NotAccepting);
    }
    if mine.is_full() {
        return Approach::Refused(Obstacle::OwnListFull);
    }
    if theirs.is_full() {
        return Approach::Refused(Obstacle::TheirListFull);
    }
    if them.has_asked {
        Approach::Agreed
    } else {
        Approach::Asked
    }
}

/// Two who have become friends, each as the other has them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Befriended {
    /// Whoever said yes, in the list of whoever asked.
    pub acceptor: Friend,
    /// Whoever asked, in the list of whoever said yes.
    pub asker: Friend,
}

/// What came of saying yes to some of those who would like to be friends.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Accepted {
    /// Who are friends now.
    pub befriended: Vec<Befriended>,
    /// Who are not, and why.
    pub obstacles: Vec<(i32, Obstacle)>,
    /// Who still waits for an answer. Only when somebody does who was said yes to: their client no
    /// longer shows them.
    pub waiting: Option<Vec<Asker>>,
}

/// Somebody who says yes to those who would like to be friends, with what the hotel knows then.
#[derive(Debug, Clone)]
pub struct Acceptor {
    /// Who.
    pub user: i32,
    /// Who their friends are.
    pub friends: HashSet<i32>,
    /// The room in their list.
    pub room: Room,
    /// The room in the lists of the others, as far as they are in the hotel.
    pub others: HashMap<i32, Room>,
    /// What everybody else may have.
    pub allowances: Allowances,
}

impl Acceptor {
    /// Says yes to each of these. Somebody there is no place for stays where they are, to be answered
    /// another time.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it cannot be said who still waits. When the database fails before that,
    /// what has been done until then stands.
    pub fn accept(
        mut self,
        askers: &[i32],
        store: &dyn Store,
        now: i64,
    ) -> Result<Accepted, StoreError> {
        let mut accepted = Accepted::default();
        for &asker in askers.iter().filter(|&&asker| asker > 0) {
            match self.accept_one(asker, store, now) {
                Ok(Ok(Some(befriended))) => accepted.befriended.push(befriended),
                Ok(Ok(None)) => {}
                Ok(Err(obstacle)) => {
                    let mut known = accepted.obstacles.iter_mut();
                    match known.find(|(user, _)| *user == asker) {
                        Some(known) => known.1 = obstacle,
                        None => accepted.obstacles.push((asker, obstacle)),
                    }
                }
                Err(error) => {
                    tracing::error!(%error, "somebody could not be made a friend");
                    accepted.obstacles.clear();
                    return Ok(accepted);
                }
            }
        }
        let is_full =
            |obstacle| matches!(obstacle, Obstacle::OwnListFull | Obstacle::TheirListFull);
        if accepted.obstacles.iter().any(|&(_, why)| is_full(why)) {
            accepted.waiting = Some(store.askers(self.user)?);
        }
        Ok(accepted)
    }

    fn accept_one(
        &mut self,
        asker: i32,
        store: &dyn Store,
        now: i64,
    ) -> Result<Result<Option<Befriended>, Obstacle>, StoreError> {
        if self.friends.contains(&asker) {
            store.forget_requests(asker, self.user)?;
            return Ok(Ok(None));
        }
        if self.room.is_full() {
            return Ok(Err(Obstacle::OwnListFull));
        }
        let theirs = if let Some(&room) = self.others.get(&asker) {
            room
        } else {
            let Some(them) = store.prospect(&Whom::User(asker), self.user)? else {
                store.forget_requests(asker, self.user)?;
                return Ok(Err(Obstacle::NobodyThere));
            };
            self.allowances.room_of(&them)
        };
        if theirs.is_full() {
            return Ok(Err(Obstacle::TheirListFull));
        }
        let befriended = befriend(store, asker, self.user, now)?;
        if befriended.is_some() {
            self.friends.insert(asker);
            self.room.has = self.room.has.saturating_add(1);
        }
        Ok(Ok(befriended))
    }
}

/// Makes two people friends of whom one has asked the other. `None` when they have not.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn befriend(
    store: &dyn Store,
    asker: i32,
    acceptor: i32,
    now: i64,
) -> Result<Option<Befriended>, StoreError> {
    if !store.befriend(asker, acceptor, now)? {
        return Ok(None);
    }
    let (first, second) = (
        store.friend_in(asker, acceptor)?,
        store.friend_in(acceptor, asker)?,
    );
    Ok(first
        .zip(second)
        .map(|(acceptor, asker)| Befriended { acceptor, asker }))
}

/// How many there are, as far as the client can count.
fn count(length: usize) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::{
        Allowances, Approach, FriendList, Heading, Obstacle, Prospect, Room, STAFF, approach,
    };
    use crate::account::{Grant, Rank};
    use crate::sample;

    const PLACE: Room = Room {
        has: 1,
        most: Some(2),
    };
    const FULL: Room = Room {
        has: 2,
        most: Some(2),
    };

    fn rank(id: i32, most_friends: i32, permission: &str) -> Rank {
        Rank {
            id,
            most_friends,
            permissions: [(permission.to_owned(), Grant::Held)].into(),
            ..Rank::default()
        }
    }

    #[test]
    fn a_rank_gives_more_and_never_less() {
        let list = FriendList {
            most: 5,
            ..FriendList::default()
        };
        let most = |rank: &Rank| Room::of(&list, rank).most;
        assert_eq!(most(&rank(1, 3, "")), Some(5));
        assert_eq!(most(&rank(1, 8, "")), Some(8));
        assert_eq!(most(&rank(1, 8, "acc_infinite_friends")), None);
    }

    #[test]
    fn whoever_is_away_has_the_hotels_limit_when_they_have_none() {
        let ranks = [
            rank(1, 0, ""),
            rank(2, 9, ""),
            rank(3, 0, "acc_infinite_friends"),
        ];
        let allowances = Allowances::new(6, &ranks);
        let most = |rank, most| {
            let them = Prospect {
                rank,
                most,
                ..Prospect::default()
            };
            allowances.room_of(&them).most
        };
        assert_eq!(most(1, 0), Some(6));
        assert_eq!(most(1, 4), Some(4));
        assert_eq!(most(2, 4), Some(9));
        assert_eq!(most(3, 4), None);
        assert_eq!(most(4, 4), Some(4));
    }

    #[test]
    fn the_staff_take_no_place() {
        let list = FriendList::new(Vec::new(), Vec::new(), 5, &rank(1, 0, "acc_staff_chat"));
        assert!(list.has(STAFF));
        assert_eq!(list.count(), 0);
    }

    #[test]
    fn what_stands_in_the_way_is_said_in_order() {
        let asker = sample::account(1);
        let ask = |them: Prospect, blocked, mine, theirs| {
            approach(&asker, &Prospect { id: 2, ..them }, blocked, mine, theirs)
        };
        let refused = Approach::Refused;
        let mut them = Prospect {
            blocks_asker: true,
            blocks_requests: true,
            ..Prospect::default()
        };
        assert_eq!(ask(them, true, FULL, FULL), refused(Obstacle::BlockedByYou));
        assert_eq!(
            ask(them, false, FULL, FULL),
            refused(Obstacle::BlockedByThem)
        );
        them.blocks_asker = false;
        assert_eq!(
            ask(them, false, FULL, FULL),
            refused(Obstacle::NotAccepting)
        );
        // Whoever has asked themselves takes a yes.
        them.has_asked = true;
        assert_eq!(ask(them, false, FULL, FULL), refused(Obstacle::OwnListFull));
        assert_eq!(
            ask(them, false, PLACE, FULL),
            refused(Obstacle::TheirListFull)
        );
        assert_eq!(ask(them, false, PLACE, PLACE), Approach::Agreed);
        assert_eq!(
            ask(Prospect::default(), false, PLACE, PLACE),
            Approach::Asked
        );
        them.is_asked = true;
        assert_eq!(ask(them, true, FULL, FULL), Approach::Nothing);
        let myself = Prospect {
            id: 1,
            ..Prospect::default()
        };
        assert_eq!(
            approach(&asker, &myself, false, PLACE, PLACE),
            Approach::Nothing
        );
    }

    #[test]
    fn two_headings_do_not_say_the_same() {
        let list = FriendList {
            headings: vec![Heading {
                id: 4,
                name: "Work".to_owned(),
            }],
            ..FriendList::default()
        };
        assert_eq!(list.heading_called(" WORK ", None), None);
        assert_eq!(
            list.heading_called(" WORK ", Some(4)).as_deref(),
            Some("WORK")
        );
        assert_eq!(list.heading_called("  ", None), None);
        assert_eq!(list.heading_called(&"é".repeat(26), None), None);
        assert!(list.heading_called(&"é".repeat(25), None).is_some());
    }
}
