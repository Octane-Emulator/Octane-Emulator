//! Friends: who is one, who would like to be, and where they are.
//!
//! What happens to a friendship is written down in one order for everybody, as each is about two.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use polaris_game::Goal;
use polaris_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Message, Moment};
use crate::chat::shorten;
use crate::command::packet::forward;
use crate::friend::packet::{self, Limits, Lost, News, Shown};
use crate::friend::{
    Accepted, Acceptor, Allowances, Approach, Asker, Friend, FriendList, Heading, Obstacle, Person,
    Prospect, Room, STAFF, Whom, approach, befriend,
};
use crate::navigator::trim;
use crate::session::FriendRequest;
use crate::store::StoreError;

/// Friendships, as a key at the desk.
pub(super) const FRIENDSHIPS: u64 = u64::MAX - 1;
/// Whoever holds this may follow anybody who is a friend.
const FOLLOWS_ANYBODY: &str = "acc_can_stalk";
/// Whoever holds this may follow anybody who is not.
const MODERATES: &str = "acc_supporttool";
/// How long a name may be, as the client counts.
const NAME_LENGTH: usize = 25;
/// How long somebody has to wait between two searches the hotel has no answer to yet.
const BETWEEN_SEARCHES: Duration = Duration::from_secs(3);
/// How long the hotel remembers who was found.
const REMEMBERS_FOR: Duration = Duration::from_secs(30);
/// The most a friend can be to somebody.
const LAST_RELATION: i32 = 3;

/// Who was found lately, by what was looked for, and when.
pub(super) type Searches = HashMap<String, (Instant, Arc<[Person]>)>;

impl Hotel {
    /// Somebody asks something about friends.
    pub(super) fn befriend(&mut self, id: ConnectionId, request: FriendRequest, now: Moment) {
        match request {
            FriendRequest::List => self.list_friends(id),
            FriendRequest::Refresh => {
                let everybody = |list: &FriendList| list.friends.keys().copied().collect();
                self.show_friends(id, News::Changed, everybody);
            }
            FriendRequest::Askers => self.list_askers(id),
            FriendRequest::Ask(name) => self.ask_somebody(id, &name),
            FriendRequest::Accept(users) => self.accept(id, users, now),
            FriendRequest::Decline(users) => self.decline(id, users),
            FriendRequest::DeclineAll => {
                if let Some(user) = self.user_on(id) {
                    self.desk
                        .note(FRIENDSHIPS, "that nobody is wanted", move |store| {
                            store.forget_all_requests(user)
                        });
                }
            }
            FriendRequest::Remove(users) => self.remove_friends(id, users),
            FriendRequest::Relate { friend, relation } => self.relate(id, friend, relation, now),
            FriendRequest::Follow(user) => self.go_after(id, user, now),
            FriendRequest::Search(name) => self.search_people(id, &name, now),
            FriendRequest::MeetPeople => self.find_meeting_place(id, true, now),
            FriendRequest::AddHeading(name) => self.add_heading(id, &name),
            FriendRequest::RenameHeading(heading, name) => self.rename_heading(id, heading, &name),
            FriendRequest::DropHeading(heading) => self.drop_heading(id, heading),
            FriendRequest::Move { friend, heading } => self.move_friend(id, friend, heading),
        }
    }

    /// Which user is on a connection.
    pub(super) fn user_on(&self, id: ConnectionId) -> Option<i32> {
        self.guest(id).map(|guest| guest.account.id)
    }

    /// Whether somebody is to be seen in the hotel, and whether they are in a room.
    pub(super) fn presence(&self, user: i32) -> (bool, bool) {
        if user == STAFF {
            return (true, false);
        }
        let guest = self.connections.get(&user).and_then(|&id| self.guest(id));
        guest.map_or((false, false), |guest| {
            let is_shown = !guest.account.preferences.privacy.hides_online;
            (is_shown, is_shown && guest.stay().is_some())
        })
    }

