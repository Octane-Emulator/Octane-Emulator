//! What the club gives those who are in it: a gift every month, and something back on payday.

use octane_game::ItemId;
use octane_net::ConnectionId;

use super::entrance::key;
use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::club::payday::{Due, Payday, Payment};
use crate::club::{Choice, packet};
use crate::earnings::Category;
use crate::furniture::StoredItem;
use crate::furniture::packet::{items_are_new, out_of_date};
use crate::shop::notice::{self, Setback};
use crate::store::StoreError;

/// Something the database has to say of what the club gives.
#[derive(Debug)]
pub enum News {
    /// It is known what somebody has spent since the last payday.
    Spent {
        /// The connection of whoever asked.
        id: ConnectionId,
        /// How much.
        spent: Result<i32, StoreError>,
    },
    /// It has been payday.
    Held {
        /// When it is again.
        next: i64,
        /// Who has something coming.
        paid: Result<Vec<i32>, StoreError>,
    },
    /// Somebody has what they were owed.
    Fetched {
        /// Who.
        user: i32,
        /// What it was.
        payments: Result<Vec<Payment>, StoreError>,
    },
    /// Somebody has the gift they have chosen, or has had all they had coming.
    Given {
        /// Which, and who.
        choice: Choice,
        /// By which name they asked for it.
        asked: String,
        /// What was made for them.
        given: Result<Option<Vec<StoredItem>>, StoreError>,
    },
}

impl Hotel {
    /// Sees to somebody who has just come in, and may have something coming.
    pub(super) fn greet_member(&self, id: ConnectionId, now: Moment) {
        let payday = &self.house.payday;
        if !payday.is_held {
            return;
        }
        self.tell_gifts_wait(id, now);
        if let Some(guest) = self.guest(id).filter(|_| !payday.is_fetched) {
            self.fetch_paydays(guest.account.id);
        }
    }

    /// Tells somebody that there are gifts to choose, if there are and they may choose one.
    pub(super) fn tell_gifts_wait(&self, id: ConnectionId, now: Moment) {
        let Some(guest) = self.guest(id) else { return };
        let account = &guest.account;
        let gifts = account.club.gifts(now.seconds());
        let left = gifts.saturating_sub(account.club_gifts.into());
        if left > 0 && account.club.runs(now.seconds()) {
            self.tell(id, packet::gifts_wait(left));
        }
    }

    /// Tells somebody which gifts there are.
    pub(super) fn tell_gifts(&self, id: ConnectionId, now: Moment) {
        if let Some(guest) = self.guest(id) {
            self.tell(id, packet::gifts(self.counter(now), &guest.account));
        }
    }

    /// Somebody chooses a gift.
    pub(super) fn choose_gift(&self, id: ConnectionId, name: &str, now: Moment) {
        let Some(choice) = self.choice(id, name, now.seconds()) else {
            return self.tell(id, notice::setback(Setback::Failure));
        };
        let asked = name.to_owned();
        let wanted = choice.clone();
        self.desk.ask(
            MOVABLES,
            move |store| store.give_club_gift(&wanted),
            move |given| {
                Message::Member(News::Given {
                    choice,
                    asked,
                    given,
                })
            },
        );
    }

    /// What somebody chooses, if they may.
    fn choice(&self, id: ConnectionId, name: &str, now: i64) -> Option<Choice> {
        let account = &self.guest(id)?.account;
        let club = &account.club;
        let gifts = club.gifts(now);
        if name.is_empty() || !club.runs(now) || gifts <= account.club_gifts.into() {
            return None;
        }
        let offer = self.shop.club_gift(name)?;
        let after: i64 = offer.record.details.parse::<i32>().unwrap_or(0).into();
        if after > club.spent(now).div_euclid(crate::club::A_DAY) || offer.articles.is_empty() {
            return None;
        }
        Some(Choice {
            user: account.id,
            offer: offer.record.id,
            name: offer.record.name.clone(),
            articles: offer.articles.clone(),
            gifts,
            now,
        })
    }

    /// Something has become of what the club gives.
    pub(super) fn member_moved(&mut self, news: News, now: Moment) {
        match news {
            News::Spent { id, spent } => {
                let spent = spent.unwrap_or_else(|error| {
                    tracing::error!(%error, "what somebody has spent is not known");
                    0
                });
                self.tell_centre(id, spent, now);
            }
            News::Held { next, paid } => {
                self.is_payday = false;
                match paid {
                    Ok(paid) => {
                        self.house.payday.next = Some(next);
                        tracing::info!(people = paid.len(), next, "it was payday in the club");
                        let in_hotel = paid.into_iter();
                        for user in in_hotel.filter(|user| self.connections.contains_key(user)) {
                            if self.house.payday.is_fetched {
                                self.tell_of_earnings(user, Category::Payday, now);
                            } else {
                                self.fetch_paydays(user);
                            }
                        }
                    }
                    Err(error) => tracing::error!(%error, "there was no payday"),
                }
            }
            News::Fetched { user, payments } => match payments {
                Ok(payments) => self.paid(user, payments),
                Err(error) => tracing::error!(user, %error, "somebody is not paid by the club"),
            },
            News::Given {
                choice,
                asked,
                given,
            } => self.gift_given(&choice, &asked, given, now),
        }
    }

