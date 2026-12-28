//! Words that are filtered: those nobody says in a room, and those somebody does not want to read. And the rooms that staff
//! pick to be seen.

use std::sync::Arc;

use polaris_game::{Command, Rights, Step};
use polaris_net::ConnectionId;

use super::entrance::key;
use super::rooms::Lookup;
use super::{Hotel, Moment};
use crate::chat::packet::{self, Outcome};
use crate::chat::words::{add_own, add_to_room, as_kept, own_word, room_word, take};
use crate::room::{RoomRecord, Standing};
use crate::session::WordRequest;

/// Whoever holds this picks rooms to be seen.
const PICKS_ROOMS: &str = "acc_staff_pick";

impl Hotel {
    /// Somebody wants something with the words that are filtered.
    pub(super) fn filter_words(&mut self, id: ConnectionId, request: WordRequest, now: Moment) {
        match request {
            WordRequest::ListBanned(room) => self.look_up(id, room, Lookup::BannedWords, now),
            WordRequest::Ban {
                room,
                is_banned,
                word,
            } => {
                let is_there = |room| {
                    let stay = self.guest(id).and_then(|guest| guest.stay());
                    stay.is_some_and(|stay| stay.room == room)
                };
                if let Some(word) = room_word(&word).filter(|_| is_there(room)) {
                    self.look_up(id, room, Lookup::BanWord(word, is_banned), now);
                }
            }
            WordRequest::ListMasked => {
                if let Some(guest) = self.guest(id) {
                    self.tell(id, packet::masked_words(&guest.account.chat.masked_words));
                }
            }
            WordRequest::Mask(word) => self.mask(id, &word, true),
            WordRequest::Unmask(word) => self.mask(id, &word, false),
        }
    }

    /// Somebody who has rights in a room sees what nobody says in it.
    pub(super) fn list_banned_words(
        &mut self,
        id: ConnectionId,
        room: &RoomRecord,
        standing: Standing,
    ) {
        let (Some(guest), Some(open)) = (self.guest(id), self.open.get(&room.id)) else {
            return;
        };
        if standing.rights(room, &guest.account.rank) == Rights::None {
            return;
        }
        let user = guest.account.id;
        self.tell(id, packet::banned_words(&open.banned_words));
        self.achieve(user, "SelfModRoomFilterSeen", Step::By(1));
    }

    /// The owner of a room has nobody say a word in it, or lets people.
    pub(super) fn ban_word(
        &mut self,
        id: ConnectionId,
        (room, standing): (&RoomRecord, Standing),
        (word, is_banned): (String, bool),
        now: Moment,
    ) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let account = &guest.account;
        if standing.rights(room, &account.rank) != Rights::Owner {
            let about = format!(
                "User ({}) tried to change wordfilter for a not owned room.",
                account.name
            );
            return self.report_words(id, about, now);
        }
        let Some(open) = self.open.get_mut(&room.id) else {
            return;
        };
        if is_banned {
            if !add_to_room(&mut open.banned_words, &word) {
                return;
            }
        } else {
            take(&mut open.banned_words, &word);
        }
        let words = open.banned_words.clone();
        self.tell_room(room.id, Command::BanWords(words));
        let room = room.id;
        self.desk
            .note(key(room), "what nobody says in a room", move |store| {
                store.ban_word(room, &word, is_banned)
            });
    }

    /// Somebody does not want to read a word, or no longer minds it.
    fn mask(&mut self, id: ConnectionId, word: &str, is_masked: bool) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let Some(word) = own_word(word) else {
            return self.tell(id, packet::word_masked(Outcome::Nothing, ""));
        };
        let user = guest.account.id;
        let kept = as_kept(&word);
        let words = &mut guest.account.chat.masked_words;
        let outcome = match is_masked {
            true if add_own(words, &kept) => Outcome::Added,
            false if take(words, &kept) => Outcome::Taken,
            _ => Outcome::Nothing,
        };
        self.tell(id, packet::word_masked(outcome, &word));
        if outcome == Outcome::Nothing {
            return;
        }
        self.prick_ears(id);
        self.desk.note(
            key(user),
            "what somebody does not want to read",
            move |store| store.mask_word(user, &kept, is_masked),
        );
    }

    /// Somebody of the staff picks a room to be seen, or no longer.
    pub(super) fn pick_room(&mut self, id: ConnectionId, room: i32, now: Moment) {
        let holds = |guest: &super::Guest| guest.account.rank.holds(PICKS_ROOMS);
        if self.guest(id).is_some_and(holds) {
            self.look_up(id, room, Lookup::Pick, now);
        }
    }

    pub(super) fn room_picked(
        &mut self,
        id: ConnectionId,
        (mut room, standing): (RoomRecord, Standing),
        now: Moment,
    ) {
        let is_picked = !room.is_staff_pick;
        room.is_staff_pick = is_picked;
        if let Some(open) = self.open.get_mut(&room.id) {
            open.record.is_staff_pick = is_picked;
        }
        let number = room.id;
        self.desk
            .note(key(number), "which rooms staff have picked", move |store| {
                store.pick_room(number, is_picked)
            });
        let heading = self.house.navigator.staff_picks;
        Arc::make_mut(&mut self.directory).pick(heading, number, is_picked);
        if is_picked && self.here(room.owner_id).is_some() {
            self.achieve(room.owner_id, "Spr", Step::By(1));
        }
        self.tell_of_room(id, &room, standing, false, now);
    }
}
