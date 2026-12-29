//! Furniture that shows something people put there: what the hotel has to say of it, and to know.

use std::sync::Arc;

use polaris_game::room::profile::Introduction;
use polaris_game::{Adorning, Command, ItemId, Objection, Outfit, VisitId};
use polaris_net::ConnectionId;

use super::entrance::key;
use super::furniture::OWNS_ANY_ROOM;
use super::{Hotel, Moment};
use crate::account::packet::{looks_like, user_data};
use crate::chat::shorten;
use crate::collectible::packet as collectible_packet;
use crate::command::packet::alert;
use crate::date::DateFormat;
use crate::looks::Fitting;
use crate::navigator::trim;

/// What marks for a moment how far an area reaches.
const AREA_SIGN: &str = "mutearea_sign2";

/// Who may put up a picture behind a room.
const ADVERTISES: &str = "acc_ads_background";

/// How long the name of a setting and what it is set to may be.
const LONGEST_NAME: usize = 64;
const LONGEST_VALUE: usize = 512;

/// How much is read of the name of some clothes, and how short and how long one may be.
const LONGEST_TEXT: usize = 32;
const NAME_LENGTHS: std::ops::RangeInclusive<usize> = 3..=15;

impl Hotel {
    /// Somebody gives what a mannequin wears a name.
    pub(super) fn name_clothes(&self, id: ConnectionId, item: ItemId, name: &str) {
        let mut name = shorten(trim(name), LONGEST_TEXT).replace(':', "");
        if !NAME_LENGTHS.contains(&name.encode_utf16().count()) {
            name = self.texts.say("hotel.mannequin.name.default", "My look");
        }
        self.act(id, |visit| {
            Command::Adorn(visit, item, Adorning::Name(name))
        });
    }

    /// Somebody says whether they want to lock something with somebody else.
    pub(super) fn vow(&self, id: ConnectionId, item: ItemId, accepts: bool, now: Moment) {
        let date = DateFormat::new("d-M-yyyy").write(now.seconds(), &self.house.timezone);
        self.act(id, |visit| {
            Command::Adorn(visit, item, Adorning::Vow { accepts, date })
        });
    }

    /// Somebody changes the settings of something.
    pub(super) fn set_values(&self, id: ConnectionId, item: ItemId, values: Vec<(String, String)>) {
        let Some(rank) = self.guest(id).map(|guest| &guest.account.rank) else {
            return;
        };
        let (may_advertise, may_link) = (rank.holds(ADVERTISES), rank.holds(OWNS_ANY_ROOM));
        let care = &self.house.adverts;
        let read = |(name, value): (String, String)| {
            let name = shorten(trim(&name), LONGEST_NAME).to_owned();
            let mut value = shorten(trim(&value), LONGEST_VALUE).to_owned();
            if !care.keeps_https {
                value = value.replace("https://", "http://");
            }
            (name, value)
        };
        let adorning = Adorning::Set {
            values: values.into_iter().map(read).collect(),
            may_advertise,
            may_link,
            hosts: care.hosts.clone(),
            sign: self
                .catalogue
                .called(AREA_SIGN)
                .map(|article| Arc::clone(&article.definition)),
        };
        self.act(id, |visit| Command::Adorn(visit, item, adorning));
    }