    fn gift_given(
        &mut self,
        choice: &Choice,
        asked: &str,
        given: Result<Option<Vec<StoredItem>>, StoreError>,
        now: Moment,
    ) {
        let Some(&id) = self.connections.get(&choice.user) else {
            return;
        };
        let given = given.unwrap_or_else(|error| {
            tracing::error!(user = choice.user, %error, "a gift of the club is not given");
            None
        });
        let Some(given) = given.filter(|given| !given.is_empty()) else {
            return self.tell(id, notice::setback(Setback::Failure));
        };
        let new: Vec<i32> = given.iter().map(|item| item.id).collect();
        let items = self.catalogue.items(given, now.seconds());
        self.studio.show(items.iter().map(|item| &item.definition));
        if let Some(guest) = self.guest_mut(id) {
            guest.account.club_gifts = guest.account.club_gifts.saturating_add(1);
            for item in items {
                guest.furniture.add(item);
            }
        }
        for item in new {
            self.tell(id, items_are_new([ItemId::new(item)].into_iter()));
        }
        let articles: Vec<_> = choice
            .articles
            .iter()
            .filter_map(|&article| self.catalogue.article(article))
            .collect();
        self.tell(id, packet::gift_taken(asked, &articles));
        self.tell(id, out_of_date());
        self.tell_gifts(id, now);
    }

    /// Somebody wants to know what they are due on the next payday.
    pub(super) fn look_at_centre(&self, id: ConnectionId, now: Moment) {
        let Some(guest) = self.guest(id) else { return };
        if !self.house.payday.is_held || !guest.account.club.is_open {
            return self.tell_centre(id, 0, now);
        }
        let user = guest.account.id;
        let payday = self.house.payday.clone();
        self.desk.ask(
            key(user),
            move |store| store.spent_since_payday(user, &payday),
            move |spent| Message::Member(News::Spent { id, spent }),
        );
    }

    fn tell_centre(&self, id: ConnectionId, spent: i32, now: Moment) {
        let Some(guest) = self.guest(id) else { return };
        let (club, payday) = (&guest.account.club, &self.house.payday);
        let due = if payday.is_held && club.is_open {
            payday.due(club.since, spent, now.seconds())
        } else {
            Due::default()
        };
        let packet = packet::centre(club, &due, payday, &self.house.timezone, now.seconds());
        self.tell(id, packet);
    }

    /// Holds payday, if it is time for that.
    pub(super) fn hold_payday(&mut self, now: Moment) {
        let (payday, now) = (&self.house.payday, now.seconds());
        let Some(today) = payday.next.filter(|next| *next < now) else {
            return;
        };
        if !payday.is_held || self.is_payday {
            return;
        }
        let payday = payday.clone();
        // Those that nobody held, with the hotel closed or an old date in its settings, are not made up for.
        let Some(next) = payday.first_after(today, now, &self.house.timezone) else {
            tracing::error!(
                every = payday.every,
                "there is no next payday, so there is none now"
            );
            self.house.payday.next = None;
            return;
        };
        let written = Payday::write(next, &self.house.timezone);
        self.is_payday = true;
        self.desk.ask(
            MOVABLES,
            move |store| store.hold_payday(&payday, &written, now),
            move |paid| Message::Member(News::Held { next, paid }),
        );
    }

    fn fetch_paydays(&self, user: i32) {
        self.desk.ask(
            MOVABLES,
            move |store| store.fetch_paydays(user),
            move |payments| Message::Member(News::Fetched { user, payments }),
        );
    }

    pub(super) fn paid(&mut self, user: i32, payments: Vec<Payment>) {
        for Payment { amount, booked } in payments {
            if let Some((currency, line)) = booked {
                if let Some(guest) = self.guest_called(user) {
                    guest.account.purse.settle(currency, &line);
                }
                self.tell_balance(user, currency, amount);
            }
            let text = self.texts.say(
                "subscriptions.hc.payday.message",
                "Woohoo HC Payday has arrived! You have received %amount% credits to your purse. Enjoy!",
            );
            if let Some(&id) = self.connections.get(&user) {
                self.put_before(id, &text.replace("%amount%", &amount.to_string()));
            }
        }
    }
}
