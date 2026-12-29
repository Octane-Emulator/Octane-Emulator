//! What people see who are in no room, for the hotel. See [`front`](crate::front).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use jiff::Timestamp;
use polaris_net::ConnectionId;

use super::entrance::key;
use super::ledger::MOVABLES;
use super::{Hotel, Moment, after};
use crate::calendar::Campaign;
use crate::front::records::{Ballot, FrontRecords};
use crate::front::{
    ARRANGES, COMPETITION, Choices, Front, PLACES, Scene, Slot, View, Winner, clocks, config,
    current, packet, seconds_until,
};
use crate::furniture::packet::{items_are_new, out_of_date};
use crate::goal::{GIVER, Goal};
use crate::purse::{Booking, Currency};
use crate::session::{FrontRequest, NewScene};
use crate::shop::{Good, Receipt};
use crate::store::{Store, StoreError};

/// The key at the desk for what is in front.
pub(super) const FRONT: u64 = u64::MAX - 5;
/// How long the hotel waits for others to choose before it shows everybody what has been chosen.
const BETWEEN_COUNTS: Duration = Duration::from_secs(1);
/// How long it goes by who has done best, and by the news.
const WINNERS_LAST: Duration = Duration::from_secs(1800);
const NEWS_LASTS: Duration = Duration::from_secs(3600);

/// What people see, and when it is looked at again.
#[derive(Debug)]
pub(super) struct Lobby {
    front: Front,
    /// What everybody works for.
    pub(super) goal: Option<Goal>,
    /// The calendars with doors.
    pub(super) campaigns: Vec<Campaign>,
    counts_at: Option<Instant>,
    winners_at: Instant,
    news_at: Instant,
}

impl Lobby {
    pub(super) fn new(front: Front, goal: Option<Goal>, campaigns: Vec<Campaign>) -> Self {
        Self {
            front,
            goal,
            campaigns,
            counts_at: None,
            winners_at: after(WINNERS_LAST),
            news_at: after(NEWS_LASTS),
        }
    }

    /// When something of it is to be looked at again.
    pub(super) fn wakes_at(&self) -> Instant {
        let next = self.winners_at.min(self.news_at);
        self.counts_at.map_or(next, |at| at.min(next))
    }
}

/// What it looks like once it has been changed, and what everybody has chosen, or `None` when it has not been.
type Changed = Result<Option<(View, HashMap<i32, Choices>)>, StoreError>;

impl Hotel {
    /// Tells somebody how much more it takes until they get the rare thing.
    pub(super) fn tell_bonus(&self, id: ConnectionId) {
        let bonus = &self.house.front.bonus;
        if let Some(guest) = self.guest(id) {
            let has = guest.account.purse.amount(bonus.currency);
            self.tell(id, packet::bonus(bonus, has));
        }
    }

    /// A client asks something about it.
    pub(super) fn attend_front(&mut self, id: ConnectionId, request: FrontRequest, now: Moment) {
        match request {
            FrontRequest::GoingOn(schedule) => {
                let clocks = clocks(&self.house.timezone);
                let time = Timestamp::from_second(now.seconds()).unwrap_or_default();
                let code = current(&schedule, clocks.to_datetime(time));
                self.tell(id, packet::going_on(&schedule, code));
            }
            FrontRequest::News => {
                self.tell(id, packet::going_on("2013-05-08 13:0", "gamesmaker"));
                self.tell(id, packet::best(COMPETITION, &self.lobby.front.winners));
                self.tell(id, packet::news(&self.lobby.front.news));
            }
            FrontRequest::Bonus => self.tell_bonus(id),
            FrontRequest::TakeBadge(name) => self.take_front_badge(id, name, now),
            FrontRequest::HasBadge(name) => self.has_front_badge(id, name),
            FrontRequest::Badge(name) => {
                let (badge, is_given) = self.house.front.badge(&name);
                self.tell(id, packet::badge(badge, is_given));
            }
            FrontRequest::NextRare => {
                let countdown = &self.house.front.countdown;
                if countdown.is_on {
                    self.tell(id, packet::next_rare(countdown, now.seconds()));
                }
            }
            FrontRequest::SecondsUntil(when) => {
                let clocks = clocks(&self.house.timezone);
                if let Some(seconds) = seconds_until(&when, &clocks, now.seconds()) {
                    self.tell(id, packet::seconds_until(&when, seconds));
                }
            }
            FrontRequest::Landing => self.show_landing(id),
            FrontRequest::ArrangeSlot(slot) => {
                let is_there = PLACES.contains(&slot.id) && slot.is_known();
                if self.arranges(id) && is_there {
                    self.change_front(move |store| store.arrange_slot(&slot));
                }
            }
            FrontRequest::ArrangeScene(scene) => {
                if self.arranges(id) {
                    let scene = self.scene_of(*scene);
                    self.change_front(move |store| store.arrange_scene(&scene));
                }
            }
            FrontRequest::Choose { slot, option } => self.choose_in_front(id, slot, option, now),
            FrontRequest::ForgetChoices(slot) => {
                if self.arranges(id) && self.goal_in_front(slot).is_some() {
                    self.change_front(move |store| store.forget_choices(slot).map(|()| true));
                }
            }
            FrontRequest::Nothing => {}
            FrontRequest::Goal
            | FrontRequest::Crowd
            | FrontRequest::CrowdBadge
            | FrontRequest::Leaders(_)
            | FrontRequest::Prizes
            | FrontRequest::Fetch(_)
            | FrontRequest::ChooseForGoal(_) => self.attend_goals(id, request, now),
        }
    }

