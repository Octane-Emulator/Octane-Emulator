//! Beginning a trade, what is put on the table, and seeing it through.

use std::time::Instant;

use octane_game::furniture::Nature;
use octane_game::{Command, Encounter, ItemId, Rights};
use octane_net::ConnectionId;
use octane_protocol::{Packet, WriteError};

use super::ledger::MOVABLES;
use super::promises::handed_on;
use super::{Hotel, Message, Moment};
use crate::account::packet::{may_trade, user_data};
use crate::furniture::packet::{items_are_new, out_of_date};
use crate::purse::{Currency, Verdict, Worth};
use crate::session::TradeRequest;
use crate::store::StoreError;
use crate::trade::packet::{self, Why};
use crate::trade::{Deal, Ending, MOST_OFFERED, Obstacle, Offer, Party, Side, Trade};

/// Whether somebody with these rights counts as in charge of the room. A member of its group does not.
const fn controls(rights: Rights) -> bool {
    !matches!(rights, Rights::None | Rights::GroupMember)
}

impl Hotel {
    pub(super) fn see_to_trade(&mut self, id: ConnectionId, request: TradeRequest, now: Moment) {
        match request {
            TradeRequest::Begin(unit) => {
                if unit >= 0 {
                    self.act(id, |visit| Command::Meet(visit, unit));
                }
            }
            TradeRequest::Offer(items) => self.offer(id, &items),
            TradeRequest::TakeBack(item) => self.take_back(id, item),
            TradeRequest::Accept(accepts) => self.accept_trade(id, accepts),
            TradeRequest::Confirm => self.confirm(id, now),
            TradeRequest::CallOff => self.stop_trading(id),
        }
    }

    /// Whether somebody is trading.
    pub(super) fn is_trading(&self, user: i32) -> bool {
        self.trades.iter().any(|trade| trade.side(user).is_some())
    }

    /// The trade somebody is in who is on this connection, and which user they are, as long as it is
    /// not settled.
    fn trade_of(&mut self, id: ConnectionId) -> Option<(&mut Trade, i32)> {
        let user = self.guest(id)?.account.id;
        let mut trades = self.trades.iter_mut();
        let trade = trades.find(|trade| !trade.is_settled && trade.side(user).is_some())?;
        Some((trade, user))
    }

    /// Tells both the same.
    fn tell_both(&self, trade: &Trade, packet: &Result<Packet, WriteError>) {
        let sides = trade.sides.iter();
        let ids = sides.filter_map(|side| self.connections.get(&side.user).copied());
        self.tell_each(ids, packet);
    }

    /// Somebody wants to trade with somebody, and the room says who that is.
    pub(super) fn met(&mut self, by: Encounter, other: Option<Encounter>, now: Moment) {
        let Some((id, room)) = self
            .visits
            .get(&by.visit)
            .map(|visit| (visit.id, visit.room))
        else {
            return;
        };
        let other_id = other.and_then(|other| Some(self.visits.get(&other.visit)?.id));
        let Some(me) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let care = &self.house.trading;
        let refuse = |why, name: &str| self.tell(id, packet::cannot_begin(why, name));

        if !me.rank.holds("acc_trade_anywhere") {
            if !care.is_open || self.closes_at.is_some() {
                return refuse(Obstacle::HotelForbids, "");
            }
            let mode = self
                .open
                .get(&room)
                .map_or(0, |open| open.record.trade_mode);
            let is_allowed = match mode {
                1 => controls(by.rights) || other.is_some_and(|other| controls(other.rights)),
                2 => true,
                _ => false,
            };
            if !is_allowed {
                return refuse(Obstacle::RoomForbids, "");
            }
        }
        let (Some(other), Some(other_id)) = (other, other_id) else {
            return;
        };
        let Some(them) = self.guest(other_id).map(|guest| &guest.account) else {
            return;
        };
        let has_blocked = care.minds_blocks && them.chat.blocked.contains(&me.id);
        if them.chat.ignored.contains(&me.id) || has_blocked {
            return refuse(Obstacle::OtherNotAllowed, &them.name);
        }
        if self.is_trading(me.id) {
            return refuse(Obstacle::Busy, "");
        }
        if !may_trade(me, &self.house) {
            return refuse(Obstacle::NotAllowed, "");
        }
        if self.is_trading(them.id) {
            return refuse(Obstacle::OtherBusy, &them.name);
        }
        if !may_trade(them, &self.house) {
            return refuse(Obstacle::OtherNotAllowed, &them.name);
        }

        let sides = [
            Side::new(me.id, by.visit, by.unit),
            Side::new(them.id, other.visit, other.unit),
        ];
        let pause = care.pause;
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        if now.instant.saturating_duration_since(guest.traded_at) <= pause {
            let text = self.texts.say(
                "trade.start.cooldown",
                "Please wait a few seconds before you start another trade.",
            );
            return self.notify(id, text);
        }
        guest.traded_at = now.instant;
        self.begin(Trade {
            room,
            sides,
            is_settled: false,
        });
    }

