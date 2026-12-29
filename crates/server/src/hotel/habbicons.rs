//! What comes of habbicons.

use polaris_game::{Command, Gesture, Rights};
use polaris_net::ConnectionId;

use super::chat::NEVER_FLOODS;
use super::entrance::key;
use super::{Hotel, Moment};
use crate::command::packet::alert;
use crate::habbicon::{Album, Change, Deed, HIGHEST, Refusal, packet};
use crate::purse::Currency;
use crate::session::HabbiconRequest;
use crate::shop::notice;
use crate::store::StoreError;

impl Hotel {
    /// Somebody does something with habbicons.
    pub(super) fn use_habbicons(
        &mut self,
        id: ConnectionId,
        request: HabbiconRequest,
        now: Moment,
    ) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let (user, is_locked) = (guest.account.id, guest.account.is_safety_locked);
        match request {
            HabbiconRequest::HoldUp(icon) => self.hold_up(id, icon, now),
            HabbiconRequest::Shop => self.ask_album(id, user, |hotel, id, album| {
                hotel.tell(id, packet::own(album));
                hotel.tell(id, packet::shop(album));
                if let Some(unseen) = packet::unseen(album) {
                    hotel.tell(id, unseen);
                }
            }),
            HabbiconRequest::One(icon) => self.ask_album(id, user, move |hotel, id, album| {
                if let Some(icon) = album.icon(icon) {
                    hotel.tell(id, packet::one(icon));
                }
            }),
            HabbiconRequest::Do(deed, what) => {
                if deed.is_locked_away() && is_locked {
                    self.tell(id, alert(&self.lock_text()));
                    return self.tell(id, notice::not_bought(Refusal::Failed as i32));
                }
                self.ask_then(
                    key(user),
                    move |store| store.collect_icon(user, deed, what),
                    move |hotel, done, _| hotel.collected(id, deed, done),
                );
            }
            HabbiconRequest::Seen(icons) => {
                self.desk
                    .note(key(user), "which habbicons are seen", move |store| {
                        store.have_seen_icons(user, &icons)
                    });
            }
            HabbiconRequest::SeenOther => {}
        }
    }

    fn ask_album(
        &self,
        id: ConnectionId,
        user: i32,
        then: impl FnOnce(&mut Self, ConnectionId, &Album) + Send + 'static,
    ) {
        self.ask_then(
            key(user),
            move |store| store.album(user),
            move |hotel, album, _| match album {
                Ok(album) => then(hotel, id, &album),
                Err(error) => {
                    tracing::error!(user, %error, "nobody knows which habbicons they have");
                }
            },
        );
    }

    fn collected(
        &mut self,
        id: ConnectionId,
        deed: Deed,
        done: Result<Result<Change, Refusal>, StoreError>,
    ) {
        let refusal = match done {
            Ok(Ok(change)) => {
                self.publish_icons(id, change);
                if deed.is_getting() {
                    self.tell(id, notice::done());
                }
                return;
            }
            Ok(Err(refusal)) => refusal,
            Err(error) => {
                tracing::error!(%error, "a habbicon is not had");
                Refusal::Failed
            }
        };
        if deed.is_getting() {
            self.tell(id, notice::not_bought(refusal as i32));
        }
    }

    /// Tells somebody what has changed about what they have.
    pub(super) fn publish_icons(&mut self, id: ConnectionId, change: Change) {
        for (icon, standing) in change.changed {
            self.tell(id, packet::changed(icon, standing));
        }
        self.tell(id, packet::own(&change.album));
        if let Some(unseen) = packet::unseen(&change.album) {
            self.tell(id, unseen);
        }
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        for (currency, _, line) in &change.paid {
            guest.account.purse.settle(*currency, line);
        }
        let has_paid = |credits: bool| {
            let mut paid = change.paid.iter();
            paid.any(|(currency, ..)| (*currency == Currency::CREDITS) == credits)
        };
        let (credits, points) = (has_paid(true), has_paid(false));
        self.tell_all_money(id, credits, points);
    }

    /// Tells somebody how many credits they have, and how much of everything else.
    pub(super) fn tell_all_money(&self, id: ConnectionId, credits: bool, points: bool) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let purse = &guest.account.purse;
        if credits {
            self.tell(id, crate::purse::packet::credits(purse));
        }
        if points && let Some(all) = crate::purse::packet::all(purse, &self.house.money) {
            self.tell(id, all);
        }
    }

    /// Somebody holds one up for everybody in the room to see, if they may be heard there.
    fn hold_up(&mut self, id: ConnectionId, icon: i32, now: Moment) {
        let is_hushed =
            self.is_muted(id, now) || self.is_hushed(id) || self.hushed_for(id, now).is_some();
        let rules = &self.house.chat.flood;
        let Some(guest) = self.sessions.get_mut(&id).and_then(super::Session::guest) else {
            return;
        };
        let user = guest.account.id;
        let Some(stay) = guest.stay().copied() else {
            return;
        };
        if !(1..=HIGHEST).contains(&icon) || is_hushed {
            return;
        }
        let has_rights = stay.rights != Rights::None;
        let is_free = guest.account.rank.holds(NEVER_FLOODS);
        if !is_free && !guest.pace.may_hold_up(rules, has_rights, now.millis) {
            return;
        }
        let millis = now.millis;
        self.ask_then(
            key(user),
            move |store| store.use_icon(user, icon, millis),
            move |hotel, album, _| match album {
                Ok(Some(album)) => {
                    // They may have gone somewhere else meanwhile.
                    let there = hotel.guest(id).and_then(|guest| guest.stay());
                    if there.is_some_and(|there| there.visit == stay.visit) {
                        hotel.act(id, |visit| Command::Gesture(visit, Gesture::HoldUp(icon)));
                    }
                    hotel.tell(id, packet::own(&album));
                }
                Ok(None) => {}
                Err(error) => tracing::error!(user, %error, "a habbicon is not held up"),
            },
        );
    }
}
