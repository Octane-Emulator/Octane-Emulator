//! Looking like somebody or something else, being out of sight, and doing things as somebody else.

use std::fmt::Write as _;
use std::sync::Arc;

use octane_game::room::profile::Introduction;
use octane_game::{Command, Findings, ItemId, Order, Shape, VisitId};
use octane_net::ConnectionId;

use super::{Outcome, Typist};
use crate::account::packet::{looks_like, user_data};
use crate::command::Typed;
use crate::command::packet::notes;
use crate::hotel::entrance::key;
use crate::hotel::{Hotel, Moment};
use crate::looks::{Fancy, Fitting};
use crate::session::Touch;
use octane_game::room::profile::Gender;

/// The effect of a dance from Korea, and how many seconds it lasts.
const HABNAM: (i32, i32) = (140, 30);
/// The head that has no face.
const NO_FACE: &str = "99999";
/// The colour an animal has when nobody says which.
const WHITE: &str = "FFFFFF";
/// How much of the state of a piece of furniture is shown.
const LONGEST_STATE: usize = 200;

/// Those with this do not have others look like them, and may look like each other.
const NOT_COPIED: &str = "acc_not_mimiced";
/// Those with this may wear what others have bought.
const WEARS_ANYTHING: &str = "acc_mimic_unredeemed";

/// The figure with a head that has no face, or `None` when there is no other head to take off.
fn without_face(figure: &str) -> Option<String> {
    let head = figure.split('.').find(|part| part.starts_with("hd"))?;
    let mut parts = head.split('-').skip(1);
    let (face, skin) = (parts.next()?, parts.next()?);
    (face != NO_FACE).then(|| figure.replace(head, &format!("hd-{NO_FACE}-{skin}")))
}

/// A number with two places after the point. A half goes up.
fn rounded(number: f64) -> String {
    let shortest = number.to_string();
    let (whole, rest) = shortest.split_once('.').unwrap_or((&shortest, ""));
    let digits: String = rest.chars().chain("000".chars()).take(3).collect();
    let is_below = whole.starts_with('-');
    let thousandths = format!("{}{digits}", whole.trim_start_matches('-')).parse::<i128>();
    let hundredths = thousandths
        .unwrap_or_default()
        .saturating_add(5)
        .div_euclid(10);
    let sign = if is_below { "-" } else { "" };
    format!(
        "{sign}{}.{:02}",
        hundredths.div_euclid(100),
        hundredths.rem_euclid(100)
    )
}

impl Hotel {
    /// Tells them something in the bubble they talk in themselves.
    pub(super) fn say_in_own_bubble(&self, by: ConnectionId, text: &str, otherwise: &str) {
        let Some(guest) = self.guest(by) else {
            return;
        };
        let bubble = guest.account.preferences.chat_bubble;
        let text = self.texts.say(text, otherwise);
        self.act(by, |visit| Command::NotifyIn(visit, text, bubble));
    }

    /// Has them look like somebody in the room.
    pub(super) fn mimic(&self, by: &Typist, typed: &Typed) {
        let whom = typed.only_argument();
        let other = whom.and_then(|name| Some((name, self.person_in(by.room, name)?)));
        let Some((name, other)) = other else {
            return self.answer_about(
                by,
                "commands.error.cmd_mimic.not_found",
                "User %user% could not be found!",
                ("%user%", ""),
            );
        };
        if other == by.id {
            return self.answer(
                by,
                "commands.error.cmd_mimic.not_self",
                "You cannot copy yourself!",
            );
        }
        let (Some(me), Some(them)) = (self.guest(by.id), self.guest(other)) else {
            return;
        };
        let (me, them) = (&me.account, &them.account);
        let (figure, gender) = (them.figure.clone(), them.gender);
        let whose = match gender {
            Gender::Male => self.texts.say("gender.him", "him"),
            Gender::Female => self.texts.say("gender.her", "her"),
        };
        let told = |text: &str, otherwise: &str| {
            let text = self.texts.say(text, otherwise);
            let text = text.replace("%user%", name);
            self.notify(by.id, text.replace("%gender_name%", &whose));
        };
        if them.rank.holds(NOT_COPIED) && !me.rank.holds(NOT_COPIED) {
            let text = "commands.error.cmd_mimic.blocked";
            return told(text, "You cannot copy %user% %gender_name% look!");
        }
        let user = me.id;
        let fancy = Fancy {
            figures: Arc::clone(&self.figures),
            sets: if me.rank.holds(WEARS_ANYTHING) {
                Vec::new()
            } else {
                self.lacking(&figure, Some(me))
            },
            without_club: None,
        };
        let copied = self.texts.say(
            "commands.succes.cmd_mimic.copied",
            "You copied %user% %gender_name% look!",
        );
        let copied = copied.replace("%user%", name);
        let copied = copied.replace("%gender_name%", &whose);
        let by = by.clone();
        self.ask_then(
            key(user),
            move |_| Ok(fancy.is_granted()),
            move |hotel, may_wear, now| {
                if hotel.here(user) != Some(by.id) {
                    return;
                }
                if !may_wear.unwrap_or(false) {
                    return hotel.answer(
                        &by,
                        "commands.error.cmd_mimic.forbidden_clothing",
                        "The other user has clothing that you do not own yet.",
                    );
                }
                hotel.notify(by.id, copied);
                let Some(me) = hotel.guest(by.id) else {
                    return;
                };
                let figure = hotel.made_over(&me.account, (figure, gender), Fitting::Copy, now);
                hotel.come_to_look_like(by.id, figure, Some(gender));
            },
        );
    }

