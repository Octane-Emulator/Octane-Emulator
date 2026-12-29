//! Events in rooms: having one, changing it, and what comes of it when its time is up.

use std::time::{Duration, Instant};

use polaris_game::furniture::wired::Advert;
use polaris_net::ConnectionId;
use polaris_protocol::{Packet, WriteError};

use super::ledger::MOVABLES;
use super::rooms::Lookup;
use super::{Hotel, Moment, buying};
use crate::event::packet::{self, Hitch, Part};
use crate::event::{
    Hosted, Hosting, LASTS, LAYOUT, LONGEST_TEXT, LONGEST_TITLE, RoomEvent, Wish, changed,
    may_change, may_host, renamed,
};
use crate::friend::packet as friend_packet;
use crate::furniture::packet::{BADGE, things_are_new};
use crate::navigator::{cut, trim};
use crate::purse::Currency;
use crate::rcon::{Outcome, Reply, Waiting};
use crate::room::{RoomRecord, Standing};
use crate::session::EventRequest;
use crate::shop::NewBadge;
use crate::shop::notice::{self, Setback};
use crate::store::StoreError;

/// What somebody writes about an event: what it is called, and what is said of it.
type Texts = (String, String);

/// What is seen of an event before it is known whether somebody may have it, and after.
type Granted = Result<Option<(Hosted, Box<RoomRecord>)>, StoreError>;

impl Hotel {
    /// Somebody asks something about events.
    pub(super) fn see_to_events(&mut self, id: ConnectionId, request: EventRequest, now: Moment) {
        match request {
            EventRequest::ListPlaces => self.list_places(id),
            EventRequest::Buy(wish) => self.buy_event(id, &wish, now),
            EventRequest::Change { room, title, text } => {
                if self.is_open(room) {
                    self.look_up(id, room, Lookup::ChangeEvent(title, text), now);
                } else {
                    self.tell(id, packet::may_not(Hitch::NotInARoom));
                }
            }
            EventRequest::End(room) => self.end_event(id, room, now),
        }
    }

