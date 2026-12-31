//! Who may do what in a room: rights given and taken, and people shown out, banned and muted.
//!
//! What is to outlive the room is written down first, by the clerk who writes about that room, and only
//! then does anybody hear of it. So what is told is in the order it was written, and whoever asks at once
//! reads what they have been told.

use octane_game::room::packet::hotel_view;
use octane_game::{Command, Order, Rights, Tool};
use octane_net::ConnectionId;

use super::entrance::key;
use super::furniture::may_build_high;
use super::ledger::MOVABLES;
use super::rooms::{Lookup, OpenRoom};
use super::{Hotel, Message, Moment};
use crate::chat::packet::muted;
use crate::command::packet::kicked;
use crate::room::packet::{self as room_packet, Refusal};
use crate::room::regime::{AMBASSADOR, Named, Party, Sentence, Spared, UNKICKABLE, packet};
use crate::room::{GroupRank, Moderation, RoomRecord, Standing};
use crate::session::{RegimeRequest, Stay};
use crate::store::{Store, StoreError};

/// Whoever holds this may let people speak again.
const MODERATOR: &str = "acc_supporttool";

/// The end of a ban that was lifted.
const PARDONED: i64 = 0;

/// A list of people that goes with a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Roll {
    /// Who has been given rights in it.
    Rights,
    /// Who is banned from it.
    Banned,
}

/// Something about who may do what in a room that has been written down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decree {
    /// Somebody has been given rights.
    Given {
        /// Who.
        user: i32,
        /// What they are called, if they need not be there and it is known.
        name: Option<String>,
    },
    /// Somebody's rights have been taken.
    Taken {
        /// Whose.
        user: i32,
        /// Whether they had any.
        had_any: bool,
    },
    /// The rights of all these have been taken.
    AllTaken(Vec<i32>),
    /// Somebody is banned.
    Banned {
        /// Who.
        user: i32,
        /// Until when, in seconds since 1970.
        until: i64,
    },
    /// Somebody is not banned any more.
    Pardoned(i32),
}

/// What has become of somebody since a room opened. What was looked up before that says otherwise.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Amendment {
    has_rights: Option<bool>,
    pub(super) banned_until: Option<i64>,
    /// What they are in the group of the room, if that is something else.
    enlisted: Option<Enlisted>,
}

/// What somebody is in the group of a room, if they are in it.
type Enlisted = Result<GroupRank, NotInIt>;

/// Somebody is not in the group of a room.
#[derive(Debug, Clone, Copy)]
struct NotInIt;

impl OpenRoom {
    /// Puts right what somebody is to the room, as it was looked up.
    pub(super) fn amend(&self, user: i32, standing: &mut Standing, now: i64) {
        let Some(amendment) = self.amendments.get(&user) else {
            return;
        };
        if let Some(has_rights) = amendment.has_rights {
            standing.has_rights = has_rights;
        }
        if let Some(enlisted) = amendment.enlisted {
            standing.group = enlisted.ok();
        }
        match amendment.banned_until {
            Some(PARDONED) => standing.is_banned = false,
            // They may have been banned for longer before.
            Some(until) => standing.is_banned |= until > now,
            None => {}
        }
    }
}

/// What it counts for when an owner looks up who is banned from their room.
const COUNTS_WITH_THE_BANNED: [&str; 4] = [
    "SelfModChatFloodFilterSeen",
    "SelfModChatHearRangeSeen",
    "SelfModChatScrollSpeedSeen",
    "SelfModDoorModeSeen",
];

impl Hotel {
    /// A client asks something about who may do what in a room.
    pub(super) fn keep_order(&mut self, id: ConnectionId, request: RegimeRequest, now: Moment) {
        match request {
            RegimeRequest::ListRights(room) => {
                self.look_up(id, room, Lookup::Roll(Roll::Rights), now);
            }
            RegimeRequest::ListBanned(room) => {
                self.look_up(id, room, Lookup::Roll(Roll::Banned), now);
            }
            RegimeRequest::Give(user) => self.give_rights(id, user),
            RegimeRequest::Take(users) => self.take_rights(id, users),
            RegimeRequest::TakeAll(room) => self.take_all_rights(id, room),
            RegimeRequest::GiveUp(room) => self.give_up_rights(id, room),
            RegimeRequest::Kick(user) => self.kick(id, user),
            RegimeRequest::Ban {
                user,
                room,
                sentence,
            } => self.ban_from_room(id, room, user, sentence, now),
            RegimeRequest::Pardon { user, room } => self.pardon(id, room, user),
            RegimeRequest::Mute {
                user,
                room,
                minutes,
            } => self.mute_in_room(id, room, user, minutes, now),
            RegimeRequest::Unmute { user, room } => self.let_speak(id, room, user, now),
            RegimeRequest::MuteRoom => self.toggle_room_mute(id),
        }
    }

