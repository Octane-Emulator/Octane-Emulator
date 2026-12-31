//! People who are new: the tour, the gift after it, what they begin with, and where their mail goes.

use octane_net::ConnectionId;

use super::entrance::key;
use super::ledger::MOVABLES;
use super::{Hotel, Moment};
use crate::account::packet::home;
use crate::bundle::{Sale, Sold};
use crate::command::packet::forward;
use crate::effect::packet::follow;
use crate::navigator::trim;
use crate::newcomer::records::NewcomerRecords;
use crate::newcomer::{LOBBIES, MOST_TEMPLATES, Mistake, Starter, Tour, address, packet, pointer};
use crate::pet::Fauna;
use crate::purse::Currency;
use crate::session::{Guest, NewcomerRequest};
use crate::shop::{Good, Receipt};
use crate::store::{Store, StoreError};

/// What is made of a gift.
enum Made {
    Things(Box<Receipt>),
    Room(i32),
    Nothing,
}

/// What a gift is made from.
enum Making {
    Thing(i32),
    Room(Box<Sale>),
    Nothing,
}

impl Making {
    /// Gives somebody this, unless they have had a gift. `None` when they have. If it cannot be made they have not had it.
    fn claim(
        self,
        store: &dyn Store,
        user: i32,
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Made>, StoreError> {
        if !store.claim_starter_gift(user)? {
            return Ok(None);
        }
        let made = self.make(store, user, fauna, now);
        if !matches!(made, Ok(Made::Things(_) | Made::Room(_))) {
            store.return_starter_gift(user)?;
        }
        made.map(Some)
    }

    fn make(
        self,
        store: &dyn Store,
        user: i32,
        fauna: &Fauna,
        now: i64,
    ) -> Result<Made, StoreError> {
        Ok(match self {
            Self::Thing(article) => {
                let good = Good::piece(article, String::new());
                store
                    .hand_goods(user, &[good], fauna, now)?
                    .map_or(Made::Nothing, |receipt| Made::Things(Box::new(receipt)))
            }
            Self::Room(sale) => match store.buy_room(&sale)? {
                Sold::Done { room, .. } => Made::Room(room),
                other => {
                    tracing::warn!(user, ?other, "a room that is a gift is not given");
                    Made::Nothing
                }
            },
            Self::Nothing => Made::Nothing,
        })
    }
}

impl Hotel {
    /// The client of somebody who is new asks something.
    pub(super) fn help_newcomer(
        &mut self,
        id: ConnectionId,
        request: NewcomerRequest,
        now: Moment,
    ) {
        match request {
            NewcomerRequest::GoOn => self.go_on_with_tour(id, now),
            NewcomerRequest::NeverAgain => {
                self.change_tour(id, |tour| {
                    tour.end();
                    tour.is_rewarded = true;
                });
            }
            NewcomerRequest::Pick(place) => self.pick_starter_gift(id, place),
            NewcomerRequest::Begin(template) => self.begin_with(id, template),
            NewcomerRequest::Address => self.tell_address(id),
            NewcomerRequest::SayAddress(text) => self.hear_address(id, text),
        }
    }

    /// Somebody has come in. Whatever there is for new people is held out to them.
    pub(super) fn receive_newcomer(&self, id: ConnectionId) {
        let Some(guest) = self.guest(id) else { return };
        let care = self.house.newcomers;
        let (user, is_new) = (guest.account.id, guest.account.is_new);
        if !guest.account.tour.is_rewarded && care.gives_gifts {
            self.tell(id, packet::not_through());
        }
        if !care.asks_at_first {
            return;
        }
        self.ask_then(
            key(user),
            move |store| {
                if !store.has_yet_to_begin(user, is_new)? {
                    return Ok(None);
                }
                let mut rooms = store.templates()?;
                rooms.truncate(MOST_TEMPLATES);
                Ok(Some(rooms))
            },
            move |hotel, rooms, _| match rooms {
                Ok(Some(rooms)) => hotel.tell(id, packet::beginning(&rooms)),
                Ok(None) => {}
                Err(error) => {
                    tracing::error!(user, %error, "nobody can say whether somebody has begun");
                }
            },
        );
    }