    /// Tells somebody in which rooms they can have one.
    fn list_places(&self, id: ConnectionId) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let user = guest.account.id;
        self.ask_then(
            MOVABLES,
            move |store| store.places_for_events(user),
            move |hotel, places, now| {
                let mut places = places.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "where an event can be is not known");
                    Vec::new()
                });
                if let Some(guest) = hotel.guest(id)
                    && let Some(stay) = guest.stay()
                    && may_change(stay.standing, stay.rights, true)
                    && let Some(open) = hotel.open.get(&stay.room)
                    && !places.iter().any(|(room, _)| *room == stay.room)
                {
                    places.push((stay.room, open.record.name.clone()));
                }
                places.retain(|(room, _)| !hotel.has_event(*room, now));
                hotel.tell(id, packet::places(&places));
            },
        );
    }

    /// Whether something is on in a room that people are in.
    fn has_event(&self, room: i32, now: Moment) -> bool {
        let open = self.open.get(&room);
        let event = open.and_then(|open| open.record.event.as_ref());
        event.is_some_and(|event| event.is_on(now.seconds()))
    }

    fn is_kind_of_event(&self, category: i32) -> bool {
        let kinds = &self.house.navigator.events;
        kinds.iter().any(|kind| kind.id == category)
    }

    /// The texts of an event without the words that the hotel does not want to read. Whoever has written one that is muted
    /// for is.
    fn reword_event(&mut self, id: ConnectionId, (title, text): &Texts, now: Moment) -> Texts {
        (self.reword(id, title, now), self.reword(id, text, now))
    }

    /// Tells somebody what became of what they wrote, as far as anything did.
    fn tell_rewording(&self, id: ConnectionId, sent: &Texts, shown: &Texts) {
        if sent.0 != shown.0 {
            self.tell(id, packet::worded(Part::Title, &shown.0));
        }
        if sent.1 != shown.1 {
            self.tell(id, packet::worded(Part::Text, &shown.1));
        }
    }

    /// Somebody buys an event.
    fn buy_event(&mut self, id: ConnectionId, wish: &Wish, now: Moment) {
        let failure = notice::setback(Setback::Failure);
        if !self.is_kind_of_event(wish.category) {
            return self.tell(id, failure);
        }
        let page = self.may_shop_on(id, wish.page, now);
        let Some(page) = page.filter(|page| page.record.layout == LAYOUT) else {
            return self.tell(id, notice::setback(Setback::Forbidden));
        };
        let page = page.record.id;
        let offer = self.shop.offer(crate::shop::Wing::Normal, wish.offer);
        let offer = offer.filter(|offer| offer.record.page == page);
        let (Some(offer), Some(guest)) = (offer, self.guest(id)) else {
            return self.tell(id, failure);
        };
        let (record, account) = (&offer.record, &guest.account);
        let currency = Currency::new(record.currency);
        let lacks = (
            record.credits > account.purse.amount(Currency::CREDITS),
            record.points > account.purse.amount(currency),
        );
        if lacks.0 || lacks.1 {
            return self.tell(id, notice::too_poor(lacks.0, lacks.1, record.currency));
        }
        if guest.is_buying {
            return self.tell(id, failure);
        }
        let (is_spared_credits, is_spared_points) = buying::is_spared(account);
        let price = |amount: i32, is_spared: bool| if is_spared { 0 } else { amount.max(0) };
        let mut hosting = Hosting {
            user: account.id,
            room: wish.room,
            title: String::new(),
            text: String::new(),
            category: wish.category,
            lasts: LASTS,
            credits: price(record.credits, is_spared_credits),
            points: price(record.points, is_spared_points),
            currency,
            badge: Some(self.house.events.badge.clone()),
        };
        let rank = account.rank.clone();
        let is_inside = guest.stay().is_some_and(|stay| stay.room == wish.room);
        let is_gone = self.deleted.contains(&wish.room);
        let sent = (
            cut(trim(&wish.title), LONGEST_TITLE).to_owned(),
            cut(trim(&wish.text), LONGEST_TEXT).to_owned(),
        );
        let (title, title_mutes) = self.editor.reword(&sent.0);
        let (text, text_mutes) = self.editor.reword(&sent.1);
        let shown = (title, text);
        (hosting.title, hosting.text) = shown.clone();
        if let Some(guest) = self.guest_mut(id) {
            guest.is_buying = true;
        }
        let (user, at) = (hosting.user, now.seconds());
        self.ask_then(
            MOVABLES,
            move |store| {
                let found = store.room(hosting.room, user, at)?;
                let Some((room, standing)) = found.filter(|_| !is_gone) else {
                    return Ok(None);
                };
                let rights = standing.rights(&room, &rank);
                if !may_host(&room, standing, rights, is_inside) {
                    return Ok(None);
                }
                Ok(Some((store.host(&hosting, at)?, Box::new(room))))
            },
            move |hotel, granted: Granted, now| {
                if let Some(guest) = hotel.guest_called(user) {
                    guest.is_buying = false;
                }
                let is_heard = matches!(granted, Ok(Some(_)));
                let mutes = title_mutes.into_iter().chain(text_mutes);
                if is_heard {
                    hotel.mute_for_words(id, mutes, now);
                }
                hotel.event_bought(id, granted, (&sent, &shown), now);
            },
        );
    }

    fn event_bought(
        &mut self,
        id: ConnectionId,
        granted: Granted,
        (sent, shown): (&Texts, &Texts),
        now: Moment,
    ) {
        let done = granted.unwrap_or_else(|error| {
            tracing::error!(%error, "an event is not sold");
            None
        });
        let Some((
            Hosted::Done {
                event,
                is_new,
                paid,
                badge,
            },
            room,
        )) = done
        else {
            return self.tell(id, notice::setback(Setback::Failure));
        };
        self.settle_price(id, paid);
        if is_new {
            self.tell_rewording(id, sent, shown);
        }
        self.tell(id, notice::done());
        self.event_is_on(&room, &event, now);
        self.tell_of_hosting(id, is_new.then_some(&event), badge.as_ref());
    }

    /// Something is on in a room from now on, or for longer. Whoever is there sees it.
    fn event_is_on(&mut self, room: &RoomRecord, event: &RoomEvent, now: Moment) {
        let Some(open) = self.open.get_mut(&room.id) else {
            return;
        };
        open.record.event = Some(event.clone());
        let packet = packet::on(&open.record, event, now.seconds());
        self.watch_event(event.until, now);
        self.tell_inside(room.id, &packet);
    }

    /// Tells the friends of somebody of an event that has begun, and themselves of the badge they have for it.
    fn tell_of_hosting(
        &mut self,
        id: ConnectionId,
        begun: Option<&RoomEvent>,
        badge: Option<&NewBadge>,
    ) {
        if let Some(event) = begun.filter(|event| !event.title.is_empty()) {
            self.tell_friends_of(id, self.house.events.tells_friends, |user| {
                friend_packet::hosts(user, &event.title)
            });
        }
        if let Some(badge) = badge {
            let received = self.texts.say(
                "commands.generic.cmd_badge.received",
                "Yahoooo! You've received a badge!",
            );
            self.badge_here(id, badge, "");
            self.tell(id, things_are_new(&[(BADGE, vec![badge.id])]));
            self.tell(id, notice::badge_notice(&badge.code, &received));
        }
    }

    /// A box has something be on in a room, unless something is. Nobody there hears of it, as in the emulator.
    pub(super) fn advertise(&mut self, room: i32, advert: &Advert, now: Moment) {
        if self.has_event(room, now) {
            return;
        }
        let Some(open) = self.open.get_mut(&room) else {
            return;
        };
        let since = now.seconds();
        let event = RoomEvent {
            title: advert.title.clone(),
            text: advert.text.clone(),
            since,
            until: since.saturating_add(LASTS),
            category: advert.category,
        };
        open.record.event = Some(event.clone());
        self.watch_event(event.until, now);
        self.desk
            .note(MOVABLES, "what a box has on in a room", move |store| {
                store.advertise(room, &event)
            });
    }

    fn tell_inside(&self, room: i32, packet: &Result<Packet, WriteError>) {
        self.tell_each(self.people_in(room), packet);
        self.show_viewers(room, packet);
    }

    /// Somebody changes what is said of an event.
    pub(super) fn change_event(
        &mut self,
        id: ConnectionId,
        (room, standing): (&RoomRecord, Standing),
        (title, text): (&str, &str),
        now: Moment,
    ) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let is_inside = guest.stay().is_some_and(|stay| stay.room == room.id);
        let rights = standing.rights(room, &guest.account.rank);
        let Some(open) = self.open.get(&room.id) else {
            return self.tell(id, packet::may_not(Hitch::NotInARoom));
        };
        if !may_change(standing, rights, is_inside) {
            return self.tell(id, packet::may_not(Hitch::NotTheirs));
        }
        let Some(mut event) = open.record.event.clone() else {
            if is_inside {
                self.tell(id, packet::over());
            }
            return;
        };
        let sent = (
            renamed(title, &event.title),
            changed(text, &event.text, LONGEST_TEXT),
        );
        let shown = self.reword_event(id, &sent, now);
        self.tell_rewording(id, &sent, &shown);
        (event.title, event.text) = shown;
        let written = event.clone();
        let number = room.id;
        self.desk
            .note(MOVABLES, "what is said of an event", move |store| {
                store.change_event(number, &written)
            });
        self.event_is_on(room, &event, now);
    }

    /// Somebody ends the event in the room they are in.
    fn end_event(&mut self, id: ConnectionId, room: i32, now: Moment) {
        let stay = self.guest(id).and_then(|guest| guest.stay());
        let Some(stay) = stay.filter(|stay| stay.room == room) else {
            return;
        };
        if !may_change(stay.standing, stay.rights, true) {
            return;
        }
        let open = self.open.get_mut(&room);
        let Some(mut event) = open.and_then(|open| open.record.event.take()) else {
            return self.tell(id, packet::over());
        };
        let was_on = event.is_on(now.seconds());
        event.until = event.until.min(now.seconds());
        self.desk
            .note(MOVABLES, "that an event is over", move |store| {
                store.change_event(room, &event)?;
                store.mark_event_over(room)
            });
        if was_on {
            self.tell_inside(room, &packet::over());
        } else {
            self.tell(id, packet::over());
        }
    }

    /// Has the hotel look when an event is over.
    pub(super) fn watch_event(&mut self, until: i64, now: Moment) {
        let left = until
            .saturating_mul(1000)
            .saturating_sub(now.millis)
            .max(0)
            .unsigned_abs();
        let at = now.instant.checked_add(Duration::from_millis(left));
        self.events_at = self.events_at.into_iter().chain(at).min();
    }

    /// The events whose time is up are over.
    pub(super) fn close_events(&mut self, now: Moment) {
        if self.events_at.is_none_or(|at| at > Instant::now()) {
            return;
        }
        self.events_at = None;
        let mut over = Vec::new();
        let mut next: Option<i64> = None;
        for (&room, open) in &mut self.open {
            let Some(until) = open.record.event.as_ref().map(|event| event.until) else {
                continue;
            };
            if until > now.seconds() {
                next = Some(next.map_or(until, |next| next.min(until)));
            } else {
                open.record.event = None;
                over.push(room);
            }
        }
        if let Some(until) = next {
            self.watch_event(until, now);
        }
        for room in over {
            self.tell_inside(room, &packet::over());
            self.desk
                .note(MOVABLES, "that an event is over", move |store| {
                    store.mark_event_over(room)
                });
        }
    }

    /// A website has there be an event in a room, or has it go on for longer.
    pub(super) fn host_for_site(&mut self, by: Waiting, ordered: &Hosting, now: Moment) {
        if !self.is_kind_of_event(ordered.category) {
            return by.tell(Reply::refused("invalid category"));
        }
        let (user, room) = (ordered.user, ordered.room);
        let id = self.connections.get(&user).copied();
        let (title, title_mutes) = self.editor.reword(&ordered.title);
        let (text, text_mutes) = self.editor.reword(&ordered.text);
        let hosting = Hosting {
            title,
            text,
            badge: id.is_some().then(|| self.house.events.badge.clone()),
            ..ordered.clone()
        };
        let is_gone = self.deleted.contains(&room);
        let at = now.seconds();
        self.ask_for_site(
            by,
            (
                MOVABLES,
                Reply::new(Outcome::Failed, "failed to give room ad"),
            ),
            move |store| {
                if id.is_none() && !super::rcon::is_somebody(store, user) {
                    return Ok(Err(Reply::new(Outcome::NoUser, "user not found")));
                }
                let found = store.room(room, user, at)?;
                let Some((record, standing)) = found.filter(|_| !is_gone) else {
                    return Ok(Err(Reply::no_room()));
                };
                if !standing.is_owner && !standing.has_rights {
                    return Ok(Err(Reply::refused("user has no rights in the room")));
                }
                Ok(Ok((store.host(&hosting, at)?, record)))
            },
            move |hotel, (hosted, record), now| {
                let Hosted::Done {
                    event,
                    is_new,
                    badge,
                    ..
                } = hosted
                else {
                    return Reply::new(Outcome::Failed, "failed to give room ad");
                };
                hotel.event_is_on(&record, &event, now);
                let id = id.and_then(|_| hotel.connections.get(&user).copied());
                if let Some(id) = id {
                    hotel.mute_for_words(id, title_mutes.into_iter().chain(text_mutes), now);
                    hotel.tell_of_hosting(id, is_new.then_some(&event), badge.as_ref());
                }
                Reply::done_to(id.is_some())
            },
        );
    }
}
