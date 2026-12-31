//! Money that the staff give or take, and that people give each other.

use octane_net::ConnectionId;

use super::{Hotel, Typist, number};
use crate::command::Typed;
use crate::hotel::Message;
use crate::hotel::money::{News, Remark, Sequel};
use crate::purse::{Booking, Currency, whole};
use crate::store::StoreError;

/// Said to whoever types what is no number, in the words of the hotel for each of them.
const NO_NUMBER: &str = "Please use a valid number.";

/// Who is given something all at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Crowd {
    /// Everybody in the room.
    Room,
    /// Everybody in the hotel.
    Hotel,
}

/// A kind of money the staff can give, with what is said of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Credits,
    Duckets,
    Points,
}

impl Kind {
    /// What the hotel's texts call it.
    const fn name(self) -> &'static str {
        match self {
            Self::Credits => "credits",
            Self::Duckets => "duckets",
            Self::Points => "points",
        }
    }

    const fn received(self) -> &'static str {
        match self {
            Self::Credits => "Whoah! You've received %amount% credits!",
            Self::Duckets => "Whoah! You've received %amount% duckets!",
            Self::Points => "Whoah! You've received %amount% %type%!",
        }
    }

    const fn sent(self) -> &'static str {
        match self {
            Self::Credits => "%amount% credits send to %user%!",
            Self::Duckets => "%amount% duckets send to %user%!",
            Self::Points => "%amount% %type% send to %user%!",
        }
    }

    const fn failed(self) -> &'static str {
        match self {
            Self::Credits => "The credits of %user% could not be changed.",
            Self::Duckets => "The duckets of %user% could not be changed.",
            Self::Points => "The points of %user% could not be changed.",
        }
    }

    /// Which command it is for one, for a room, and for the whole hotel.
    const fn command(self, crowd: Option<Crowd>) -> &'static str {
        match (self, crowd) {
            (Self::Credits, None) => "cmd_credits",
            (Self::Duckets, None) => "cmd_duckets",
            (Self::Points, None) => "cmd_points",
            (Self::Credits, Some(Crowd::Room)) => "cmd_roomcredits",
            (Self::Duckets, Some(Crowd::Room)) => "cmd_roompixels",
            (Self::Points, Some(Crowd::Room)) => "cmd_roompoints",
            (Self::Credits, Some(Crowd::Hotel)) => "cmd_masscredits",
            (Self::Duckets, Some(Crowd::Hotel)) => "cmd_massduckets",
            (Self::Points, Some(Crowd::Hotel)) => "cmd_masspoints",
        }
    }
}

/// Money for somebody, or, below zero, from them.
#[derive(Debug, Clone, Copy)]
struct Gift<'a> {
    kind: Kind,
    currency: Currency,
    amount: i32,
    /// What was typed for whoever gets it.
    name: &'a str,
}

impl Hotel {
    /// Gives credits to somebody, who need not be in the hotel.
    pub(super) fn give_credits(&mut self, by: &Typist, typed: &Typed) {
        let (Some(name), Some(amount), 2) =
            (typed.argument(0), typed.argument(1), typed.arguments())
        else {
            return self.answer_kind(by.id, Kind::Credits, "invalid_amount", NO_NUMBER);
        };
        let online = self.person(name).and_then(|id| self.guest(id));
        if let Some(them) = online.map(|guest| (guest.account.id, guest.account.rank.id)) {
            self.payee_found(by.id, name, amount, Ok(Some(them)));
            return;
        }
        let (by, name, amount) = (by.id, name.to_owned(), amount.to_owned());
        let wanted = name.clone();
        self.desk.ask(
            by.get(),
            move |store| store.user_called(&wanted),
            move |them| {
                Message::Money(News::PayeeFound {
                    by,
                    name,
                    amount,
                    them,
                })
            },
        );
    }

    /// Whoever is to be given credits is known.
    pub(in crate::hotel) fn payee_found(
        &mut self,
        by: ConnectionId,
        name: &str,
        amount: &str,
        them: Result<Option<(i32, i32)>, StoreError>,
    ) {
        let them = them.unwrap_or_else(|error| {
            tracing::error!(%error, "nobody can say who is to be given credits");
            None
        });
        let Some(them) = them else {
            let text = self.texts.say(
                "commands.error.cmd_credits.user_not_found",
                "Could net send %amount% credits to %user%. %user% does not exist.",
            );
            let text = text.replace("%amount%", amount).replace("%user%", name);
            return self.notify(by, text);
        };
        let Some(amount) = number(Some(amount)).filter(|&amount| amount != 0) else {
            return self.answer_kind(by, Kind::Credits, "invalid_amount", NO_NUMBER);
        };
        self.give(
            by,
            them,
            Gift {
                kind: Kind::Credits,
                currency: Currency::CREDITS,
                amount,
                name,
            },
        );
    }

