//! What people see of each other in the window about somebody, and how they like their own client.

use polaris_game::Rights;
use polaris_game::room::profile::Introduction;
use polaris_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment};
use crate::account::Account;
use crate::account::packet::preferences;
use crate::command::packet::kicked;
use crate::friend::Whom;
use crate::prize::luck;
use crate::profile::packet::{self, Viewer};
use crate::profile::records::ProfileRecords;
use crate::profile::{Bond, Choice, Chooser, Gallery, settle};
use crate::room::regime::UNKICKABLE;
use crate::session::{Preference, ProfileRequest};

/// Whoever holds this sees what people hide.
const SEES_ALL: &str = "acc_supporttool";
/// How many people somebody can block.
const MOST_BLOCKED: usize = 500;

/// Somebody, as far as it matters for what they may pick.
fn chooser(account: &Account, now: Moment) -> Chooser {
    Chooser {
        rank: account.rank.id,
        is_in_club: account.is_in_club(now.seconds()),
        is_ambassador: account.rank.holds("acc_ambassador"),
    }
}

impl Hotel {
    /// The same for a page, of somebody who is there.
    pub(super) fn chooser(&self, user: i32, now: Moment) -> Option<Chooser> {
        let guest = self.guest(self.here(user)?)?;
        Some(chooser(&guest.account, now))
    }

    /// Somebody asks something about people.
    pub(super) fn look_at(&mut self, id: ConnectionId, request: ProfileRequest, now: Moment) {
        match request {
            ProfileRequest::LookUp(whom) => self.show_portrait(id, whom),
            ProfileRequest::Bonds(user) => self.show_bonds(id, user),
            ProfileRequest::Pick(choice) => self.pick_backdrop(id, choice),
            ProfileRequest::Blocked => {
                if let Some(guest) = self.guest(id) {
                    let mut blocked: Vec<i32> =
                        guest.account.chat.blocked.iter().copied().collect();
                    blocked.sort_unstable();
                    self.tell(id, packet::blocked(&blocked));
                }
            }
            ProfileRequest::Block(user, true) => self.block_user(id, user),
            ProfileRequest::Block(user, false) => self.unblock_user(id, user),
            ProfileRequest::Preferences => {
                if let Some(guest) = self.guest(id) {
                    self.tell(id, preferences(&guest.account));
                }
            }
            ProfileRequest::Prefer(preference) => self.prefer(id, preference, now),
        }
    }

    /// Who looks at this user.
    fn viewer(&self, id: ConnectionId, user: i32) -> Viewer {
        self.guest(id).map_or_else(Viewer::default, |guest| Viewer {
            is_self: guest.account.id == user,
            is_friend: guest.account.friends.has(user),
            sees_all: guest.account.rank.holds(SEES_ALL),
        })
    }

    pub(super) fn show_portrait(&self, id: ConnectionId, whom: Whom) {
        let Some(viewer) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        let whom = match whom {
            Whom::User(user) if user <= 0 => return,
            Whom::Called(name) if name.is_empty() => return,
            // Whoever has just been given a name is known here by it first.
            Whom::Called(name) => {
                let there = self
                    .names
                    .get(&name.to_lowercase())
                    .and_then(|&id| self.guest(id));
                there.map_or(Whom::Called(name), |guest| Whom::User(guest.account.id))
            }
            Whom::User(user) => Whom::User(user),
        };
        self.ask_then(
            key(viewer),
            move |store| store.person_in_full(&whom, viewer),
            move |hotel, portrait, now| {
                let mut portrait = match portrait {
                    Ok(Some(portrait)) => portrait,
                    Ok(None) => return,
                    Err(error) => {
                        tracing::error!(viewer, %error, "nobody can say who somebody is");
                        return;
                    }
                };
                if let Some(guest) = hotel.here(portrait.id).and_then(|there| hotel.guest(there)) {
                    portrait.meet(&guest.account);
                }
                let viewer = hotel.viewer(id, portrait.id);
                let care = hotel.house.profiles;
                let parts = &hotel.guild_parts;
                hotel.tell(
                    id,
                    packet::portrait(
                        &portrait,
                        viewer,
                        care,
                        parts,
                        (now.seconds(), hotel.house.timezone.as_str()),
                    ),
                );
            },
        );
    }

