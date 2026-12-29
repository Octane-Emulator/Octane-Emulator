//! Owning habbicons and showing them. See [`habbicon`](crate::habbicon).

use polaris_game::Command;
use polaris_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment};
use crate::command::packet::alert;
use crate::furniture::packet::HABBICON;
use crate::habbicon::{Album, Change, Deed, Refusal, packet};
use crate::purse::{Currency, packet as money};
use crate::session::HabbiconRequest;
use crate::shop::{Order, Receipt, Wing, notice};
use crate::store::{Store, StoreError};

/// The highest number a habbicon can have.
const HIGHEST: i32 = 1_000_000;

impl Hotel {
    /// A client asks something about habbicons.
    pub(super) fn see_to_habbicons(
        &mut self,
        id: ConnectionId,
        request: HabbiconRequest,
        now: Moment,
    ) {
        match request {
            HabbiconRequest::Shop => self.look_up_album(id, move |hotel, album| {
                hotel.show_album(id, &album);
                hotel.tell(id, packet::shop(&album));
                hotel.tell_unseen(id, &album);
            }),
            HabbiconRequest::One(habbicon) => self.look_up_album(id, move |hotel, album| {
                if let Some(habbicon) = album.get(habbicon) {
                    hotel.tell(id, packet::one(habbicon));
                }
            }),
            HabbiconRequest::Do(deed) => self.do_with_habbicons(id, deed),
            HabbiconRequest::Show(habbicon) => self.show_habbicon(id, habbicon, now),
            HabbiconRequest::Seen(kind, which) => self.see_habbicons(id, kind, which),
        }
    }

    /// Finds out how somebody stands with habbicons.
    fn look_up_album(
        &self,
        id: ConnectionId,
        then: impl FnOnce(&mut Self, Album) + Send + 'static,
    ) {
        let Some(user) = self.user_on(id) else { return };
        self.ask_then(
            key(user),
            move |store| store.habbicons(user),
            move |hotel, album, _| match album {
                Ok(album) => then(hotel, album),
                Err(error) => tracing::error!(user, %error, "nobody knows their habbicons"),
            },
        );
    }

    /// Tells somebody which habbicons they have.
    pub(super) fn show_album(&self, id: ConnectionId, album: &Album) {
        self.tell(id, packet::owned(album));
    }

    /// Tells somebody which habbicons they have not looked at, if there are any.
    pub(super) fn tell_unseen(&self, id: ConnectionId, album: &Album) {
        if let Some(packet) = packet::unseen(album) {
            self.tell(id, packet);
        }
    }

    /// Does what somebody wants done about their habbicons.
    fn do_with_habbicons(&self, id: ConnectionId, deed: Deed) {
        let Some(guest) = self.guest(id) else { return };
        let user = guest.account.id;
        if deed.costs() && guest.account.is_safety_locked {
            self.tell(id, alert(&self.lock_text()));
            return self.tell(id, notice::failed(Refusal::Failure as i32));
        }
        self.ask_then(
            key(user),
            move |store| store.change_habbicons(user, deed),
            move |hotel, changed, _| {
                let changed = changed.unwrap_or_else(|error| {
                    tracing::error!(user, ?deed, %error, "nothing comes of it");
                    Err(Refusal::Failure)
                });
                let answer = match changed {
                    Ok(change) => {
                        hotel.tell_change(id, change);
                        notice::done()
                    }
                    Err(why) => notice::failed(why as i32),
                };
                if deed.is_answered() {
                    hotel.tell(id, answer);
                }
            },
        );
    }

    /// Tells somebody what has become of their habbicons, and of what they have paid for them.
    pub(super) fn tell_change(&mut self, id: ConnectionId, change: Change) {
        let Change {
            album,
            changed,
            paid,
        } = change;
        if let Some(guest) = self.guest_mut(id) {
            for (currency, _, line) in &paid {
                guest.account.purse.settle(*currency, line);
            }
        }
        for (habbicon, state) in changed {
            self.tell(id, packet::changed(habbicon, state));
        }
        self.show_album(id, &album);
        self.tell_unseen(id, &album);
        let is_credits = |currency: Currency| currency == Currency::CREDITS;
        self.tell_money_left(
            id,
            paid.iter().any(|(currency, ..)| is_credits(*currency)),
            paid.iter().any(|(currency, ..)| !is_credits(*currency)),
        );
    }

    /// Somebody has a habbicon out of the shop.
    pub(super) fn hand_over_habbicon(
        &mut self,
        id: ConnectionId,
        order: &Order,
        receipt: Receipt,
        now: Moment,
    ) {
        if let Some(guest) = self.guest_mut(id) {
            for (currency, _, line) in &receipt.paid {
                guest.account.purse.settle(*currency, line);
            }
        }
        if let Some(change) = receipt.habbicon {
            self.tell_change(id, *change);
        }
        self.tell_money_left(id, true, true);
        let sold = self.shop.offer(Wing::Normal, order.offer);
        let bought = sold.map_or_else(notice::done, |offer| {
            notice::bought(self.counter(now), offer)
        });
        self.tell(id, bought);
    }

    /// Tells somebody how many credits they have left, and how much of all else.
    pub(super) fn tell_money_left(&self, id: ConnectionId, of_credits: bool, of_all_else: bool) {
        let Some(guest) = self.guest(id) else { return };
        let purse = &guest.account.purse;
        if of_credits {
            self.tell(id, money::credits(purse));
        }
        if of_all_else && let Some(packet) = money::all(purse, &self.house.money) {
            self.tell(id, packet);
        }
    }

    /// Somebody wants to show a habbicon over their head, for which they have to be in a room and may not be muted.
    fn show_habbicon(&mut self, id: ConnectionId, habbicon: i32, now: Moment) {
        if !(1..=HIGHEST).contains(&habbicon) {
            return;
        }
        if self.is_hushed(id) || self.hushed_for(id, now).is_some() || self.is_muted(id, now) {
            return;
        }
        let rules = self.house.chat.flood;
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let Some(stay) = guest.stay().copied() else {
            return;
        };
        let never_floods = guest.account.rank.holds(super::chat::NEVER_FLOODS);
        if !never_floods && !guest.pace.admits_habbicon(&rules, stay.rights, now.millis) {
            return;
        }
        let at = now.millis;
        self.ask_then(
            key(user),
            move |store| store.use_habbicon(user, habbicon, at),
            move |hotel, used: Result<Option<Album>, StoreError>, _| {
                let album = match used {
                    Ok(Some(album)) => album,
                    Ok(None) => return,
                    Err(error) => {
                        tracing::error!(user, habbicon, %error, "a habbicon is not shown");
                        return;
                    }
                };
                // They may have gone somewhere else meanwhile.
                let now_in = hotel.guest(id).and_then(|guest| guest.stay());
                if now_in.is_some_and(|there| there.visit == stay.visit) {
                    hotel.act(id, |visit| Command::ShowHabbicon(visit, habbicon));
                }
                hotel.show_album(id, &album);
            },
        );
    }

    /// Somebody has looked at new things of a kind. Of all but habbicons the hotel does not keep which are new: a client
    /// is told once, and knows by itself.
    fn see_habbicons(&self, id: ConnectionId, kind: i32, which: Option<Vec<i32>>) {
        let Some(user) = self.user_on(id).filter(|_| kind == HABBICON) else {
            return;
        };
        self.desk.note(
            key(user),
            "which habbicons are new",
            move |store: &dyn Store| store.see_habbicons(user, which.as_deref()),
        );
    }
}