    /// Gives duckets or points to somebody in the hotel.
    pub(super) fn give_to_one(&self, by: &Typist, kind: Kind, typed: &Typed) {
        let is_whole = match kind {
            Kind::Points => typed.arguments() >= 2,
            Kind::Credits | Kind::Duckets => typed.arguments() == 2,
        };
        let (Some(name), Some(amount), true) = (typed.argument(0), typed.argument(1), is_whole)
        else {
            return self.answer_kind(by.id, kind, "invalid_amount", NO_NUMBER);
        };
        let Some(guest) = self.person(name).and_then(|id| self.guest(id)) else {
            let text = format!("commands.error.cmd_{}.user_offline", kind.name());
            let otherwise = "User %user% could not be found.";
            return self.answer_about(by, &text, otherwise, ("%user%", name));
        };
        let them = (guest.account.id, guest.account.rank.id);
        let mut currency = match kind {
            Kind::Points => self.house.money.primary,
            Kind::Credits | Kind::Duckets => Currency::DUCKETS,
        };
        if kind == Kind::Points && typed.arguments() == 3 {
            match number(typed.argument(2)) {
                Some(typed) if self.are_points(typed) => currency = Currency::new(typed),
                _ => return self.tell_currencies(by.id, "cmd_points"),
            }
        }
        let Some(amount) = number(Some(amount)).filter(|&amount| amount != 0) else {
            return self.answer_kind(by.id, kind, "invalid_amount", NO_NUMBER);
        };
        self.give(
            by.id,
            them,
            Gift {
                kind,
                currency,
                amount,
                name,
            },
        );
    }

    /// Whether there are points with this number in the hotel. Credits have one as well, and a permission of their own.
    fn are_points(&self, currency: i32) -> bool {
        let money = &self.house.money;
        currency == money.primary.get() || money.shown.contains(&currency.to_string())
    }

    /// Gives something to somebody, or takes it, which not everybody may of everybody.
    fn give(&self, by: ConnectionId, (user, rank): (i32, i32), gift: Gift<'_>) {
        let Some(staff) = self.guest(by).map(|guest| &guest.account) else {
            return;
        };
        let may_take = user == staff.id || self.ranks.may_act_on(staff.rank.id, rank);
        if gift.amount < 0 && !may_take {
            return self.notify(
                by,
                self.texts.say(
                    "commands.error.cmd_ban.target_rank_higher",
                    "The Habbo you want to ban has a higher rank than you.",
                ),
            );
        }
        let command = gift.kind.command(None);
        let mut booking = Booking::by_command(user, gift.currency, gift.amount, command, staff.id);
        if !self.connections.contains_key(&user) {
            "offline".clone_into(&mut booking.note);
        }
        let to_staff = |text: String| Remark {
            user: staff.id,
            text: text.replace("%user%", gift.name),
            reaches_front: false,
        };
        let name = gift.kind.name();
        let sequel = Sequel {
            done: vec![
                Remark {
                    user,
                    text: self.word_of(
                        &format!("commands.generic.cmd_{name}.received"),
                        gift.kind.received(),
                        gift.currency,
                        gift.amount,
                    ),
                    reaches_front: true,
                },
                to_staff(self.word_of(
                    &format!("commands.succes.cmd_{name}.send"),
                    gift.kind.sent(),
                    gift.currency,
                    gift.amount,
                )),
            ],
            not_enough: None,
            failed: Some(to_staff(self.texts.say(
                &format!("commands.error.cmd_{name}.failed"),
                gift.kind.failed(),
            ))),
        };
        self.book(vec![booking], sequel);
    }

    /// A text about so much of a currency.
    fn word_of(&self, text: &str, otherwise: &str, currency: Currency, amount: i32) -> String {
        self.texts
            .say(text, otherwise)
            .replace("%amount%", &amount.to_string())
            .replace("%type%", &self.name_of(currency))
    }