    fn shown<'a>(&self, friend: &'a Friend) -> Shown<'a> {
        let (is_in, is_in_room) = self.presence(friend.id);
        Shown {
            friend,
            is_in,
            is_in_room,
        }
    }

    /// Tells somebody about some of their friends, and which headings they have.
    fn show_friends(
        &self,
        id: ConnectionId,
        news: News,
        which: impl FnOnce(&FriendList) -> Vec<i32>,
    ) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let list = &guest.account.friends;
        let which = which(list);
        let friends: Vec<Shown<'_>> = which
            .iter()
            .filter_map(|friend| list.friends.get(friend))
            .map(|friend| self.shown(friend))
            .collect();
        self.tell(id, packet::changed(&list.headings, news, &friends));
    }

    /// Tells the friends of somebody that they have come or gone, or are somewhere else.
    pub(super) fn tell_friends(&mut self, id: ConnectionId) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let account = &guest.account;
        let friends: Vec<i32> = account.friends.friends.keys().copied().collect();
        let who = Friend::new(account);
        self.tell_these_friends(&friends, &who);
    }

    /// The same, for somebody who may no longer be here.
    pub(super) fn tell_these_friends(&mut self, friends: &[i32], who: &Friend) {
        for friend in friends {
            let Some(&id) = self.connections.get(friend) else {
                continue;
            };
            let Some(guest) = self.guest_mut(id) else {
                continue;
            };
            let Some(known) = guest.account.friends.friends.get_mut(&who.id) else {
                continue;
            };
            // Their motto stays what it was when the friend came in.
            known.name.clone_from(&who.name);
            known.figure.clone_from(&who.figure);
            known.gender = who.gender;
            self.show_friends(id, News::Changed, |_| vec![who.id]);
        }
    }

    fn list_friends(&self, id: ConnectionId) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let rank = &guest.account.rank;
        let list = &guest.account.friends;
        let care = self.house.friends;
        let limits = Room::of(list, rank).most.map(|own| Limits {
            own,
            normal: care.most.max(rank.most_friends),
            in_club: care.most_in_club.max(rank.most_friends),
        });
        self.tell(id, packet::limits(limits, &list.headings));
        let friends: Vec<Shown<'_>> = list
            .friends
            .values()
            .map(|friend| self.shown(friend))
            .collect();
        for packet in packet::friends(&friends) {
            self.tell(id, packet);
        }
    }

    fn list_askers(&self, id: ConnectionId) {
        let Some(user) = self.user_on(id) else {
            return;
        };
        self.desk.ask(
            FRIENDSHIPS,
            move |store| store.askers(user),
            move |askers| Message::AskersFound { id, askers },
        );
    }

    /// The room in the list of somebody who is in the hotel.
    fn room_of(&self, user: i32) -> Option<Room> {
        let account = &self.guest(*self.connections.get(&user)?)?.account;
        Some(Room::of(&account.friends, &account.rank))
    }

    fn allowances(&self) -> Allowances {
        Allowances::new(self.house.friends.most, self.ranks.iter())
    }

    /// Somebody would like to be a friend of whoever is called this.
    fn ask_somebody(&self, id: ConnectionId, name: &str) {
        let Some(user) = self.user_on(id) else {
            return;
        };
        let name = trim(name);
        if name.trim().is_empty() || name.encode_utf16().count() > NAME_LENGTH {
            return;
        }
        let whom = Whom::Called(name.to_owned());
        self.desk.ask(
            FRIENDSHIPS,
            move |store| store.prospect(&whom, user),
            move |them| Message::ProspectFound { id, them },
        );
    }

    /// Whoever somebody would like to be a friend of has been looked up.
    pub(super) fn prospect_found(
        &mut self,
        id: ConnectionId,
        them: Result<Option<Prospect>, StoreError>,
        now: Moment,
    ) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let asker = &guest.account;
        let mut them = match them {
            Ok(Some(them)) => them,
            Ok(None) => return self.tell(id, packet::obstacle(Obstacle::NobodyThere)),
            Err(error) => {
                tracing::error!(%error, "nobody can say whether they may be friends");
                return;
            }
        };
        let there = self.connections.get(&them.id).copied();
        if let Some(there) = there.and_then(|there| self.guest(there)) {
            them.blocks_requests = there.account.preferences.privacy.blocks_friend_requests;
            them.blocks_asker = there.account.chat.blocked.contains(&asker.id);
        }
        let mine = Room::of(&asker.friends, &asker.rank);
        let theirs = self
            .room_of(them.id)
            .unwrap_or_else(|| self.allowances().room_of(&them));
        let is_blocked = asker.chat.blocked.contains(&them.id);

        let (user, other) = (asker.id, them.id);
        match approach(asker, &them, is_blocked, mine, theirs) {
            Approach::Nothing => {}
            Approach::Refused(why) => self.tell(id, packet::obstacle(why)),
            Approach::Asked => {
                if let Some(there) = there {
                    self.tell(there, packet::asks(user, &asker.name, &asker.figure));
                }
                self.desk
                    .note(FRIENDSHIPS, "who would like a friend", move |store| {
                        store.ask_for_friendship(user, other)
                    });
                self.strive(user, Goal::RequestFriend, now);
            }
            Approach::Agreed => self.desk.ask(
                FRIENDSHIPS,
                move |store| {
                    Ok(Accepted {
                        befriended: befriend(store, other, user, now.seconds())?
                            .into_iter()
                            .collect(),
                        ..Accepted::default()
                    })
                },
                move |accepted| Message::Befriended { user, accepted },
            ),
        }
    }

    /// Somebody says yes to these.
    fn accept(&self, id: ConnectionId, askers: Vec<i32>, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let account = &guest.account;
        let user = account.id;
        let acceptor = Acceptor {
            user,
            friends: account.friends.friends.keys().copied().collect(),
            room: Room::of(&account.friends, &account.rank),
            others: askers
                .iter()
                .filter_map(|&asker| Some((asker, self.room_of(asker)?)))
                .collect(),
            allowances: self.allowances(),
        };
        self.desk.ask(
            FRIENDSHIPS,
            move |store| acceptor.accept(&askers, store, now.seconds()),
            move |accepted| Message::Befriended { user, accepted },
        );
    }

    /// Somebody has said yes to others, and it is written down.
    pub(super) fn befriended(&mut self, user: i32, accepted: Result<Accepted, StoreError>) {
        let accepted = match accepted {
            Ok(accepted) => accepted,
            Err(error) => {
                tracing::error!(%error, "nobody became a friend");
                return;
            }
        };
        for two in accepted.befriended {
            let (acceptor, asker) = (two.acceptor, two.asker);
            let both = [acceptor.id, asker.id];
            self.add_friend(acceptor.id, asker.clone());
            self.add_friend(asker.id, acceptor);
            for user in both {
                if let Some(&id) = self.connections.get(&user) {
                    self.count_friends(id);
                }
            }
        }
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let is_own = |&(_, why): &(i32, Obstacle)| why == Obstacle::OwnListFull;
        if accepted.obstacles.iter().any(is_own) {
            self.tell(id, packet::obstacle(Obstacle::OwnListFull));
        }
        if !accepted.obstacles.is_empty() {
            self.tell(id, packet::obstacles(&accepted.obstacles));
        }
        if let Some(waiting) = accepted.waiting {
            self.tell(id, packet::askers(&waiting));
        }
    }

    /// Somebody has a friend more, if they are here to have one.
    fn add_friend(&mut self, user: i32, friend: Friend) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let friend_id = friend.id;
        if let Some(guest) = self.guest_mut(id) {
            let friends = &mut guest.account.friends.friends;
            friends.entry(friend_id).or_insert(friend);
        }
        self.show_friends(id, News::Added, |_| vec![friend_id]);
    }

    /// Who would like to be a friend has been looked up.
    pub(super) fn askers_found(&self, id: ConnectionId, askers: Result<Vec<Asker>, StoreError>) {
        match askers {
            Ok(askers) => self.tell(id, packet::askers(&askers)),
            Err(error) => tracing::error!(%error, "nobody can say who would like a friend"),
        }
    }

    fn decline(&self, id: ConnectionId, users: Vec<i32>) {
        let Some(user) = self.user_on(id) else {
            return;
        };
        for asker in users.into_iter().filter(|&asker| asker > 0) {
            self.desk
                .note(FRIENDSHIPS, "who is not wanted", move |store| {
                    store.forget_requests(asker, user)
                });
        }
    }

    fn remove_friends(&mut self, id: ConnectionId, users: Vec<i32>) {
        let Some(user) = self.user_on(id) else {
            return;
        };
        let mut removed = Vec::new();
        for friend in users.into_iter().filter(|&friend| friend > 0) {
            let was_one = self
                .guest_mut(id)
                .and_then(|guest| guest.account.friends.friends.remove(&friend));
            if was_one.is_none() {
                continue;
            }
            removed.push(friend);
            self.desk
                .note(FRIENDSHIPS, "the end of a friendship", move |store| {
                    store.unfriend(user, friend)
                });
            if let Some(&there) = self.connections.get(&friend) {
                if let Some(guest) = self.guest_mut(there) {
                    guest.account.friends.friends.remove(&user);
                }
                self.tell(there, packet::removed(&[user]));
            }
        }
        if !removed.is_empty() {
            self.tell(id, packet::removed(&removed));
        }
    }

    fn relate(&mut self, id: ConnectionId, friend: i32, relation: i32, now: Moment) {
        let Some(user) = self.user_on(id) else {
            return;
        };
        if friend <= 0 || !(0..=LAST_RELATION).contains(&relation) {
            return;
        }
        let known = self
            .guest_mut(id)
            .and_then(|guest| guest.account.friends.friends.get_mut(&friend));
        let Some(known) = known else {
            return;
        };
        let is_new = relation > 0 && relation != known.relation;
        known.relation = relation;
        self.show_friends(id, News::Changed, |_| vec![friend]);
        self.desk
            .note(FRIENDSHIPS, "what a friend is", move |store| {
                store.set_relation(user, friend, relation)
            });
        if is_new {
            self.strive(user, Goal::SetRelation, now);
        }
    }

    /// Somebody wants to go where a friend is, or, if they moderate, where anybody is.
    fn go_after(&mut self, id: ConnectionId, user: i32, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let rank = &guest.account.rank;
        let is_friend = user > 0 && guest.account.friends.has(user);
        let lost = |why| self.tell(id, packet::cannot_follow(why));
        if user <= 0 || (!is_friend && !rank.holds(MODERATES)) {
            return lost(Lost::NoFriend);
        }
        let may_always = !is_friend || rank.holds(FOLLOWS_ANYBODY);
        let there = self.connections.get(&user).and_then(|&id| self.guest(id));
        let Some(there) = there else {
            return lost(Lost::Away);
        };
        let privacy = there.account.preferences.privacy;
        if privacy.hides_online && !may_always {
            return lost(Lost::Away);
        }
        if privacy.blocks_following && !may_always {
            return lost(Lost::Unwilling);
        }
        let Some(stay) = there.stay() else {
            return lost(Lost::NowhereYet);
        };
        if guest.stay().is_some_and(|here| here.room == stay.room) {
            let text = self.texts.say("stalk.failed.same.room", "");
            self.notify(id, text.replace("%user%", &there.account.name));
        } else {
            let follower = guest.account.id;
            self.tell(id, forward(stay.room));
            if is_friend {
                self.strive(follower, Goal::FollowFriend, now);
            }
        }
    }

    fn search_people(&mut self, id: ConnectionId, name: &str, now: Moment) {
        let name = name.replace(' ', "").to_lowercase();
        let name = shorten(&name, NAME_LENGTH).to_owned();
        if name.is_empty() {
            return;
        }
        self.searches
            .retain(|_, (at, _)| now.instant.saturating_duration_since(*at) <= REMEMBERS_FOR);
        if let Some((_, people)) = self.searches.get(&name) {
            self.show_found(id, &name, &Arc::clone(people));
            return;
        }
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let is_too_soon = guest
            .searched_at
            .is_some_and(|at| now.instant.saturating_duration_since(at) < BETWEEN_SEARCHES);
        if is_too_soon {
            return;
        }
        guest.searched_at = Some(now.instant);
        let user = guest.account.id;
        let most = self.house.friends.results;
        let beginning = name.clone();
        self.desk.ask(
            key(user),
            move |store| store.people_called(&beginning, most),
            move |people| Message::PeopleFound { id, name, people },
        );
    }

    /// Those whose names begin like this have been looked up.
    pub(super) fn people_found(
        &mut self,
        id: ConnectionId,
        name: String,
        people: Result<Vec<Person>, StoreError>,
        now: Moment,
    ) {
        match people {
            Ok(people) => {
                let people: Arc<[Person]> = people.into();
                self.show_found(id, &name, &people);
                self.searches.insert(name, (now.instant, people));
            }
            Err(error) => tracing::error!(%error, "nobody could be looked for"),
        }
    }

    fn show_found(&self, id: ConnectionId, name: &str, people: &[Person]) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let friends: Vec<Shown<'_>> = guest
            .account
            .friends
            .called(name)
            .map(|friend| self.shown(friend))
            .collect();
        let others: Vec<(&Person, bool)> = people
            .iter()
            .map(|person| (person, self.presence(person.id).0))
            .collect();
        self.tell(id, packet::found(&friends, &others));
    }

    fn add_heading(&mut self, id: ConnectionId, name: &str) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let list = &mut guest.account.friends;
        let Some(name) = list.heading_called(name, None) else {
            return;
        };
        if !list.has_place_for_heading() {
            return;
        }
        list.headings.push(Heading {
            id: 0,
            name: name.clone(),
        });
        let written = name.clone();
        self.desk.ask(
            FRIENDSHIPS,
            move |store| store.add_heading(user, &written),
            move |heading| Message::HeadingAdded { id, name, heading },
        );
    }

    /// A new heading has been written down, and has a number.
    pub(super) fn heading_added(
        &mut self,
        id: ConnectionId,
        name: &str,
        heading: Result<i32, StoreError>,
    ) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let headings = &mut guest.account.friends.headings;
        let new = headings.iter().position(|h| h.id == 0 && h.name == name);
        let Some(new) = new else {
            return;
        };
        match heading {
            Ok(number) => {
                if let Some(heading) = headings.get_mut(new) {
                    heading.id = number;
                }
            }
            Err(error) => {
                tracing::error!(%error, "a heading could not be written down");
                headings.remove(new);
            }
        }
        self.show_friends(id, News::Changed, |_| Vec::new());
    }

    fn rename_heading(&mut self, id: ConnectionId, heading: i32, name: &str) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let list = &mut guest.account.friends;
        let Some(name) = list.heading_called(name, Some(heading)) else {
            return;
        };
        let Some(known) = list.heading(heading).filter(|known| known.id > 0) else {
            return;
        };
        known.name.clone_from(&name);
        self.show_friends(id, News::Changed, |_| Vec::new());
        self.desk
            .note(FRIENDSHIPS, "what a heading says", move |store| {
                store.rename_heading(user, heading, &name)
            });
    }

    fn drop_heading(&mut self, id: ConnectionId, heading: i32) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let list = &mut guest.account.friends;
        if heading <= 0 || list.heading(heading).is_none() {
            return;
        }
        let moved = list.drop_heading(heading);
        self.show_friends(id, News::Changed, |_| moved);
        self.desk
            .note(FRIENDSHIPS, "the end of a heading", move |store| {
                store.drop_heading(user, heading)
            });
    }

    fn move_friend(&mut self, id: ConnectionId, friend: i32, heading: i32) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let list = &mut guest.account.friends;
        if friend <= 0 || heading < 0 || (heading > 0 && list.heading(heading).is_none()) {
            return;
        }
        let Some(known) = list.friends.get_mut(&friend) else {
            return;
        };
        known.heading = heading;
        self.show_friends(id, News::Changed, |_| vec![friend]);
        self.desk
            .note(FRIENDSHIPS, "where a friend is kept", move |store| {
                store.move_friend(user, friend, heading)
            });
    }
}