    fn arranges(&self, id: ConnectionId) -> bool {
        self.guest(id)
            .is_some_and(|guest| guest.account.rank.holds(ARRANGES))
    }

    /// What somebody wants behind it, with what their client does not say as it is.
    fn scene_of(&self, scene: NewScene) -> Scene {
        let now = &self.lobby.front.view.scene;
        Scene {
            pictures: scene.pictures,
            places: scene.places,
            shows_people: scene.shows_people,
            fame: scene.fame,
            currency: scene.currency,
            people: Vec::new(),
            is_under_bar: scene.is_under_bar.unwrap_or(now.is_under_bar),
            is_festive: scene.is_festive.unwrap_or(now.is_festive),
        }
    }

    fn show_landing(&self, id: ConnectionId) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        self.ask_then(
            key(user),
            move |store| store.front_choices(Some(user)),
            move |hotel, choices, _| {
                let mut choices = choices.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "nobody knows what somebody has chosen");
                    HashMap::new()
                });
                let choices = choices.remove(&user).unwrap_or_default();
                let view = &hotel.lobby.front.view;
                hotel.tell(id, packet::landing(view, hotel.arranges(id), &choices));
            },
        );
    }

    /// Changes something about it, and shows everybody.
    fn change_front(
        &self,
        change: impl FnOnce(&dyn Store) -> Result<bool, StoreError> + Send + 'static,
    ) {
        let countdown = self.house.front.countdown.clone();
        self.ask_then(
            FRONT,
            move |store| {
                if !change(store)? {
                    return Ok(None);
                }
                Ok(Some((
                    store.front_view(&countdown)?,
                    store.front_choices(None)?,
                )))
            },
            |hotel, changed: Changed, _| match changed {
                Ok(Some((view, choices))) => hotel.show_front(view, &choices),
                Ok(None) => tracing::warn!("there is no such thing in front of the hotel"),
                Err(error) => tracing::error!(%error, "the front of the hotel stays as it is"),
            },
        );
    }

    fn show_front(&mut self, view: View, choices: &HashMap<i32, Choices>) {
        self.lobby.front.view = view;
        let nothing = Choices::new();
        let view = &self.lobby.front.view;
        for (user, &id) in &self.connections {
            let choices = choices.get(user).unwrap_or(&nothing);
            self.tell(id, packet::landing(view, self.arranges(id), choices));
        }
    }

    /// The hotel has read all of it again.
    pub(super) fn learn_front(&mut self, front: Front, choices: &HashMap<i32, Choices>) {
        self.lobby.front.winners = front.winners;
        self.lobby.front.news = front.news;
        self.show_front(front.view, choices);
    }

    /// Looks at what has changed by itself since.
    pub(super) fn tend_front(&mut self, now: Moment) {
        let lobby = &mut self.lobby;
        let counts = lobby.counts_at.is_some_and(|at| at <= now.instant);
        if counts {
            lobby.counts_at = None;
        }
        let winners = lobby.winners_at <= now.instant;
        if winners {
            lobby.winners_at = after(WINNERS_LAST);
        }
        let news = lobby.news_at <= now.instant;
        if news {
            lobby.news_at = after(NEWS_LASTS);
        }
        if counts {
            self.change_front(|_| Ok(true));
        }
        if winners {
            let question = self.house.front.question.clone();
            self.ask_then(
                FRONT,
                move |store| store.winners(&question),
                |hotel, winners, _| match winners {
                    Ok(winners) => hotel.lobby.front.winners = winners,
                    Err(error) => tracing::error!(%error, "nobody knows who has done best"),
                },
            );
        }
        if news {
            self.ask_then(
                FRONT,
                FrontRecords::front_news,
                |hotel, news, _| match news {
                    Ok(news) => hotel.lobby.front.news = news,
                    Err(error) => tracing::error!(%error, "nobody knows the news"),
                },
            );
        }
    }

    /// Who has done best.
    pub(super) fn winners(&self) -> &[Winner] {
        &self.lobby.front.winners
    }

    fn goal_in_front(&self, slot: i32) -> Option<&Slot> {
        let mut slots = self.lobby.front.view.slots.iter();
        slots.find(|one| PLACES.contains(&slot) && one.id == slot && one.kind == "communitygoal")
    }

    fn choose_in_front(&self, id: ConnectionId, slot: i32, option: i32, now: Moment) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        let there = self.goal_in_front(slot).filter(|_| option >= 1);
        let Some(thanks) = there.and_then(|slot| config::thanks(&slot.config, option)) else {
            return;
        };
        let mut goods: Vec<Good> = thanks.badge.map(Good::Badge).into_iter().collect();
        let piece = thanks
            .furniture
            .and_then(|piece| self.catalogue.article(piece));
        goods.extend(piece.map(|piece| plain(piece.definition.id, String::new())));
        let ballot = Ballot {
            user,
            slot,
            option,
            goods,
            pay: thanks.money.map(|(currency, amount)| {
                let currency = Currency::new(currency);
                Booking::grant(user, currency, amount, "economy.api.currency")
            }),
        };
        let (fauna, at) = (self.fauna.clone(), now.seconds());
        self.ask_then(
            MOVABLES,
            move |store| store.choose_in_front(&ballot, &fauna, at),
            move |hotel, chosen, now| match chosen {
                Ok(Some(receipt)) => {
                    hotel.hand_thanks(id, receipt, GIVER, now);
                    let next = after(BETWEEN_COUNTS);
                    hotel.lobby.counts_at.get_or_insert(next);
                }
                Ok(None) => {}
                Err(error) => tracing::error!(user, slot, %error, "somebody has chosen nothing"),
            },
        );
    }

    /// Somebody gets what comes of what everybody works for.
    pub(super) fn hand_thanks(
        &mut self,
        id: ConnectionId,
        receipt: Receipt,
        giver: &str,
        now: Moment,
    ) {
        self.tell_new_badges(id, &receipt.badges, giver);
        let items = self.catalogue.items(receipt.furniture, now.seconds());
        self.studio.show(items.iter().map(|item| &item.definition));
        let new: Vec<_> = items.iter().map(|item| item.id).collect();
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        for item in items {
            guest.furniture.add(item);
        }
        for (currency, _, line) in &receipt.paid {
            guest.account.purse.settle(*currency, line);
        }
        if !new.is_empty() {
            self.tell(id, items_are_new(new.into_iter()));
            self.tell(id, out_of_date());
        }
        for (currency, amount, _) in receipt.paid {
            self.tell_balance(user, currency, amount);
        }
    }

    fn has_front_badge(&self, id: ConnectionId, name: String) {
        let badge = self.house.front.badge(&name).0.to_owned();
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        self.ask_then(
            key(user),
            move |store| Ok(!badge.is_empty() && store.insignia_of(user, &badge)?.0 > 0),
            move |hotel, has: Result<bool, StoreError>, _| {
                let has = has.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "nobody knows whether somebody has a badge");
                    false
                });
                hotel.tell(id, packet::badge(&name, has));
            },
        );
    }

    fn take_front_badge(&self, id: ConnectionId, name: String, now: Moment) {
        let (badge, is_given) = self.house.front.badge(&name);
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        if badge.is_empty() || !is_given {
            self.tell(id, packet::badge(&name, false));
            return;
        }
        let goods = [Good::Badge(badge.to_owned())];
        let (fauna, at) = (self.fauna.clone(), now.seconds());
        self.ask_then(
            key(user),
            move |store| store.hand_goods(user, &goods, &fauna, at),
            move |hotel, receipt, _| {
                match receipt {
                    Ok(receipt) => {
                        for badge in receipt.into_iter().flat_map(|receipt| receipt.badges) {
                            hotel.badge_here(id, &badge, "");
                        }
                    }
                    Err(error) => tracing::error!(user, %error, "a badge is not given"),
                }
                hotel.tell(id, packet::badge(&name, true));
            },
        );
    }
}

/// A copy of something, with this on it.
pub(super) const fn plain(article: i32, state: String) -> Good {
    Good::Furniture {
        article,
        state,
        badge: None,
        is_pair: false,
        is_hopper: false,
        guild: None,
    }
}