    /// Has somebody look otherwise, whatever they may wear.
    pub(in crate::hotel) fn come_to_look_like(
        &mut self,
        id: ConnectionId,
        figure: String,
        gender: Option<Gender>,
    ) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let account = &mut guest.account;
        account.figure.clone_from(&figure);
        account.gender = gender.unwrap_or(account.gender);
        let (user, worn_by, kept) = (account.id, account.gender, figure.clone());
        self.desk
            .note(key(user), "what somebody wears", move |store| {
                store.wear_look(user, &kept, worn_by)
            });
        if let Some(guest) = self.guest(id) {
            let told = if gender.is_some() {
                user_data(&guest.account, &self.house)
            } else {
                looks_like(&figure, worn_by)
            };
            self.tell(id, told);
        }
        let news = Introduction {
            figure: Some(figure),
            gender: Some(worn_by),
            ..Introduction::default()
        };
        self.act(id, |visit| Command::Introduce(visit, Box::new(news)));
    }

    /// Takes their face off. Without another head to put on it is only said.
    pub(super) fn lose_face(&mut self, by: &Typist) -> Outcome {
        let figure = self
            .guest(by.id)
            .and_then(|guest| without_face(&guest.account.figure));
        let Some(figure) = figure else {
            return Outcome::Said;
        };
        self.come_to_look_like(by.id, figure, None);
        Outcome::Done
    }

    /// Has them dance as in Korea, for the club.
    pub(super) fn dance_habnam(&self, by: &Typist, now: Moment) -> Outcome {
        let is_in_club = self
            .guest(by.id)
            .is_some_and(|guest| guest.account.is_in_club(now.seconds()));
        if !is_in_club {
            return Outcome::Said;
        }
        let (effect, seconds) = HABNAM;
        self.order(by, Order::WearFor(effect, seconds));
        Outcome::Done
    }

    /// Has them go out of sight, or come in again.
    pub(super) fn go_unseen(&mut self, by: &Typist) {
        let Some(stay) = self.guest_mut(by.id).and_then(|guest| guest.stay_mut()) else {
            return;
        };
        stay.spell.is_unseen = !stay.spell.is_unseen;
        let is_unseen = stay.spell.is_unseen;
        if !is_unseen {
            self.act(by.id, |visit| Command::Vanish(visit, false));
            return self.say_in_own_bubble(
                by.id,
                "commands.succes.cmd_invisible.updated.back",
                "You are now visible again.",
            );
        }
        self.say_in_own_bubble(
            by.id,
            "commands.succes.cmd_invisible.updated",
            "You are now invisible. Reload the room to reset.",
        );
        self.act(by.id, |visit| Command::Vanish(visit, true));
    }

    /// Whether they are out of sight in a hotel where those may not talk. If they are they are told so.
    pub(in crate::hotel) fn is_silenced_by_hiding(&self, id: ConnectionId) -> bool {
        let is_unseen = self.is_unseen(id);
        if is_unseen {
            self.say_in_own_bubble(
                id,
                "invisible.prevent.chat.error",
                "While being invisible you cannot talk.",
            );
        }
        is_unseen
    }

    /// Whether they are out of sight in a hotel where those may not talk.
    pub(in crate::hotel) fn is_unseen(&self, id: ConnectionId) -> bool {
        let stay = self.guest(id).and_then(|guest| guest.stay());
        self.house.chat.mutes_unseen && stay.is_some_and(|stay| stay.spell.is_unseen)
    }

    /// What somebody is called who is on this visit, as long as it lasts.
    fn name_on(&self, visit: VisitId) -> Option<String> {
        let guest = self.guest(self.visits.get(&visit)?.id)?;
        Some(guest.account.name.clone())
    }

    /// Has somebody in the room do what they want to do, or nobody any more.
    pub(super) fn take_control(&mut self, by: &Typist, typed: &Typed) {
        let whom = typed.only_argument();
        let other = if let Some(name) = whom {
            let Some(other) = self.person_in(by.room, name) else {
                return self.answer_about(
                    by,
                    "commands.error.cmd_control.not_found",
                    "User %user% could not be found!",
                    ("%user%", name),
                );
            };
            if other == by.id {
                return self.answer(
                    by,
                    "commands.error.cmd_control.not_self",
                    "You cannot control yourself *facepalm*",
                );
            }
            if !self.may_act_on(by, other) {
                return self.refuse(by);
            }
            self.guest(other)
                .and_then(|guest| guest.stay())
                .map(|stay| stay.visit)
        } else {
            None
        };
        let Some(stay) = self.guest_mut(by.id).and_then(|guest| guest.stay_mut()) else {
            return;
        };
        let before = std::mem::replace(&mut stay.spell.leads, other);
        if let Some(name) = before.and_then(|visit| self.name_on(visit)) {
            self.answer_about(
                by,
                "commands.succes.cmd_control.stopped",
                "%user% is now a free man!",
                ("%user%", &name),
            );
        }
        self.act(by.id, |visit| Command::LeadOn(visit, other));
        if let Some(name) = whom.filter(|_| other.is_some()) {
            self.answer_about(
                by,
                "commands.succes.cmd_control.controlling",
                "You're now controlling %user%!",
                ("%user%", name),
            );
        }
    }

    /// Has them look like an animal, or lists which there are.
    pub(super) fn transform(&self, by: &Typist, typed: &Typed) {
        let Some(name) = typed.argument(0) else {
            let title = "commands.generic.cmd_transform.title";
            let mut list = self.texts.say(title, "The following pets are available:");
            list.push_str("\r------------------------------------------------------------------------------\r");
            let line = self
                .texts
                .say("commands.generic.cmd_transform.line", "%name%");
            let mut species = self.fauna.all().to_vec();
            species.sort_by_key(|species| species.number);
            for species in species {
                let line = line.replace("%id%", &species.number.to_string());
                list.push_str(&line.replace("%name%", &species.name));
                list.push('\r');
            }
            return self.tell(by.id, notes(&[list]));
        };
        let Some(breed) = typed
            .argument(1)
            .map_or(Some(0), |breed| breed.parse().ok())
        else {
            return;
        };
        let name = name.to_lowercase();
        let all = self.fauna.all();
        let Some(species) = all
            .iter()
            .find(|species| species.name.to_lowercase() == name)
        else {
            return;
        };
        let shape = Shape {
            species: species.number,
            breed,
            colour: typed.argument(2).unwrap_or(WHITE).to_owned(),
        };
        self.act(by.id, |visit| Command::TakeShape(visit, shape));
    }

    /// Has them read about furniture that they use instead of using it, or use it again.
    pub(super) fn look_into_furniture(&mut self, by: &Typist) {
        let Some(guest) = self.guest_mut(by.id) else {
            return;
        };
        guest.touch = match guest.touch {
            Touch::Uses => Touch::Reads,
            Touch::Reads => Touch::Uses,
        };
        if guest.touch == Touch::Reads {
            self.say_in_own_bubble(
                by.id,
                "furnidata.cmd_furnidata.on",
                "Successfully turned furnidata on!",
            );
        } else {
            self.say_in_own_bubble(
                by.id,
                "furnidata.cmd_furnidata.off",
                "Successfully turned furnidata off!",
            );
        }
    }

    /// Somebody uses furniture, or reads about it instead.
    pub(in crate::hotel) fn touch(&self, id: ConnectionId, item: ItemId, at: i32) {
        let reads = self.guest(id).is_some_and(|guest| {
            guest.touch == Touch::Reads && guest.account.rank.holds("cmd_furnidata")
        });
        self.act(id, |visit| {
            if reads {
                Command::LookInto(visit, item, at)
            } else {
                Command::UseAt(visit, item, at)
            }
        });
    }

    /// Tells somebody all about a piece of furniture.
    pub(in crate::hotel) fn describe_furniture(&self, findings: &Findings) {
        let id = self.visits.get(&findings.visit).map(|visit| visit.id);
        if let Some(id) = id
            && let Some(text) = self.about_furniture(findings)
        {
            self.put_before(id, &text);
        }
    }

    fn about_furniture(&self, findings: &Findings) -> Option<String> {
        let item = &findings.item;
        let it = &item.definition;
        let article = self.catalogue.article(it.id)?;
        let numbers = |numbers: &[i32]| {
            let numbers: Vec<String> = numbers.iter().map(ToString::to_string).collect();
            numbers.join(", ")
        };
        let mut lines = vec![
            ("id", it.id.to_string()),
            ("sprite_id", it.sprite.to_string()),
            ("Width", it.width.to_string()),
            ("Length", it.length.to_string()),
            ("Stack height", rounded(it.height)),
            ("Allow stack", it.allows_stacking.to_string()),
            ("Allow walk", it.allows_walking.to_string()),
            ("Allow sit", it.allows_sitting.to_string()),
            ("Allow lay", it.allows_lying.to_string()),
            ("Allow recycle", article.is_recyclable.to_string()),
            ("Allow trade", article.is_tradable.to_string()),
            ("Allow marketplace sell", article.is_sellable.to_string()),
            ("Allow gift", article.is_giftable.to_string()),
            ("Allow inventory stack", article.is_stackable.to_string()),
            ("Interaction type", article.behaviour.clone()),
            ("Interaction count", it.states.to_string()),
        ];
        if !it.service.hands_out.is_empty() {
            lines.push(("Vending ids", numbers(&it.service.hands_out)));
        }
        lines.push(("effect id male", it.service.effect_on_men.to_string()));
        lines.push(("effect id female", it.service.effect_on_women.to_string()));
        if !it.heights.is_empty() {
            let heights: Vec<String> = it.heights.iter().map(|&height| rounded(height)).collect();
            lines.push(("Multi height", heights.join(", ")));
        }
        let state = if item.state.chars().count() > LONGEST_STATE {
            let start: String = item.state.chars().take(LONGEST_STATE).collect();
            start + "..."
        } else {
            item.state.clone()
        };
        let (x, y, height) = findings.at;
        let there = [
            ("item id", item.id.to_string()),
            ("user id", item.owner.id.to_string()),
            ("x", x.to_string()),
            ("y", y.to_string()),
            ("z", rounded(height)),
            ("Rotation", findings.rotation.to_string()),
            ("Extradata", state),
            ("State (clicked)", findings.clicked.to_string()),
        ];
        let mut text = format!(
            "Information for item: <b>{}</b>\r\n<b>items_base table</b>\r\n",
            it.name
        );
        // Nothing can go wrong in writing to a text.
        for (name, value) in lines {
            write!(text, "- {name}: {value}\r").unwrap_or_default();
        }
        text.push_str("\r\n<b>items/room</b>\r\n");
        for (name, value) in there {
            write!(text, "- {name}: {value}\r").unwrap_or_default();
        }
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::{rounded, without_face};

    #[test]
    fn a_face_comes_off_with_the_skin_staying() {
        let figure = "hr-1-2.hd-180-7.ch-3-4";
        assert_eq!(
            without_face(figure).as_deref(),
            Some("hr-1-2.hd-99999-7.ch-3-4")
        );
        for none in ["hd-99999-1", "hr-1-2", "hd-180", ""] {
            assert_eq!(without_face(none), None, "{none}");
        }
    }

    #[test]
    fn numbers_have_two_places_and_a_half_goes_up() {
        let numbers = [
            (0.125, "0.13"),
            (1.0, "1.00"),
            (0.994_9, "0.99"),
            (-0.5, "-0.50"),
            (0.995, "1.00"),
        ];
        for (number, text) in numbers {
            assert_eq!(rounded(number), text);
        }
    }
}
