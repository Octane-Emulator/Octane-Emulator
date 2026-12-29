//! Small things that have little to do with each other, for the hotel. See [`sundry`](crate::sundry).

use std::sync::Arc;

use polaris_game::furniture::{Item, Nature};
use polaris_game::room::Command;
use polaris_game::room::pet::packet as pet_packet;
use polaris_net::ConnectionId;

use super::entrance::key;
use super::front::plain;
use super::ledger::MOVABLES;
use super::{Hotel, Moment};
use crate::achievement::Step;
use crate::command::packet::forward;
use crate::furniture::Sort;
use crate::furniture::packet::{BADGE, items_are_new, out_of_date, things_are_new};
use crate::prize::luck;
use crate::room::estate::packet::notice;
use crate::session::{SundryRequest, packet::notices};
use crate::shop::{Good, Receipt, notice as shop_notice};
use crate::store::StoreError;
use crate::sundry::packet::{self, Donated};
use crate::sundry::quiz::{Quiz, Quizzes};
use crate::sundry::records::{Claim, SundryRecords};
use crate::sundry::{Look, Outcome, TakenBack, choose, engraved, is_claim, values};

const AMBASSADOR: &str = "acc_ambassador";
/// Whoever holds this finds people who do not want to be found.
const FINDS_ANYBODY: &str = "acc_can_stalk";
/// Whoever holds this tries the hotel out.
const TRIES_OUT: &str = "acc_debug";

/// What the hotel remembers of them.
#[derive(Debug, Default)]
pub(super) struct Sundry {
    quizzes: Quizzes,
    /// The looks to begin with, and when they were read.
    looks: Vec<Look>,
    looks_at: Option<i64>,
}

/// What somebody gives themselves.
struct Donation {
    is_for_walls: bool,
    sprite: i32,
    poster: String,
    count: i32,
}