    /// Somebody has put on what a mannequin wears.
    pub(super) fn dressed(&mut self, visit: VisitId, outfit: Outfit, now: Moment) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        let figure = self.tried_on(id, outfit, Fitting::Mannequin, now);
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        guest.account.figure.clone_from(&figure);
        guest.own_figure = None;
        let user = guest.account.id;
        self.desk
            .note(key(user), "what somebody wears", move |store| {
                store.dress(user, &figure)
            });
        if let Some(guest) = self.guest(id) {
            self.tell(id, user_data(&guest.account, &self.house));
        }
    }

    /// What somebody looks like in something. If the room has not put it on them, they wear it there once it has been
    /// made over for them.
    fn tried_on(&self, id: ConnectionId, outfit: Outfit, when: Fitting, now: Moment) -> String {
        let account = self.guest(id).map(|guest| &guest.account);
        let Some(account) = account.filter(|_| !outfit.is_worn) else {
            return outfit.figure;
        };
        let figure = self.made_over(account, (outfit.figure, account.gender), when, now);
        let news = Introduction {
            figure: Some(figure.clone()),
            is_costume: when == Fitting::Kit,
            ..Introduction::default()
        };
        self.act(id, |visit| Command::Introduce(visit, Box::new(news)));
        figure
    }

    /// Somebody wears the clothes of a team, or their own again. Only their own are kept.
    pub(super) fn kitted(&mut self, visit: VisitId, outfit: Outfit, now: Moment) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        let is_own = outfit.is_own;
        let figure = self.tried_on(id, outfit, Fitting::Kit, now);
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let before = std::mem::replace(&mut guest.account.figure, figure.clone());
        // Something else that is put on over the clothes of a team does not make those theirs.
        guest.own_figure = guest.own_figure.take().or(Some(before)).filter(|_| !is_own);
        let (user, gender) = (guest.account.id, guest.account.gender);
        self.tell(id, looks_like(&figure, gender));
        if is_own {
            self.desk
                .note(key(user), "what somebody wears", move |store| {
                    store.dress(user, &figure)
                });
        }
    }

    /// Somebody asks for something that their client does not.
    fn objected_to_forgery(&self, id: ConnectionId, room: i32, why: &Objection, now: Moment) {
        match why {
            Objection::NotTheirToner => {
                let Some(open) = self.open.get(&room) else {
                    return;
                };
                let about = [
                    ("%room%", open.record.name.as_str()),
                    ("%owner%", &open.record.owner_name),
                ];
                self.report_forgery(id, "scripter.warning.item.bgtoner.permission", &about, now);
            }
            Objection::NoSuchSquare(item, at) => {
                let name = self.guest(id).map_or("", |guest| &guest.account.name);
                let text = format!(
                    "User [{name}] tried to place a furni with itemId [{}] at a tile which is not existing in \
                     room [{room}], tile: [{},{}]",
                    item.get(),
                    at.x,
                    at.y
                );
                self.report_words(id, text, now);
            }
            Objection::IsNoDice(item, name) => {
                let item = item.get().to_string();
                let about = [("%id%", item.as_str()), ("%itemname%", name)];
                self.report_forgery(id, "scripter.warning.packet.closedice", &about, now);
            }
            _ => {}
        }
    }

    /// Something was not done with a piece of furniture, and somebody hears why.
    pub(super) fn objected(&self, visit: VisitId, why: &Objection, now: Moment) {
        let Some(visit) = self.visits.get(&visit) else {
            return;
        };
        let (id, room) = (visit.id, visit.room);
        match why {
            Objection::NotTheirToner | Objection::NoSuchSquare(..) | Objection::IsNoDice(..) => {
                self.objected_to_forgery(id, room, why, now);
            }
            Objection::PetsPlayAlready => self.tell(
                id,
                alert("Sorry, you already have 5 pets playing football in the rooms"),
            ),
            Objection::NoKeyFits { is_theirs: true } => self.notify(
                id,
                self.texts.say(
                    "furniture.mysterybox.no_key",
                    "Nobody in this room has a key that fits this box.",
                ),
            ),
            Objection::NoKeyFits { is_theirs: false } => self.notify(
                id,
                self.texts.say(
                    "furniture.mysterybox.no_own_key",
                    "Place your own key of this colour in the room first.",
                ),
            ),
            Objection::OtherIsMissing => self.notify(
                id,
                self.texts.say(
                    "furniture.mysterybox.other_absent",
                    "The other player has to be in this room as well.",
                ),
            ),
            Objection::NoBoxWaits => self.notify(
                id,
                self.texts.say(
                    "furniture.mysterybox.no_box_waiting",
                    "No mystery box is waiting for this key right now.",
                ),
            ),
            Objection::OwnerIsMissing => self.notify(
                id,
                self.texts.say(
                    "furniture.lovelock.owner_required",
                    "You can only use this love lock together with its owner.",
                ),
            ),
            Objection::MayNotAdvertise => {
                let text = self.texts.say("hotel.error.roomads.nopermission", "");
                self.put_before(id, &text);
            }
            Objection::BoxIsRented => self.notify(
                id,
                self.texts.say(
                    "furniture.effectbox.not_yours",
                    "A rented or Builders Club effect box cannot be opened.",
                ),
            ),
            Objection::EffectNotNow => self.notify(
                id,
                self.texts.say(
                    "furniture.effectbox.not_now",
                    "You cannot wear this effect here right now, so the box stays closed.",
                ),
            ),
            Objection::MayNotRedeem => self.notify(
                id,
                self.texts.say(
                    "furniture.clothing.no_rights",
                    "You can only redeem clothing in a room where you have rights.",
                ),
            ),
            Objection::GivesNothing => self.tell(id, collectible_packet::box_answer(false)),
            Objection::NoEmeralds(item, is_worth_any) => {
                self.tell(id, collectible_packet::not_redeemed(*item, *is_worth_any));
            }
            Objection::IsNoAdvert => self.notify(
                id,
                self.texts.say(
                    "hotel.error.roomads.invalid",
                    "The room background was not saved: check the numbers and the image address.",
                ),
            ),
        }
    }
}