    fn begin(&mut self, trade: Trade) {
        for side in &trade.sides {
            if let Some(guest) = self.guest_called(side.user) {
                guest.trade_ended = None;
            }
        }
        self.show_trading(&trade, true);
        self.tell_both(&trade, &packet::begun(&trade));
        self.trades.push(trade);
    }

    /// Tells somebody who is back after their line had dropped how their trade stands by now: the other may have changed
    /// everything about it, and what they were told meanwhile is lost.
    ///
    /// It is told from the beginning, as whoever opened the page anew knows of no trade, nor who they are. If the
    /// database is at it already, they are told what comes of it in a moment.
    pub(super) fn recall_trade(&mut self, id: ConnectionId) {
        if let Some((trade, user)) = self.trade_of(id) {
            // They are asked once more, so what they said before counts no longer.
            if let Some(side) = trade.side_mut(user) {
                side.has_confirmed = false;
            }
            let trade = trade.clone();
            if let Some(guest) = self.guest(id) {
                self.tell(id, user_data(&guest.account, &self.house));
            }
            self.tell(id, packet::begun(&trade));
            self.tell(id, packet::offers(&trade));
            for side in trade.sides.iter().filter(|side| side.has_accepted) {
                self.tell(id, packet::accepted(side));
            }
            if trade.sides.iter().all(|side| side.has_accepted) {
                self.tell(id, packet::confirm());
            }
        } else if let Some(ended) = self
            .guest_mut(id)
            .and_then(|guest| guest.trade_ended.as_mut())
        {
            // This line may drop as well before they hear it, so it is kept until they are known to have.
            *ended = Ending::told(ended.said.clone(), Instant::now());
            let said = ended.said.clone();
            self.tell(id, Ok(said));
            self.tell(id, out_of_date());
        }
    }

    /// Keeps how a trade has ended, for whoever of the two may not have heard it.
    fn remember_end(&mut self, trade: &Trade, said: &Result<Packet, WriteError>) {
        let Ok(said) = said else { return };
        for side in &trade.sides {
            let ended = Ending::told(said.clone(), Instant::now());
            match self.guest_called(side.user) {
                Some(guest) => guest.trade_ended = Some(ended),
                None => self.keep_ending(side.user, ended),
            }
        }
    }

    /// Has the room see that two are trading, or are not any more.
    fn show_trading(&self, trade: &Trade, is_trading: bool) {
        for side in &trade.sides {
            self.tell_room(trade.room, Command::Trade(side.visit, is_trading));
        }
    }

    /// Somebody puts things on the table: all of them, or none when any cannot be traded.
    fn offer(&mut self, id: ConnectionId, items: &[ItemId]) {
        let (catalogue, money) = (&self.catalogue, &self.house.money);
        let pays_out = self.house.trading.pays_out_credits;
        let Some(guest) = self
            .sessions
            .get_mut(&id)
            .and_then(|session| session.guest())
        else {
            return;
        };
        let user = guest.account.id;
        let mut trades = self.trades.iter_mut();
        let trade = trades.find(|trade| !trade.is_settled && trade.side(user).is_some());
        let Some((trade, visit)) =
            trade.and_then(|trade| Some((trade.side(user)?.visit, trade)).map(|(v, t)| (t, v)))
        else {
            return;
        };

        let offers = items.iter().map(|&id| {
            // It is only on loan when it is rented.
            let item = guest
                .furniture
                .find(id)
                .filter(|item| item.rented_for < 0)?;
            let article = catalogue.article(item.definition.id)?;
            let pays_out = pays_out && item.chest.is_none();
            let worth = pays_out.then(|| Worth::of(&item.definition.name, money));
            let credits = worth
                .flatten()
                .filter(|worth| worth.currency == Currency::CREDITS);
            article.is_tradable.then(|| Offer {
                item: item.clone(),
                article: article.clone(),
                credits: credits.map_or(0, |worth| worth.amount),
            })
        });
        let Some(offers) = offers.collect::<Option<Vec<Offer>>>() else {
            return;
        };
        let Some(side) = trade.side_mut(user) else {
            return;
        };
        let room_left = MOST_OFFERED.saturating_sub(side.offers.len());
        if offers.is_empty() || (offers.len() == 1 && room_left == 0) {
            return;
        }
        let lay_there = side.offers.len();
        for offer in offers.into_iter().take(room_left) {
            // It stays with them, but can go nowhere else.
            if guest.furniture.send(offer.item.id, visit).is_some() {
                side.offers.push(offer);
            }
        }
        let told = packet::offers(trade);
        if told.is_err() {
            // Nobody may agree to what cannot be shown to them, so none of it is taken, and whoever offers it sees that.
            if let Some(side) = trade.side_mut(user) {
                for offer in side.offers.split_off(lay_there) {
                    guest.furniture.keep(offer.item.id);
                }
            }
            let left = packet::offers(trade);
            return self.tell(id, left);
        }
        trade.reconsider();
        let trade = trade.clone();
        self.tell_both(&trade, &told);
    }