impl Hotel {
    /// A client asks something about them.
    pub(super) fn attend_sundry(&mut self, id: ConnectionId, asked: SundryRequest, now: Moment) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        match asked {
            SundryRequest::Nothing => {}
            SundryRequest::Looks(count) => self.show_looks(id, count, now),
            SundryRequest::Values => {
                let currency = self.house.sundry.rare_currency;
                let values = values(&self.shop, &self.catalogue, currency);
                self.tell(id, packet::values(&values, currency));
            }
            SundryRequest::Notices => self.tell(id, notices(self.house.notices)),
            SundryRequest::Questions(quiz) => {
                let quizzes = &mut self.sundry.quizzes;
                let asked = quizzes.begin(user, quiz, now.millis, luck());
                self.tell(id, packet::questions(quiz, &asked));
            }
            SundryRequest::Answers(quiz, answers) => self.grade(id, quiz, &answers, now),
            SundryRequest::Discord => self.ask_then(
                key(user),
                move |store| store.discord_of(user),
                move |hotel, discord, _| match discord {
                    Ok(discord) => hotel.tell(id, packet::discord(&discord)),
                    Err(error) => {
                        tracing::error!(user, %error, "what Discord may know is not known");
                    }
                },
            ),
            SundryRequest::SetDiscord(discord) => {
                self.desk
                    .note(key(user), "what Discord may know", move |store| {
                        store.keep_discord(user, &discord)
                    });
                self.tell(id, packet::discord(&discord));
            }
            SundryRequest::Warn(other) => self.warn_as_ambassador(id, other, now),
            SundryRequest::Visit(name) => self.visit_as_ambassador(id, &name),
            SundryRequest::HasClaimed(name) => self.look_at_claim(id, user, name),
            SundryRequest::Claim(name, choice) => {
                let claim = Claim {
                    user,
                    name,
                    choice,
                    now: now.seconds(),
                };
                self.give_claim(id, claim);
            }
            SundryRequest::Donate {
                is_for_walls,
                sprite,
                poster,
                count,
            } => {
                let donation = Donation {
                    is_for_walls,
                    sprite,
                    poster,
                    count,
                };
                self.donate(id, user, &donation, now);
            }
            SundryRequest::Rooms => self.list_rooms_with(id, user),
            SundryRequest::TakeBack(room) => self.take_all_back(id, user, room, now),
        }
    }

    fn show_looks(&self, id: ConnectionId, count: i32, now: Moment) {
        let last = self.house.sundry.looks_last;
        let is_fresh = |at: i64| now.seconds().saturating_sub(at) <= last;
        if self.sundry.looks_at.is_some_and(is_fresh) {
            let looks = choose(&self.sundry.looks, count);
            return self.tell(id, packet::looks(&looks));
        }
        self.ask_then(
            super::front::FRONT,
            SundryRecords::first_looks,
            move |hotel, looks, now| {
                match looks {
                    Ok(looks) => {
                        hotel.sundry.looks = looks;
                        hotel.sundry.looks_at = Some(now.seconds());
                    }
                    Err(error) => tracing::error!(%error, "the looks to begin with are not known"),
                }
                let looks = choose(&hotel.sundry.looks, count);
                hotel.tell(id, packet::looks(&looks));
            },
        );
    }

    fn grade(&mut self, id: ConnectionId, quiz: Quiz, answers: &[i32], now: Moment) {
        let Some(user) = self.user_on(id) else {
            return;
        };
        let quizzes = &mut self.sundry.quizzes;
        let Some(wrong) = quizzes.end(user, quiz, answers, now.millis) else {
            return;
        };
        if wrong.is_empty() {
            let name = quiz.achievement();
            if self.achievements.named(name).is_some() {
                self.achieve(user, name, Step::By(1));
            } else {
                self.give_graduate_badge(id, user, format!("ACH_{name}1"), now);
            }
        }
        self.tell(id, packet::wrong(quiz, &wrong));
    }

    /// Gives somebody the badge of an achievement the hotel does not have.
    fn give_graduate_badge(&self, id: ConnectionId, user: i32, code: String, now: Moment) {
        let (goods, fauna) = ([Good::Badge(code)], self.fauna.clone());
        self.ask_then(
            key(user),
            move |store| store.hand_goods(user, &goods, &fauna, now.seconds()),
            move |hotel, receipt, _| match receipt {
                Ok(receipt) => {
                    let badges = receipt.map(|receipt| receipt.badges).unwrap_or_default();
                    for badge in &badges {
                        hotel.tell(id, things_are_new(&[(BADGE, vec![badge.id])]));
                        hotel.tell(id, out_of_date());
                    }
                }
                Err(error) => tracing::error!(user, %error, "a badge is not given"),
            },
        );
    }

    /// An ambassador warns somebody who is in the same room.
    fn warn_as_ambassador(&self, id: ConnectionId, other: i32, now: Moment) {
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        if !account.rank.holds(AMBASSADOR) {
            let about = [(
                "%message%",
                "${notification.ambassador.alert.warning.message}",
            )];
            return self.report_forgery(id, "scripter.warning.modtools.alert", &about, now);
        }
        let Some(&whom) = self.connections.get(&other) else {
            return;
        };
        let room = |id| self.whereabouts(id).map(|(room, _)| room);
        if room(id).is_some() && room(id) == room(whom) && self.may_deal_with(id, whom) {
            self.tell(whom, notice("ambassador.alert.warning"));
        }
    }

    /// An ambassador goes to where somebody is, if they do not mind being found.
    fn visit_as_ambassador(&self, id: ConnectionId, name: &str) {
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        if !account.rank.holds(AMBASSADOR) {
            return;
        }
        let named = self.connections.values().copied().find(|&other| {
            let guest = self.guest(other);
            guest.is_some_and(|guest| guest.account.name.to_lowercase() == name.to_lowercase())
        });
        let Some((whom, guest)) = named.and_then(|other| Some((other, self.guest(other)?))) else {
            return;
        };
        let privacy = &guest.account.preferences.privacy;
        let hides = privacy.hides_online || privacy.blocks_following;
        if (hides && !account.rank.holds(FINDS_ANYBODY)) || !self.may_deal_with(id, whom) {
            return;
        }
        if let Some((room, _)) = self.whereabouts(whom) {
            self.tell(id, forward(room));
        }
    }

    /// Whether somebody may do something to somebody else, by their ranks. To themselves they may not.
    fn may_deal_with(&self, id: ConnectionId, whom: ConnectionId) -> bool {
        let rank = |id| self.guest(id).map(|guest| guest.account.rank.id);
        let ranks = rank(id).zip(rank(whom)).filter(|_| id != whom);
        ranks.is_some_and(|(rank, other)| self.ranks.may_act_on(rank, other))
    }

    fn look_at_claim(&self, id: ConnectionId, user: i32, name: String) {
        if !is_claim(&name) {
            return;
        }
        let asked = name.clone();
        self.ask_then(
            key(user),
            move |store| store.has_claimed(user, &asked),
            move |hotel, had, _| match had {
                Ok(had) => hotel.tell(id, packet::has_claimed(&name, had)),
                Err(error) => tracing::error!(user, %error, "nobody knows what somebody has had"),
            },
        );
    }

    fn give_claim(&self, id: ConnectionId, claim: Claim) {
        if !is_claim(&claim.name) {
            return;
        }
        let name = claim.name.clone();
        let (catalogue, fauna) = (Arc::clone(&self.catalogue), self.fauna.clone());
        self.ask_then(
            MOVABLES,
            move |store| {
                let is_known = |item| catalogue.article(item).is_some();
                store.claim(&claim, &is_known, &fauna)
            },
            move |hotel, given, now| {
                let (outcome, receipt) = given.unwrap_or_else(|error| {
                    tracing::error!(name, %error, "nobody has had it for nothing");
                    (Outcome::Failed, Receipt::default())
                });
                hotel.hand_claim(id, receipt, now);
                hotel.tell(id, packet::claimed(&name, outcome));
                hotel.tell(id, packet::has_claimed(&name, outcome.is_over()));
            },
        );
    }

    /// Hands somebody what they have for nothing: the furniture, then the pet, then the badge.
    fn hand_claim(&mut self, id: ConnectionId, mut receipt: Receipt, now: Moment) {
        let pets = std::mem::take(&mut receipt.pets);
        let badges = std::mem::take(&mut receipt.badges);
        self.hand_thanks(id, receipt, "", now);
        for pet in pets {
            self.tell(id, pet_packet::added(&pet));
            self.tell(id, pet_packet::bought(&pet, false));
            if let Some(guest) = self.guest_mut(id) {
                guest.pets.add(pet);
            }
        }
        let received = self.texts.say(
            "commands.generic.cmd_badge.received",
            "Yahoooo! You've received a badge!",
        );
        for badge in &badges {
            self.tell(id, shop_notice::badge(badge));
            self.tell(id, things_are_new(&[(BADGE, vec![badge.id])]));
            self.tell(id, shop_notice::badge_notice(&badge.code, &received));
        }
    }

    fn donate(&self, id: ConnectionId, user: i32, donation: &Donation, now: Moment) {
        let may = self.guest(id).map(|guest| &guest.account.rank);
        let may = may.is_some_and(|rank| rank.holds(TRIES_OUT));
        let Some(most) = self.house.sundry.donates.filter(|_| may) else {
            return self.tell(id, packet::donated(Donated::Forbidden));
        };
        let sort = if donation.is_for_walls {
            Sort::Wall
        } else {
            Sort::Floor
        };
        let article = self.catalogue.drawn_as(donation.sprite, sort);
        let article = article.filter(|_| (1..=most).contains(&donation.count));
        let article = article.filter(|article| !self.shop.sells_numbered(article.definition.id));
        let Some(article) = article else {
            return self.tell(id, packet::donated(Donated::Failed));
        };
        let state = engraved(&article.definition.name, &donation.poster);
        let count = usize::try_from(donation.count).unwrap_or_default();
        let article = article.definition.id;
        let goods = vec![plain(article, state); count];
        let fauna = self.fauna.clone();
        self.ask_then(
            MOVABLES,
            move |store| {
                if store.is_numbered(article)? {
                    return Ok(None);
                }
                store.hand_goods(user, &goods, &fauna, now.seconds())
            },
            move |hotel, given, now| {
                let given = given.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "somebody cannot give themselves something");
                    None
                });
                let what = if let Some(receipt) = given {
                    tracing::info!(user, article, count, "somebody gives themselves something");
                    hotel.hand_donation(id, receipt, now);
                    Donated::Done
                } else {
                    Donated::Failed
                };
                hotel.tell(id, packet::donated(what));
            },
        );
    }

    /// Hands somebody what they give themselves, and tells them of each piece.
    fn hand_donation(&mut self, id: ConnectionId, receipt: Receipt, now: Moment) {
        let items = self.catalogue.items(receipt.furniture, now.seconds());
        self.studio.show(items.iter().map(|item| &item.definition));
        for item in &items {
            self.tell(id, items_are_new([item.id].into_iter()));
        }
        self.tell(id, out_of_date());
        if let Some(guest) = self.guest_mut(id) {
            for item in items {
                guest.furniture.add(item);
            }
        }
    }

    fn list_rooms_with(&self, id: ConnectionId, user: i32) {
        if !self.house.sundry.shows_rooms {
            return self.tell(id, packet::rooms(&[]));
        }
        // What has just been put down is written down by whoever has the furniture.
        self.ask_then(
            MOVABLES,
            move |store| store.rooms_with(user),
            move |hotel, rooms, _| {
                let rooms = rooms.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "nobody knows where somebody's furniture is");
                    Vec::new()
                });
                hotel.tell(id, packet::rooms(&rooms));
            },
        );
    }

    /// Somebody takes everything of theirs back from a room, whether anybody is in it or not.
    fn take_all_back(&self, id: ConnectionId, user: i32, room: i32, now: Moment) {
        let refused = if !self.house.sundry.shows_rooms {
            Some(TakenBack::Off)
        } else if room <= 0 || self.is_between(room) {
            Some(TakenBack::Nothing)
        } else {
            None
        };
        if let Some(refused) = refused {
            return self.tell(id, packet::taken_back(room, refused));
        }
        let is_open = self.is_open(room);
        let catalogue = Arc::clone(&self.catalogue);
        self.ask_then(
            MOVABLES,
            move |store| {
                let count = store.much_in(user, room)?;
                let mut items: Vec<Item> = Vec::new();
                if count > 0 && !is_open {
                    items = catalogue.items(store.furniture_in(room)?, now.seconds());
                    items.retain(|item| {
                        item.owner.id == user && item.definition.kind.nature != Nature::Note
                    });
                    for item in &items {
                        store.put_away(item)?;
                    }
                }
                Ok((count, items))
            },
            move |hotel, taken: Result<(i32, Vec<Item>), StoreError>, now| {
                if is_open && !hotel.is_open(room) {
                    // It has closed meanwhile, with everything in it.
                    return hotel.take_all_back(id, user, room, now);
                }
                let (count, items) = taken.unwrap_or_else(|error| {
                    tracing::error!(user, room, %error, "somebody does not get their things back");
                    (0, Vec::new())
                });
                let what = if count > 0 {
                    TakenBack::Done(count)
                } else {
                    TakenBack::Nothing
                };
                hotel.links_taken(&items);
                hotel.given_back(items);
                if count > 0 && is_open {
                    hotel.tell_room(room, Command::ReturnTo(user));
                }
                hotel.tell(id, packet::taken_back(room, what));
            },
        );
    }
}