    fn show_bonds(&self, id: ConnectionId, user: i32) {
        if user <= 0 {
            return;
        }
        let Some(viewer) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        if let Some(there) = self.here(user).and_then(|there| self.guest(there)) {
            let account = &there.account;
            let friends = account.friends.friends.values();
            let bonds = friends.filter(|friend| (1..=3).contains(&friend.relation));
            let bonds = bonds.map(|friend| Bond {
                relation: friend.relation,
                friend: friend.id,
                name: friend.name.clone(),
                figure: friend.figure.clone(),
            });
            self.tell_bonds(
                id,
                user,
                account.preferences.privacy.hides_profile,
                bonds.collect(),
            );
            return;
        }
        self.ask_then(
            key(viewer),
            move |store| store.bonds(user),
            move |hotel, bonds, _| match bonds {
                Ok((is_hidden, bonds)) => hotel.tell_bonds(id, user, is_hidden, bonds),
                Err(error) => tracing::error!(user, %error, "nobody can say whom somebody likes"),
            },
        );
    }

    fn tell_bonds(&self, id: ConnectionId, user: i32, is_hidden: bool, mut bonds: Vec<Bond>) {
        let viewer = self.viewer(id, user);
        if is_hidden && !viewer.is_self && !viewer.sees_all {
            bonds.clear();
        }
        let any = |of: usize| {
            let any = i32::try_from(of).map(luck());
            any.ok()
                .and_then(|any| usize::try_from(any).ok())
                .unwrap_or(0)
        };
        self.tell(id, packet::bonds(user, &bonds, any));
    }

    fn pick_backdrop(&self, id: ConnectionId, choice: Choice) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        // What there is may have changed, so it is looked at each time.
        self.ask_then(
            key(user),
            ProfileRecords::gallery,
            move |hotel, gallery, now| {
                let gallery = gallery.unwrap_or_else(|error| {
                    tracing::error!(%error, "nobody can say what there is to pick for a profile");
                    Gallery::default()
                });
                let care = hotel.house.profiles;
                let Some(guest) = hotel.here(user).and_then(|id| hotel.guest_mut(id)) else {
                    return;
                };
                let account = &mut guest.account;
                let chooser = chooser(account, now);
                let setting = settle(choice, account.setting(), &gallery, chooser, care);
                if setting == account.setting() {
                    return;
                }
                (account.backdrop, account.pose) = (setting.backdrop, setting.pose);
                account.flourish = setting.flourish;
                hotel
                    .desk
                    .note(key(user), "what is behind somebody", move |store| {
                        store.keep_setting(user, setting)
                    });
                hotel.shows_otherwise(
                    id,
                    Introduction {
                        picture: Some((setting.backdrop, setting.pose)),
                        ..Introduction::default()
                    },
                );
            },
        );
    }

    fn block_user(&mut self, id: ConnectionId, other: i32) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let blocked = &mut guest.account.chat.blocked;
        if other <= 0 || other == user || blocked.len() >= MOST_BLOCKED || !blocked.insert(other) {
            return;
        }
        self.block_changed(id, other, true);
        // They could not come into a room of theirs any more, so they do not stay in one either.
        let Some(whom) = self.here(other) else { return };
        let is_theirs = self
            .whereabouts(whom)
            .and_then(|(room, _)| self.open.get(&room))
            .is_some_and(|open| open.record.owner_id == user);
        let stays = self.guest(whom).is_none_or(|guest| {
            let rank = &guest.account.rank;
            ["acc_anyroomowner", "acc_enteranyroom", UNKICKABLE]
                .iter()
                .any(|held| rank.holds(held))
        });
        if is_theirs && !stays {
            self.tell(whom, kicked());
            self.have(whom, polaris_game::Order::GetOut);
        }
    }

    fn unblock_user(&mut self, id: ConnectionId, other: i32) {
        let guest = self.guest_mut(id);
        if guest.is_some_and(|guest| guest.account.chat.blocked.remove(&other)) {
            self.block_changed(id, other, false);
        }
    }

    fn block_changed(&mut self, id: ConnectionId, other: i32, is_blocked: bool) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        self.desk.note(key(user), "whom they block", move |store| {
            store.block(user, other, is_blocked)
        });
        self.prick_ears(id);
        self.tell(id, packet::blocking(other, is_blocked));
    }

    fn prefer(&mut self, id: ConnectionId, preference: Preference, now: Moment) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let is_private = matches!(preference, Preference::Privacy(..));
        let user = guest.account.id;
        let before = guest.account.shown_rights(Rights::Owner);
        preference.settle(&mut guest.account.preferences);
        let is_switched = guest.account.shown_rights(Rights::Owner) != before;
        let likes = guest.account.preferences.clone();
        self.desk
            .note(key(user), "how they like their client", move |store| {
                store.keep_preferences(user, &likes)
            });
        if is_private {
            self.tell_friends(id);
        }
        // Whether they try rooms out is something else, so they may do something else where they are.
        if is_switched {
            self.refresh_rights(id, now);
        }
    }
}