    fn change_tour<T>(
        &mut self,
        id: ConnectionId,
        change: impl FnOnce(&mut Tour) -> T,
    ) -> Option<T> {
        let guest = self.guest_mut(id)?;
        let result = change(&mut guest.account.tour);
        let (user, tour) = (guest.account.id, guest.account.tour);
        self.write_tour(user, tour);
        Some(result)
    }

    /// Has the database write down how far somebody is with the tour.
    fn write_tour(&self, user: i32, tour: Tour) {
        self.desk
            .note(key(user), "how far a tour is", move |store| {
                store.toured(user, tour)
            });
    }

    /// Has the database write down that they are in the middle of the tour, if something of it is on their screen.
    pub(super) fn write_tour_of(&self, id: ConnectionId) {
        let guest = self.guest(id).filter(|guest| guest.account.tour.is_shown);
        if let Some(guest) = guest {
            self.write_tour(guest.account.id, guest.account.tour);
        }
    }

    /// The next of what there is to see, and then the gift.
    fn go_on_with_tour(&mut self, id: ConnectionId, now: Moment) {
        let Some(step) = self.change_tour(id, Tour::go_on) else {
            return;
        };
        if let Some((sight, step)) = step {
            let words = self.texts.say(&format!("nux.step.{step}"), "");
            self.tell(id, follow(&pointer(sight, &words)));
            return;
        }
        let Some(guest) = self.guest(id) else { return };
        let user = guest.account.id;
        if guest.account.tour.is_rewarded || !self.house.newcomers.gives_gifts {
            return self.is_through(id, now);
        }
        self.ask_then(
            key(user),
            NewcomerRecords::starter_gifts,
            move |hotel, gifts, now| match gifts {
                Ok(gifts) if !gifts.is_empty() => hotel.tell(id, packet::gifts(&gifts)),
                Ok(_) => hotel.is_through(id, now),
                Err(error) => tracing::error!(user, %error, "nobody can say what gifts there are"),
            },
        );
    }

    /// Nothing is left of the tour, and they can go and meet others.
    fn is_through(&mut self, id: ConnectionId, now: Moment) {
        self.change_tour(id, |tour| tour.is_rewarded = true);
        self.hold_out_lobbies(id, now);
    }

    fn hold_out_lobbies(&self, id: ConnectionId, now: Moment) {
        let is_new = |guest: &Guest| {
            let (account, at) = (&guest.account, now.seconds());
            let care = self.house.newcomers;
            care.novelty(account.joined, at, account.tour.is_through()) != 0
        };
        if self.guest(id).is_some_and(is_new) {
            self.tell(id, follow(LOBBIES));
        }
    }

    fn pick_starter_gift(&self, id: ConnectionId, place: i32) {
        let Some(guest) = self.guest(id) else { return };
        let user = guest.account.id;
        if guest.account.tour.is_rewarded || !self.house.newcomers.gives_gifts {
            return;
        }
        let Ok(place) = usize::try_from(place) else {
            return;
        };
        self.ask_then(
            key(user),
            NewcomerRecords::starter_gifts,
            move |hotel, gifts, now| match gifts {
                Ok(gifts) => {
                    if let Some(gift) = gifts.into_iter().nth(place) {
                        hotel.give_starter(id, gift.what, now);
                    }
                }
                Err(error) => tracing::error!(user, %error, "nobody can say what gifts there are"),
            },
        );
    }

    fn give_starter(&mut self, id: ConnectionId, what: Starter, now: Moment) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let tour = &mut guest.account.tour;
        if tour.is_rewarded || tour.has_chosen {
            return;
        }
        // The first they choose is what they get. Rooms take longer over writing down what is in them the one time than the
        // other, so what is chosen after it could be made before it.
        tour.has_chosen = true;
        let Some(guest) = self.guest(id) else { return };
        let account = &guest.account;
        let user = account.id;
        let making = match what {
            Starter::Piece(name) => self
                .catalogue
                .called(&name)
                .map_or(Making::Nothing, |piece| Making::Thing(piece.definition.id)),
            Starter::Room(number) => trim(&number).parse().map_or(Making::Nothing, |room: i32| {
                Making::Room(Box::new(Sale {
                    user,
                    name: account.name.clone(),
                    room,
                    most: self.house.estate.rooms_for(account, now.seconds()),
                    credits: 0,
                    points: 0,
                    currency: Currency::CREDITS,
                    is_spared_credits: true,
                    is_spared_points: true,
                    has_bots: self.house.shop.rooms_have_bots,
                    badges: Vec::new(),
                }))
            }),
        };
        if let Making::Room(sale) = &making {
            let room = sale.room;
            return self.once_written_down(room, move |hotel, now| {
                hotel.make_starter(user, making, now);
            });
        }
        self.make_starter(user, making, now);
    }