    /// Somebody takes something off the table, which they can until they accept.
    fn take_back(&mut self, id: ConnectionId, item: ItemId) {
        let Some((trade, user)) = self.trade_of(id) else {
            return;
        };
        let Some(side) = trade.side_mut(user) else {
            return;
        };
        if side.has_accepted || !side.offers(item) {
            return;
        }
        side.offers.retain(|offer| offer.item.id != item);
        trade.reconsider();
        let trade = trade.clone();
        if let Some(guest) = self.guest_mut(id) {
            guest.furniture.keep(item);
        }
        self.tell_both(&trade, &packet::offers(&trade));
    }

    fn accept_trade(&mut self, id: ConnectionId, accepts: bool) {
        let Some((trade, user)) = self.trade_of(id) else {
            return;
        };
        // Whoever has confirmed did so to what stood then. A client says that it is all open again, and asks once more.
        trade.ask_again();
        let Some(side) = trade.side_mut(user) else {
            return;
        };
        side.has_accepted = accepts;
        let told = packet::accepted(side);
        let trade = trade.clone();
        self.tell_both(&trade, &told);
        if trade.sides.iter().all(|side| side.has_accepted) {
            self.tell_both(&trade, &packet::confirm());
        }
    }

    fn confirm(&mut self, id: ConnectionId, now: Moment) {
        let Some((trade, user)) = self.trade_of(id) else {
            return;
        };
        if trade.side(user).is_none_or(|side| !side.has_accepted) {
            return;
        }
        // Either of them may have lost the right to while they were at it.
        let users = trade.sides.each_ref().map(|side| side.user);
        let may = |user| {
            let guest = self.connections.get(user).and_then(|&id| self.guest(id));
            guest.is_none_or(|guest| may_trade(&guest.account, &self.house))
        };
        if !users.iter().all(may) {
            return self.stop_trading(id);
        }

        let Some((trade, user)) = self.trade_of(id) else {
            return;
        };
        let Some(side) = trade.side_mut(user) else {
            return;
        };
        side.has_confirmed = true;
        let told = packet::accepted(side);
        trade.is_settled = trade.sides.iter().all(|side| side.has_confirmed);
        let trade = trade.clone();
        self.tell_both(&trade, &told);
        if trade.is_settled {
            self.settle(trade, now);
        }
    }

    /// Has the database see through what two have settled.
    fn settle(&mut self, mut trade: Trade, now: Moment) {
        // From here on it is nobody's until the database has said whose it is.
        for side in &mut trade.sides {
            if let Some(guest) = self.guest_called(side.user) {
                for offer in &mut side.offers {
                    guest.furniture.keep(offer.item.id);
                    // Something about it may have changed since it was put on the table.
                    if let Some(item) = guest.furniture.discard(offer.item.id) {
                        offer.item = item;
                    }
                }
            }
        }
        let logged_at = self.house.trading.is_logged.then(|| now.seconds());
        let Some(deal) = self.deal(&trade, logged_at) else {
            return self.traded(&trade, Ok(Verdict::Refused(0)));
        };
        self.desk.ask(
            MOVABLES,
            move |store| store.trade(&deal),
            move |verdict| Message::Traded {
                trade: Box::new(trade),
                verdict,
            },
        );
    }

    /// What two have settled, for the database. `None` when somebody would have more credits by it
    /// than can be counted.
    fn deal(&self, trade: &Trade, logged_at: Option<i64>) -> Option<Deal> {
        let party = |side: &Side, other: &Side| {
            let session = self.sessions.get(self.connections.get(&side.user)?)?;
            let gives = side.offers.iter();
            Some(Party {
                user: side.user,
                address: session.caller.address,
                gives: gives
                    .map(|offer| (offer.item.id.get(), offer.credits))
                    .collect(),
                credits: other.credits()?,
            })
        };
        let [one, two] = &trade.sides;
        Some(Deal {
            parties: [party(one, two)?, party(two, one)?],
            logged_at,
        })
    }