    /// The stay of somebody in a room that is theirs.
    fn reign(&self, id: ConnectionId) -> Option<&Stay> {
        let stay = self.guest(id)?.stay()?;
        (stay.rights == Rights::Owner).then_some(stay)
    }

    /// Somebody in a room, as far as it matters for who may do what to whom.
    fn party(&self, id: ConnectionId) -> Option<Party<'_>> {
        let guest = self.guest(id)?;
        let stay = guest.stay()?;
        Some(Party {
            rank: &guest.account.rank,
            standing: stay.standing,
            rights: stay.rights,
        })
    }

    /// The connection of a user who is in a room.
    pub(super) fn user_in(&self, room: i32, user: i32) -> Option<ConnectionId> {
        let id = *self.connections.get(&user)?;
        self.whereabouts(id)
            .is_some_and(|(there, _)| there == room)
            .then_some(id)
    }

    /// Whether somebody has rights in a room, which has been looked up. What they may do through its
    /// group, they may only while they are there.
    pub(super) fn has_rights_in(
        &self,
        id: ConnectionId,
        room: &RoomRecord,
        standing: Standing,
    ) -> bool {
        self.guest(id).is_some_and(|guest| {
            let has_rights_there = guest
                .stay()
                .is_some_and(|stay| stay.room == room.id && stay.rights != Rights::None);
            standing.rights(room, &guest.account.rank) == Rights::Owner
                || standing.has_rights
                || has_rights_there
        })
    }

    /// Shows somebody who has rights in a room, which has been looked up, or who is banned from it, if
    /// they may see that.
    pub(super) fn show_roll(
        &mut self,
        id: ConnectionId,
        (room, standing): (&RoomRecord, Standing),
        roll: Roll,
        now: Moment,
    ) {
        let is_owner = self
            .guest(id)
            .is_some_and(|guest| standing.rights(room, &guest.account.rank) == Rights::Owner);
        let may_see = match roll {
            Roll::Rights => is_owner,
            Roll::Banned => self.has_rights_in(id, room, standing),
        };
        if may_see {
            self.read_roll(id, room.id, roll, now);
        }
        if roll == Roll::Banned && is_owner {
            for name in COUNTS_WITH_THE_BANNED {
                self.achieve_once(id, name);
            }
        }
    }

    fn read_roll(&self, id: ConnectionId, room: i32, roll: Roll, now: Moment) {
        self.desk.ask(
            key(room),
            move |store| match roll {
                Roll::Rights => store.right_holders(room),
                Roll::Banned => store.banned_from(room, now.seconds()),
            },
            move |people| Message::RollRead {
                id,
                room,
                roll,
                people,
            },
        );
    }

    /// It is known who has rights in a room, or is banned from it.
    pub(super) fn roll_read(
        &self,
        id: ConnectionId,
        room: i32,
        roll: Roll,
        people: Result<Vec<Named>, StoreError>,
    ) {
        match (roll, people) {
            (Roll::Rights, Ok(people)) => self.tell(id, packet::right_holders(room, &people)),
            // Nobody is told that nobody is.
            (Roll::Banned, Ok(people)) if people.is_empty() => {}
            (Roll::Banned, Ok(people)) => self.tell(id, packet::banned(room, &people)),
            (_, Err(error)) => tracing::error!(room, %error, "its people could not be listed"),
        }
    }

    /// Has something about who may do what in a room written down.
    fn decree(
        &self,
        room: i32,
        write: impl FnOnce(&dyn Store) -> Result<Option<Decree>, StoreError> + Send + 'static,
    ) {
        self.desk
            .ask(key(room), write, move |decree| Message::Decreed {
                room,
                decree,
            });
    }

    /// Somebody gives rights to somebody who is in the room with them, or to a friend who is not.
    fn give_rights(&self, id: ConnectionId, user: i32) {
        let Some(room) = self.reign(id).map(|stay| stay.room).filter(|_| user > 0) else {
            return;
        };
        if self.user_in(room, user).is_some() {
            self.decree(room, move |store| {
                store.give_rights(room, user)?;
                Ok(Some(Decree::Given { user, name: None }))
            });
            return;
        }

        let Some(by) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        // The room hears of it by the name the owner knows them by, who has to be in the hotel.
        let owner = self
            .open
            .get(&room)
            .map(|open| open.record.owner_id)
            .filter(|owner| self.connections.contains_key(owner));
        self.decree(room, move |store| {
            if store.friend(by, user)?.is_none() {
                return Ok(None);
            }
            store.give_rights(room, user)?;
            let name = owner.map(|owner| store.friend(owner, user)).transpose()?;
            Ok(Some(Decree::Given {
                user,
                name: name.flatten(),
            }))
        });
    }

    /// Wired has given somebody rights in a room, or taken them.
    pub(super) fn rights_entered(&self, room: i32, user: i32, has_rights: bool) {
        self.decree(room, move |store| {
            Ok(Some(if has_rights {
                store.give_rights(room, user)?;
                Decree::Given { user, name: None }
            } else {
                let had_any = store.take_rights(room, user)?;
                Decree::Taken { user, had_any }
            }))
        });
    }

    /// Somebody takes the rights of some people in the room they are in.
    fn take_rights(&self, id: ConnectionId, users: Vec<i32>) {
        let Some(room) = self.reign(id).map(|stay| stay.room) else {
            return;
        };
        for user in users.into_iter().filter(|&user| user > 0) {
            self.decree(room, move |store| {
                let had_any = store.take_rights(room, user)?;
                Ok(Some(Decree::Taken { user, had_any }))
            });
        }
    }

    /// Somebody takes the rights of everybody in the room they are in.
    fn take_all_rights(&self, id: ConnectionId, room: i32) {
        if self.reign(id).is_some_and(|stay| stay.room == room) {
            self.decree(room, move |store| {
                store.take_all_rights(room).map(Decree::AllTaken).map(Some)
            });
        }
    }

    /// Somebody no longer wants the rights they have in the room they are in.
    fn give_up_rights(&self, id: ConnectionId, room: i32) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let user = guest.account.id;
        let may = guest.stay().is_some_and(|stay| {
            stay.room == room && !stay.standing.is_owner && stay.standing.has_rights
        });
        if may {
            self.decree(room, move |store| {
                let had_any = store.take_rights(room, user)?;
                Ok(had_any.then_some(Decree::Taken { user, had_any }))
            });
        }
    }

    /// Something about who may do what in a room has been written down, if it could be. Those it is
    /// about may be gone.
    pub(super) fn decreed(
        &mut self,
        room: i32,
        decree: Result<Option<Decree>, StoreError>,
        now: Moment,
    ) {
        let decree = decree.unwrap_or_else(|error| {
            tracing::error!(room, %error, "who may do what in it could not be written down");
            None
        });
        match decree {
            Some(Decree::Given { user, name }) => self.rights_given(room, user, name, now),
            Some(Decree::Taken { user, had_any }) => self.rights_taken(room, user, had_any, now),
            Some(Decree::AllTaken(users)) => self.all_rights_taken(room, &users, now),
            Some(Decree::Banned { user, until }) => self.banned_from_room(room, user, until),
            Some(Decree::Pardoned(user)) => {
                self.amendment(room, user, |of| of.banned_until = Some(PARDONED));
                self.tell_each(self.people_in(room), &packet::pardoned(room, user));
            }
            None => {}
        }
    }

    /// Notes what has become of somebody, for as long as the room is open.
    pub(super) fn amendment(&mut self, room: i32, user: i32, change: impl FnOnce(&mut Amendment)) {
        if let Some(open) = self.open.get_mut(&room) {
            change(open.amendments.entry(user).or_default());
        }
    }

    /// Notes what somebody has come to be in the group of a room.
    pub(super) fn enlist(&mut self, room: i32, user: i32, rank: Option<GroupRank>) {
        self.amendment(room, user, |of| of.enlisted = Some(rank.ok_or(NotInIt)));
    }

    /// Those who had rights in a room have none any more, because it is a group's.
    pub(super) fn dismiss(&mut self, room: i32, users: &[i32], now: Moment) {
        for &user in users {
            self.amendment(room, user, |of| of.has_rights = Some(false));
            self.send_back(room, user, now);
        }
        for id in self.people_in(room) {
            self.refresh_rights(id, now);
        }
    }

    /// Gives somebody back what they have put down in a room. If it is not open and something of theirs is in it, it opens
    /// for that and closes again, as whoever has lost their rights there cannot fetch it themselves.
    pub(super) fn send_back(&self, room: i32, user: i32, now: Moment) {
        let is_between = self.is_between(room);
        if self.is_open(room) && !is_between {
            return self.tell_room(room, Command::ReturnTo(user));
        }
        // What has just been put down is written down by whoever has the furniture.
        self.ask_then(
            MOVABLES,
            move |store| {
                if !is_between && store.count_furniture(room, user)? == 0 {
                    return Ok(None);
                }
                Ok(store
                    .room(room, 0, now.seconds())?
                    .map(|(record, _)| record))
            },
            move |hotel, record, now| match record {
                Ok(Some(record)) => hotel.open_for(record, Command::ReturnTo(user), now),
                Ok(None) => {}
                Err(error) => {
                    tracing::error!(user, room, %error, "somebody does not get their things back");
                }
            },
        );
    }

    pub(super) fn rights_given(&mut self, room: i32, user: i32, name: Option<String>, now: Moment) {
        self.look_at_networks_again(user);
        self.amendment(room, user, |of| of.has_rights = Some(true));
        let there = self.user_in(room, user);
        let name = match there.and_then(|id| self.guest(id)) {
            Some(guest) => Some(guest.account.name.clone()),
            None => name,
        };
        if let Some(id) = there {
            self.refresh_rights(id, now);
        }
        if let Some(name) = name {
            self.tell_each(self.people_in(room), &packet::given(room, user, &name));
        }
    }

    fn rights_taken(&mut self, room: i32, user: i32, had_any: bool, now: Moment) {
        self.look_at_networks_again(user);
        self.amendment(room, user, |of| of.has_rights = Some(false));
        if had_any {
            self.tell_each(self.people_in(room), &packet::taken(room, user));
        }
        let Some(id) = self.user_in(room, user) else {
            return;
        };
        let is_owner = self
            .guest(id)
            .and_then(|guest| guest.stay())
            .is_some_and(|stay| stay.standing.is_owner);
        // Only of somebody who is there does what they have put down go back to them.
        if had_any && !is_owner {
            self.tell_room(room, Command::ReturnTo(user));
        }
        self.refresh_rights(id, now);
    }

    fn all_rights_taken(&mut self, room: i32, users: &[i32], now: Moment) {
        for &user in users {
            self.look_at_networks_again(user);
            self.amendment(room, user, |of| of.has_rights = Some(false));
            if let Some(id) = self.user_in(room, user) {
                self.tell_each(self.people_in(room), &packet::taken(room, user));
                self.tell(id, room_packet::rights(Rights::None));
            }
        }
        for &user in users {
            if self.open.contains_key(&room) {
                self.tell_room(room, Command::ReturnTo(user));
            }
        }
        for id in self.people_in(room) {
            self.refresh_rights(id, now);
        }
    }

    /// Has somebody in a room, their client and the room itself know what they may do there now.
    pub(super) fn refresh_rights(&mut self, id: ConnectionId, now: Moment) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some(guest) = session.guest() else {
            return;
        };
        let (account, user) = (&guest.account, guest.account.id);
        let Some(stay) = guest.stay().copied() else {
            return;
        };
        let Some(open) = self.open.get(&stay.room) else {
            return;
        };
        let mut standing = stay.standing;
        open.amend(user, &mut standing, now.seconds());
        let rights = standing.rights(&open.record, &account.rank);
        let care = &self.house.wired;
        let wired = care.pass(&open.record, standing, account);
        let may_build = may_build_high(account, rights);
        let shown = account.shown_rights(rights);
        if let Some(stay) = guest.stay_mut() {
            (stay.standing, stay.rights) = (standing, rights);
        }

        if rights == Rights::Owner {
            session.send(room_packet::is_owner());
        }
        session.send(room_packet::rights(shown));
        session.send(room_packet::build_height(may_build, self.house.building));
        self.tell_room(stay.room, Command::Entitle(stay.visit, rights, wired));
        if !may_build {
            self.tell_room(stay.room, Command::Build(stay.visit, Tool::Height(None)));
        }
        self.show_wired_rules(id);
        self.hand_keys(id, now);
        self.watch_bell(stay.room);
        if rights == Rights::Owner {
            self.read_roll(id, stay.room, Roll::Rights, now);
        }
    }

    /// Everybody in a room may show everybody else out from now on, or no longer.
    pub(super) fn kick_wars(&mut self, room: i32, is_on: bool, now: Moment) {
        let Some(open) = self.open.get_mut(&room) else {
            return;
        };
        open.kicks_by = is_on.then_some(Moderation::EVERYBODY);
        let record = open.record.clone();
        for visit in self.visits.values().filter(|visit| visit.room == room) {
            if let Some(stay) = self.guest(visit.id).and_then(|guest| guest.stay()) {
                self.tell_of_room(visit.id, &record, stay.standing, false, now);
            }
        }
    }

    /// Somebody shows somebody out of the room they are in.
    fn kick(&mut self, id: ConnectionId, user: i32) {
        let Some((room, _)) = self.whereabouts(id).filter(|_| user > 0) else {
            return;
        };
        let (Some(whom), Some(open)) = (self.user_in(room, user), self.open.get(&room)) else {
            return;
        };
        let (Some(by), Some(other)) = (self.party(id), self.party(whom)) else {
            return;
        };
        let mut moderation = open.record.moderation;
        moderation.kick = open.kicks_by.unwrap_or(moderation.kick);
        match by.may_kick(other, moderation) {
            Ok(()) => {
                self.tell(whom, kicked());
                self.have(whom, Order::GetOut);
                self.achieve_once(id, "SelfModKickSeen");
            }
            Err(Spared::Unkickable) => {
                let name = self.guest(whom).map(|guest| guest.account.name.as_str());
                let text = self.texts.say(
                    "commands.error.cmd_kick.unkickable",
                    "%username% is unkickable!",
                );
                self.notify(id, text.replace("%username%", name.unwrap_or_default()));
            }
            Err(Spared::NotAllowed) => {}
        }
    }

    /// Somebody bans somebody from the room they are in, who need not be there.
    fn ban_from_room(
        &self,
        id: ConnectionId,
        room: i32,
        user: i32,
        sentence: Sentence,
        now: Moment,
    ) {
        let is_there = self.whereabouts(id).is_some_and(|(there, _)| there == room);
        let (Some(by), Some(open)) = (self.party(id), self.open.get(&room)) else {
            return;
        };
        if !is_there
            || user <= 0
            || !by.may_ban(open.record.moderation)
            || open.record.owner_id == user
        {
            return;
        }
        let online = self.connections.get(&user);
        if let Some(other) = online.and_then(|&other| self.guest(other)) {
            if other.account.rank.holds(UNKICKABLE) {
                return;
            }
            let until = sentence.until(now.seconds());
            self.decree(room, move |store| {
                store.ban_from(room, user, until)?;
                Ok(Some(Decree::Banned { user, until }))
            });
            return;
        }

        let unkickable = self.ranks.holding(UNKICKABLE);
        let until = sentence.until(now.seconds());
        self.decree(room, move |store| {
            match store.rank_of(user)? {
                Some(rank) if !unkickable.contains(&rank) => store.ban_from(room, user, until)?,
                _ => return Ok(None),
            }
            Ok(Some(Decree::Banned { user, until }))
        });
    }

    /// Somebody is banned from a room, and gone from it at once.
    pub(super) fn banned_from_room(&mut self, room: i32, user: i32, until: i64) {
        self.amendment(room, user, |of| of.banned_until = Some(until));
        if let Some(id) = self.user_in(room, user) {
            self.step_out(id);
            self.tell(id, hotel_view());
            self.tell(id, room_packet::refused(Refusal::Banned));
        }
    }

    /// Somebody lets somebody into their room again.
    fn pardon(&self, id: ConnectionId, room: i32, user: i32) {
        if user > 0 && self.reign(id).is_some_and(|stay| stay.room == room) {
            self.decree(room, move |store| {
                store.pardon(room, user)?;
                Ok(Some(Decree::Pardoned(user)))
            });
        }
    }

    /// Somebody has somebody else say nothing in the room they are in for some minutes.
    fn mute_in_room(&mut self, id: ConnectionId, room: i32, user: i32, minutes: i32, now: Moment) {
        let is_there = self.whereabouts(id).is_some_and(|(there, _)| there == room);
        let Some(whom) = self.user_in(room, user).filter(|_| is_there) else {
            return;
        };
        let may = self.open.get(&room).is_some_and(|open| {
            let parties = self.party(id).zip(self.party(whom));
            parties.is_some_and(|(by, other)| by.may_mute(other, open.record.moderation, minutes))
        });
        if !may {
            return;
        }
        let seconds = minutes.saturating_mul(60);
        let until = now.seconds().saturating_add(seconds.into());
        if let Some(open) = self.open.get_mut(&room) {
            open.mutes.insert(user, until);
        }
        self.act(whom, |visit| Command::Mute(visit, until));
        self.tell(whom, muted(seconds));
        self.achieve_once(id, "SelfModMuteSeen");
    }

    /// For how many seconds more somebody may say nothing in the room they are in, if they are muted
    /// there. Whoever has rights is not.
    pub(super) fn room_mute_left(&self, id: ConnectionId, now: Moment) -> Option<i32> {
        let guest = self.guest(id)?;
        let stay = guest.stay().filter(|stay| stay.rights == Rights::None)?;
        let until = *self.open.get(&stay.room)?.mutes.get(&guest.account.id)?;
        let left = until.saturating_sub(now.seconds());
        (left > 0).then(|| i32::try_from(left).unwrap_or(i32::MAX))
    }

    /// Lets somebody speak again who is muted in the room they are in. Says whether they were.
    pub(super) fn unmute_in_room(&mut self, id: ConnectionId, now: Moment) -> bool {
        if self.room_mute_left(id, now).is_none() {
            return false;
        }
        let whereabouts = self.whereabouts(id);
        let user = self.guest(id).map(|guest| guest.account.id);
        if let (Some((room, _)), Some(user)) = (whereabouts, user)
            && let Some(open) = self.open.get_mut(&room)
        {
            open.mutes.remove(&user);
        }
        self.act(id, |visit| Command::Mute(visit, 0));
        true
    }

    /// Somebody who looks after the hotel lets somebody speak again, everywhere.
    fn let_speak(&mut self, id: ConnectionId, room: i32, user: i32, now: Moment) {
        let Some(&whom) = self.connections.get(&user) else {
            return;
        };
        let (Some(by), Some(other)) = (self.guest(id), self.guest(whom)) else {
            return;
        };
        let rank = &by.account.rank;
        let may = (rank.holds(AMBASSADOR) || rank.holds(MODERATOR))
            && whom != id
            && self.ranks.may_act_on(rank.id, other.account.rank.id);
        if !may || room > 0 && self.user_in(room, user).is_none() {
            return;
        }
        if self.is_muted(whom, now) {
            self.let_talk(whom);
            self.desk
                .note(key(user), "the end of a mute", move |store| {
                    store.mute(user, 0)
                });
        }
        self.unmute_in_room(whom, now);
    }

    /// Somebody has nobody but those with rights speak in the room, or everybody again.
    fn toggle_room_mute(&mut self, id: ConnectionId) {
        let stay = self.guest(id).and_then(|guest| guest.stay());
        let Some(room) = stay
            .filter(|stay| stay.rights != Rights::None)
            .map(|stay| stay.room)
        else {
            return;
        };
        let Some(is_muted) = self.open.get(&room).map(|open| !open.is_muted) else {
            return;
        };
        self.quieten(room, is_muted);
        self.office.mutes.remove(&room);
        let told = packet::room_muted(is_muted);
        self.tell_each(self.people_in(room), &told);
    }

    /// Notes whether nobody but those with rights may speak in a room, for the room as well.
    pub(super) fn quieten(&mut self, room: i32, is_quiet: bool) {
        if let Some(open) = self.open.get_mut(&room) {
            open.is_muted = is_quiet;
            self.tell_room(room, Command::Hush(is_quiet));
        }
    }
}