    fn make_starter(&self, user: i32, making: Making, now: Moment) {
        let (fauna, at) = (self.fauna.clone(), now.seconds());
        self.ask_then(
            MOVABLES,
            move |store| making.claim(store, user, &fauna, at),
            move |hotel, made, now| {
                let Some(id) = hotel.here(user) else { return };
                let has_had_one = matches!(made, Ok(None | Some(Made::Things(_) | Made::Room(_))));
                if let Some(guest) = hotel.guest_mut(id) {
                    let tour = &mut guest.account.tour;
                    tour.is_rewarded = has_had_one;
                    // They can choose another.
                    tour.has_chosen = has_had_one;
                }
                match made {
                    Ok(Some(made)) => {
                        match made {
                            Made::Things(receipt) => hotel.hand_present(id, *receipt, now),
                            Made::Room(room) => hotel.tell(id, forward(room)),
                            Made::Nothing => {}
                        }
                        hotel.hold_out_lobbies(id, now);
                    }
                    Ok(None) => {}
                    Err(error) => tracing::error!(user, %error, "a gift is not given"),
                }
            },
        );
    }

    /// Somebody has said what they want to begin with.
    fn begin_with(&self, id: ConnectionId, template: i32) {
        let Some(guest) = self.guest(id) else { return };
        if !self.house.newcomers.asks_at_first {
            return;
        }
        let (user, name) = (guest.account.id, guest.account.name.clone());
        self.ask_then(
            key(user),
            move |store| store.begin(user, &name, template),
            move |hotel, room, _| match room {
                Ok(Some(room)) => {
                    if let Some(guest) = hotel.guest_mut(id) {
                        guest.account.home_room = room;
                    }
                    hotel.tell(id, home(room, 0));
                    hotel.tell(id, forward(room));
                }
                Ok(None) => {}
                Err(error) => tracing::error!(user, %error, "somebody has no room to begin with"),
            },
        );
    }

    fn tell_address(&self, id: ConnectionId) {
        let Some(guest) = self.guest(id) else { return };
        let user = guest.account.id;
        let can_change = self.house.newcomers.mail.can_change;
        self.ask_then(
            key(user),
            move |store| store.address_of(user),
            move |hotel, known, _| match known {
                Ok((address, is_verified)) => {
                    hotel.tell(id, packet::address(&address, is_verified, can_change));
                }
                Err(error) => tracing::error!(user, %error, "nobody can say where mail goes"),
            },
        );
    }

    fn hear_address(&self, id: ConnectionId, text: String) {
        let Some(guest) = self.guest(id) else { return };
        let user = guest.account.id;
        let care = self.house.newcomers.mail;
        self.ask_then(
            key(user),
            move |store| {
                let (old, is_verified) = store.address_of(user)?;
                let has_one = care.needs_password && !trim(&old).is_empty();
                if has_one || !care.can_change {
                    return Ok(vec![packet::address(&old, is_verified, false)]);
                }
                let taken = match address(&text) {
                    Err(mistake) => Err(mistake),
                    Ok(address) => match store.take_address(user, &address) {
                        Ok(true) => Ok(address),
                        Ok(false) => Err(Mistake::Taken),
                        Err(error) => {
                            tracing::error!(user, %error, "an address is not written down");
                            Err(Mistake::Taken)
                        }
                    },
                };
                Ok(match taken {
                    Ok(address) => {
                        let now = packet::address(&address, false, true);
                        vec![packet::address_said(None), now]
                    }
                    Err(mistake) => vec![packet::address_said(Some(mistake))],
                })
            },
            move |hotel, packets, _| match packets {
                Ok(packets) => {
                    for packet in packets {
                        hotel.tell(id, packet);
                    }
                }
                Err(error) => tracing::error!(user, %error, "nobody can say where mail goes"),
            },
        );
    }
}