    /// Gives something to everybody at once.
    pub(super) fn give_to_all(&self, by: &Typist, kind: Kind, crowd: Crowd, typed: &Typed) {
        let mut currency = match kind {
            Kind::Credits => Currency::CREDITS,
            Kind::Duckets => Currency::DUCKETS,
            Kind::Points => self.house.money.primary,
        };
        // Both kinds of crowd have the same texts.
        let texts = format!("mass{}", kind.name());
        let no_number = || {
            let text = format!("commands.error.cmd_{texts}.invalid_amount");
            self.answer(by, &text, NO_NUMBER);
        };
        match (kind, typed.arguments()) {
            (_, 1) => {}
            (Kind::Points, 2) => match number(typed.argument(1)) {
                Some(typed) => currency = Currency::new(typed),
                None => return self.tell_currencies(by.id, "cmd_masspoints"),
            },
            _ => return no_number(),
        }
        if kind == Kind::Points && !self.house.money.shown.contains(&currency.get().to_string()) {
            return self.tell_currencies(by.id, "cmd_masspoints");
        }
        let Some(amount) = number(typed.argument(0)) else {
            return no_number();
        };
        if amount == 0 {
            return;
        }

        let people = match crowd {
            Crowd::Room => self.people_in(by.room),
            Crowd::Hotel => self.everybody(),
        };
        let text = self.word_of(
            &format!("commands.generic.cmd_{}.received", kind.name()),
            kind.received(),
            currency,
            amount,
        );
        for id in people {
            let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
                continue;
            };
            if amount < 0 && user != by.user && !self.may_act_on(by, id) {
                continue;
            }
            let command = kind.command(Some(crowd));
            let booking = Booking::by_command(user, currency, amount, command, by.user);
            let remark = Remark {
                user,
                text: text.clone(),
                reaches_front: kind == Kind::Points && crowd == Crowd::Hotel,
            };
            let sequel = Sequel {
                done: vec![remark],
                ..Sequel::default()
            };
            self.book(vec![booking], sequel);
        }
    }

    /// Tells them which currencies there are to choose from.
    fn tell_currencies(&self, by: ConnectionId, command: &str) {
        let text = self.texts.say(
            &format!("commands.error.{command}.invalid_type"),
            "Invalid points type. Choose from: %types%",
        );
        let shown = self.house.money.shown.join(", ");
        self.notify(by, text.replace("%types%", &shown));
    }

    fn answer_kind(&self, by: ConnectionId, kind: Kind, what: &str, otherwise: &str) {
        let text = format!("commands.error.cmd_{}.{what}", kind.name());
        self.notify(by, self.texts.say(&text, otherwise));
    }

    /// Somebody gives some of what they have to somebody else in the hotel.
    pub(super) fn pay_somebody(&self, by: &Typist, typed: &Typed) {
        let (Some(name), Some(amount), Some(currency), 3) = (
            typed.argument(0),
            typed.argument(1),
            typed.argument(2),
            typed.arguments(),
        ) else {
            return self.answer(
                by,
                "essentials.cmd_pay.incorrect.usage",
                "Missing arguments for pay command!",
            );
        };
        let Some(amount) = whole(amount) else {
            return self.answer(
                by,
                "essentials.cmd_pay.invalid_amount",
                "Invalid amount! Please use a positive value.",
            );
        };
        let Some((currency, called)) = self.house.money.meant(currency) else {
            return self.answer_about(
                by,
                "essentials.cmd_pay.invalid_type",
                "The currency %type% does not exist!",
                ("%type%", currency),
            );
        };
        let Some(them) = self.person(name).and_then(|id| self.guest(id)) else {
            return self.answer_about(
                by,
                "essentials.cmd_pay.user_offline",
                "%username% is not online.",
                ("%username%", name),
            );
        };
        let them = &them.account;
        if them.id == by.user {
            return self.answer(
                by,
                "essentials.cmd_pay.self",
                "You cannot pay yourself, silly!",
            );
        }

        let remark = |user, who: &str, text: &str, otherwise: &str| Remark {
            user,
            text: self
                .texts
                .say(&format!("essentials.cmd_pay.{text}"), otherwise)
                .replace("%username%", who)
                .replace("%amount%", &amount.to_string())
                .replace("%type%", called),
            reaches_front: user != by.user,
        };
        let sequel = Sequel {
            done: vec![
                remark(
                    them.id,
                    &by.name,
                    "received",
                    "%username% has paid you %amount% %type%!",
                ),
                remark(
                    by.user,
                    &them.name,
                    "transferred",
                    "You paid %username% %amount% %type%!",
                ),
            ],
            not_enough: Some(remark(
                by.user,
                &them.name,
                "not_enough",
                "Cannot pay %username%. You don't have %amount% %type%!",
            )),
            failed: Some(remark(
                by.user,
                &them.name,
                "failed",
                "The payment to %username% could not be made.",
            )),
        };
        self.book(
            Booking::payment(by.user, them.id, currency, amount).into(),
            sequel,
        );
    }
}