    /// A trade is over, one way or the other.
    pub(super) fn traded(&mut self, trade: &Trade, verdict: Result<Verdict, StoreError>) {
        let [one, two] = &trade.sides;
        self.trades
            .retain(|open| !(open.is_settled && open.sides[0].user == one.user));
        self.remember_end(trade, &packet::window_closed());
        let lines = match verdict {
            Ok(Verdict::Done(lines)) => lines,
            refused => {
                if let Err(error) = refused {
                    tracing::error!(%error, one = one.user, two = two.user, "a trade came to nothing");
                }
                // The client is told the number of the unit here, and not of the user.
                self.tell_both(trade, &packet::stopped(one.unit, Why::NotThere));
                self.hand_back(trade);
                self.show_trading(trade, false);
                self.tell_both(trade, &packet::window_closed());
                return;
            }
        };

        let mut lines = lines.iter();
        for (side, other) in [(one, two), (two, one)] {
            if other.credits().is_some_and(|credits| credits > 0)
                && let Some(line) = lines.next()
            {
                if let Some(guest) = self.guest_called(side.user) {
                    guest.account.purse.settle(Currency::CREDITS, line);
                }
                self.tell_balance(side.user, Currency::CREDITS, line.after);
            }
        }
        for (side, other) in [(one, two), (two, one)] {
            self.receive(side, other);
        }
        self.tell_both(trade, &out_of_date());
        self.show_trading(trade, false);
        self.tell_both(trade, &packet::window_closed());
        self.tell_both(trade, &packet::over());
    }

    /// Somebody has what the other gave, as far as it is still furniture.
    fn receive(&mut self, side: &Side, from: &Side) {
        let Some(session) = self.session_of(side.user) else {
            return;
        };
        let given = from.offers.iter().filter(|offer| offer.credits == 0);
        let given: Vec<ItemId> = given.map(|offer| offer.item.id).collect();
        session.send(items_are_new(given.iter().copied()));
        let Some(guest) = session.guest() else {
            return;
        };
        for offer in &side.offers {
            guest.furniture.remove(offer.item.id);
        }
        let owner = octane_game::furniture::Owner {
            id: guest.account.id,
            name: guest.account.name.as_str().into(),
        };
        let mut statues = Vec::new();
        for offer in from.offers.iter().filter(|offer| offer.credits == 0) {
            let mut item = offer.item.clone();
            item.owner = owner.clone();
            if item.definition.kind.nature == Nature::Promise {
                let anew = handed_on(&item);
                if let Some(state) = &anew {
                    item.state.clone_from(state);
                }
                statues.push((item.id.get(), anew));
            }
            guest.furniture.add(item);
        }
        for (id, anew) in statues {
            self.desk
                .note(MOVABLES, "that a promise is over", move |store| {
                    store.hand_on_promise(id, anew.as_deref())
                });
        }
    }

    /// Everybody has what they offered again, which was nobody's while the database was at it. What was only on the table never
    /// left them, and is as it is now and not as it was when they put it there.
    fn hand_back(&mut self, trade: &Trade) {
        for side in &trade.sides {
            if side.offers.is_empty() {
                continue;
            }
            if let Some(session) = self.session_of(side.user) {
                session.send(out_of_date());
                if let Some(guest) = session.guest() {
                    for offer in &side.offers {
                        if trade.is_settled {
                            guest.furniture.add(offer.item.clone());
                        } else {
                            guest.furniture.keep(offer.item.id);
                        }
                    }
                }
            }
        }
    }

    /// Whoever is on a connection calls off the trade they are in, or walks out on it.
    pub(super) fn stop_trading(&mut self, id: ConnectionId) {
        let Some((trade, user)) = self.trade_of(id) else {
            return;
        };
        let mut trade = trade.clone();
        self.trades.retain(|open| open.side(user).is_none());
        self.show_trading(&trade, false);
        self.hand_back(&trade);
        trade.reconsider();
        for side in &mut trade.sides {
            side.offers.clear();
        }
        self.tell_both(&trade, &packet::offers(&trade));
        let stopped = packet::stopped(user, Why::CalledOff);
        self.tell_both(&trade, &stopped);
        self.remember_end(&trade, &stopped);
    }
}
