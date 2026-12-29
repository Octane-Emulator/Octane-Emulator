//! What the staff give people, and take from them, by typing it.

use std::hash::{BuildHasher as _, RandomState};

use octane_game::furniture::Gift as Card;
use octane_net::ConnectionId;

use super::{Outcome, Typist, number};
use crate::account::Rank;
use crate::command::Typed;
use crate::furniture::packet::{BADGE, things_are_new};
use crate::hotel::entrance::key;
use crate::hotel::ledger::MOVABLES;
use crate::hotel::{Hotel, Moment};
use crate::housekeeping::records::RankChange;
use crate::housekeeping::{Target, deed};
use crate::insignia::packet::all;
use crate::moderation::Subject;
use crate::shop::{Parcel, notice, packet};
use crate::store::StoreError;

/// What tells somebody that a thing is only for whoever has bought it.
const NOT_TO_BE_GIVEN: &str = "wiredfurni.web_api.error.not_transferable";
/// The most money there is in one present.
const MOST_MONEY: i32 = 1_000_000;
/// The longest badge there can be.
const LONGEST_BADGE: usize = 32;
/// What the client shows when somebody has got a piece of furniture for something.
const A_PIECE: i32 = 6;

/// What is in a present.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Within {
    Piece(i32),
    /// So much money, after which kind.
    Money(i32, i32),
}

/// Reads money as staff type it, such as `credits:500`, `duckets:100` and `points:5:20`.
fn money(typed: &str) -> Option<Within> {
    let typed = typed.to_lowercase();
    let mut parts: Vec<&str> = typed.split(':').collect();
    while parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    let (kind, amount): (i32, &str) = match *parts {
        ["credits", amount] => (-1, amount),
        ["duckets", amount] => (0, amount),
        ["points", kind, amount] => (kind.parse().ok()?, amount),
        _ => return None,
    };
    let amount = amount.parse().ok()?;
    let is_money = (1..=MOST_MONEY).contains(&amount) && kind >= -1;
    is_money.then_some(Within::Money(kind, amount))
}

/// Whether there can be a badge of this name.
fn is_badge(code: &str) -> bool {
    (1..=LONGEST_BADGE).contains(&code.len())
        && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Whom something is given to at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Many {
    /// Everybody in the hotel.
    Hotel,
    /// Everybody in the room.
    Room,
}

impl Hotel {
    /// Tells them something with two things in it filled in.
    fn answer_of(&self, by: ConnectionId, text: &str, otherwise: &str, with: [(&str, &str); 2]) {
        let text = self.texts.say(text, otherwise);
        let text = with
            .iter()
            .fold(text, |text, (sign, value)| text.replace(sign, value));
        self.notify(by, text);
    }

    /// Whether whoever has typed something may do something to this user, or it is themselves.
    pub(super) fn may_act_on_or_is(&self, by: &Typist, other: &Subject) -> bool {
        other.user == by.user || self.ranks.may_act_on(by.rank, other.rank)
    }

    /// Asks who is called this, in the hotel or not. The answer comes later.
    pub(super) fn ask_who(
        &self,
        by: &Typist,
        name: &str,
        then: impl FnOnce(&mut Self, &Typist, Option<Subject>, Moment) + Send + 'static,
    ) {
        let (by, name) = (by.clone(), name.to_owned());
        self.ask_then(
            key(by.user),
            move |store| store.subject_called(&name),
            move |hotel, found, now| match found {
                Ok(found) => then(hotel, &by, found, now),
                Err(error) => tracing::error!(%error, "nobody can say who is called something"),
            },
        );
    }

    /// Gives somebody a badge.
    pub(super) fn give_badge(&self, by: &Typist, typed: &Typed) {
        let Some(name) = typed.argument(0) else {
            return self.answer(
                by,
                "commands.error.cmd_badge.forgot_username",
                "Please specify an user to give a badge to.",
            );
        };
        let Some(code) = typed.argument(1) else {
            return self.answer_about(
                by,
                "commands.error.cmd_badge.forgot_badge",
                "Please specify an badge to give to %user%.",
                ("%user%", name),
            );
        };
        if typed.arguments() != 2 {
            return;
        }
        let (called, code) = (name.to_owned(), code.to_owned());
        self.ask_who(by, name, move |hotel, by, whom, _| {
            let Some(whom) = whom else {
                return hotel.answer(
                    by,
                    "commands.error.cmd_badge.unknown_user",
                    "Target Habbo does not exist.",
                );
            };
            let (id, sender) = (by.id, by.name.clone());
            let codes = [code];
            hotel.ask_then(
                key(whom.user),
                move |store| Ok((store.give_badges(whom.user, &codes)?, codes)),
                move |hotel, given, _| {
                    let Ok((given, [code])) = given else { return };
                    let here = hotel.here(whom.user);
                    let badge = given.into_iter().flatten().next();
                    let with = [("%user%", called.as_str()), ("%badge%", code.as_str())];
                    let (text, otherwise) = match (&badge, here) {
                        (Some(_), _) => (
                            "commands.succes.cmd_badge.given",
                            "Given %badge% to %user%!",
                        ),
                        (None, Some(_)) => (
                            "commands.error.cmd_badge.already_owned",
                            "%user% already owns %badge%",
                        ),
                        (None, None) => (
                            "commands.error.cmd_badge.already_owns",
                            "User %user% already owns %badge%.",
                        ),
                    };
                    if let Some((here, badge)) = here.zip(badge) {
                        hotel.badge_here(here, &badge, &sender);
                        hotel.tell(here, things_are_new(&[(BADGE, vec![badge.id])]));
                        hotel.tell(
                            here,
                            notice::badge_notice(&badge.code, &hotel.hails_badge()),
                        );
                    }
                    hotel.answer_of(id, text, otherwise, with);
                },
            );
        });
    }

    /// What people hear when they get a badge.
    fn hails_badge(&self) -> String {
        self.texts.say(
            "commands.generic.cmd_badge.received",
            "Yahoooo! You've received a badge!",
        )
    }

    /// Takes a badge from somebody.
    pub(super) fn take_badge(&self, by: &Typist, typed: &Typed) {
        let (name, code) = match (typed.arguments(), typed.argument(0), typed.argument(1)) {
            (2, Some(name), Some(code)) => (name, code.to_owned()),
            (0, ..) => {
                return self.answer(
                    by,
                    "commands.error.cmd_take_badge.forgot_username",
                    "No username specified!",
                );
            }
            (1, ..) => {
                return self.answer(
                    by,
                    "commands.error.cmd_take_badge.forgot_badge",
                    "No badge specified!",
                );
            }
            _ => {
                return self.answer(
                    by,
                    "commands.description.cmd_take_badge",
                    ":takebadge <username> <badge>",
                );
            }
        };
        let called = name.to_owned();
        self.ask_who(by, name, move |hotel, by, whom, _| {
            let Some(whom) = whom else {
                let nobody = "generic.user.not_found";
                return hotel.answer_about(by, nobody, "%user% not found.", ("%user%", &called));
            };
            if !hotel.may_act_on_or_is(by, &whom) {
                return hotel.refuse(by);
            }
            hotel.strip_of(by.id, whom.user, called, code);
        });
    }

    fn strip_of(&self, by: ConnectionId, user: i32, called: String, code: String) {
        self.ask_then(
            key(user),
            move |store| {
                let badges = store.insignia(user)?;
                let own = badges
                    .into_iter()
                    .find(|own| own.code.eq_ignore_ascii_case(&code));
                let had = own.is_some();
                store.strip_insignia(user, &[own.map_or(code.clone(), |own| own.code)])?;
                Ok((had, code, store.insignia(user)?, store.insignia_worn(user)?))
            },
            move |hotel, left, _| {
                let Ok((had, code, badges, worn)) = left else {
                    return;
                };
                if let Some(guest) = hotel.guest_called(user) {
                    guest.lose_badge(&code);
                }
                if let Some(here) = hotel.here(user) {
                    if !had {
                        return hotel.answer_of(
                            by,
                            "commands.error.cmd_take_badge.no_badge",
                            "%username% does not have %badge%!",
                            [("%username%", &called), ("%badge%", &code)],
                        );
                    }
                    hotel.tell(here, all(&badges));
                    if hotel.whereabouts(here).is_some() {
                        hotel.show_insignia(here, user, &worn);
                    }
                }
                let taken = "commands.succes.cmd_take_badge";
                hotel.notify(by, hotel.texts.say(taken, "Badge has been taken!"));
            },
        );
    }

    /// Everybody of these, as users.
    fn users_among(&self, by: &Typist, whom: Many) -> Vec<i32> {
        let people = match whom {
            Many::Hotel => self.everybody(),
            Many::Room => self.people_in(by.room),
        };
        let guests = people.into_iter().filter_map(|id| self.guest(id));
        guests.map(|guest| guest.account.id).collect()
    }

    /// Gives a badge to many who do not have it.
    pub(super) fn give_badge_to_many(&self, by: &Typist, typed: &Typed, whom: Many) {
        let Some(code) = typed.only_argument() else {
            let text = match whom {
                Many::Hotel => "commands.error.cmd_massbadge.no_badge",
                Many::Room => "commands.error.cmd_roombadge.no_badge",
            };
            return self.answer(by, text, "No badge specified!");
        };
        if !is_badge(code) {
            return self.answer(
                by,
                "commands.error.cmd_badge.invalid_code",
                "A badge code is 1 to 32 letters, digits or underscores.",
            );
        }
        let (users, codes) = (self.users_among(by, whom), [code.to_owned()]);
        self.ask_then(
            key(by.user),
            move |store| {
                let mut given = Vec::new();
                for user in users {
                    match store.give_badges(user, &codes) {
                        Ok(badges) => {
                            given.extend(badges.into_iter().flatten().map(|badge| (user, badge)));
                        }
                        Err(error) => tracing::error!(user, %error, "one of many gets no badge"),
                    }
                }
                Ok(given)
            },
            |hotel, given, _| {
                for (user, badge) in given.unwrap_or_default() {
                    if let Some(id) = hotel.here(user) {
                        hotel.badge_here(id, &badge, "");
                        hotel.tell(id, notice::badge_notice(&badge.code, &hotel.hails_badge()));
                    }
                }
            },
        );
    }

    /// Gives somebody another rank for good.
    pub(super) fn give_rank_to(&self, by: &Typist, typed: &Typed) -> Outcome {
        let usage = |text: &str, otherwise: &str| {
            let usage = "commands.description.cmd_give_rank";
            let usage = self.texts.say(usage, ":giverank <username> <rank>");
            self.notify(by.id, self.texts.say(text, otherwise) + &usage);
        };
        let Some(name) = typed.argument(0) else {
            let text = "commands.error.cmd_give_rank.missing_username";
            usage(text, "Missing username. Usage: ");
            return Outcome::Done;
        };
        let Some(which) = typed.argument(1) else {
            let text = "commands.error.cmd_give_rank.missing_rank";
            usage(text, "Missing rank. Usage: ");
            return Outcome::Done;
        };
        let is_number = which.chars().all(char::is_numeric);
        let rank = if typed.arguments() != 2 {
            None
        } else if is_number {
            let Ok(which) = which.parse() else {
                return Outcome::Failed;
            };
            self.ranks.find(which)
        } else {
            self.rank_called(which)
        };
        let Some(rank) = rank.cloned() else {
            self.answer_of(
                by.id,
                "commands.errors.cmd_give_rank.not_found",
                "Rank %id% could not be given to %username% as it does not exist!",
                [("%id%", which), ("%username%", name)],
            );
            return Outcome::Done;
        };
        if !self.ranks.may_act_on(by.rank, rank.id) {
            self.answer_of(
                by.id,
                "commands.error.cmd_give_rank.higher",
                "You cannot rank %username% to a higher rank than you are!",
                [("%username%", name), ("%id%", &rank.name)],
            );
            return Outcome::Done;
        }
        let called = name.to_owned();
        self.ask_who(by, name, move |hotel, by, whom, now| {
            let with = [
                ("%username%", called.as_str()),
                ("%id%", rank.name.as_str()),
            ];
            let Some(whom) = whom else {
                let nobody = "commands.error.cmd_give_rank.user_offline";
                return hotel.answer_of(by.id, nobody, "%username% is not online!", with);
            };
            if whom.user == by.user || !hotel.ranks.may_act_on(by.rank, whom.rank) {
                return hotel.answer_of(
                    by.id,
                    "commands.error.cmd_give_rank.higher.other",
                    "%username% has an higher rank than you and thus cannot change it!",
                    with,
                );
            }
            hotel.promote_to(by, &whom, rank, called, now);
        });
        Outcome::Done
    }

    /// The rank of this name, however it is written.
    pub(super) fn rank_called(&self, name: &str) -> Option<&Rank> {
        let name = name.to_lowercase();
        self.ranks
            .iter()
            .find(|rank| rank.name.to_lowercase() == name)
    }

    fn promote_to(&self, by: &Typist, whom: &Subject, rank: Rank, called: String, now: Moment) {
        let (user, before) = (whom.user, whom.rank);
        let here = self.here(user).and_then(|id| self.guest(id));
        let badges = here.map(|guest| (guest.account.rank.badge.clone(), rank.badge.clone()));
        let change = RankChange {
            user,
            rank: rank.id,
            by: (by.user, by.name.clone()),
            via: "give_rank".to_owned(),
            term: None,
            badges,
            at: now.seconds(),
        };
        let address = self.sessions.get(&by.id);
        let address = address.map(|session| session.caller.address.to_string());
        let detail = format!("fromRankId={before} rankId={} via=give_rank", rank.id);
        let deed = deed(
            (by.user, by.name.clone()),
            &address.unwrap_or_default(),
            ("user.set_rank", Target::User(user), ""),
            &detail,
            now.seconds(),
        );
        let id = by.id;
        self.ask_then(
            key(user),
            move |store| {
                let badge = store.set_rank(&change)?;
                store.enter(&deed)?;
                Ok(badge)
            },
            move |hotel, badge, now| match badge {
                Ok(badge) => {
                    hotel.give_rank(user, rank.id, badge.as_ref(), now);
                    hotel.answer_of(
                        id,
                        "commands.succes.cmd_give_rank.updated",
                        "%username% has been given the rank %id%",
                        [("%id%", &rank.name), ("%username%", &called)],
                    );
                }
                Err(error) => {
                    tracing::error!(user, %error, "somebody does not get a rank");
                    let text = "commands.error.generic";
                    let otherwise = "Something went wrong running that command.";
                    hotel.notify(id, hotel.texts.say(text, otherwise));
                }
            },
        );
    }

    /// The number of the piece somebody has typed, or `None` once they are told why it is none.
    fn piece_typed(&self, by: &Typist, typed: Option<&str>) -> Option<i32> {
        let Some(item) = number(typed).filter(|&item| item > 0) else {
            self.answer(
                by,
                "commands.error.cmd_gift.not_a_number",
                "Only positive numbers",
            );
            return None;
        };
        let Some(article) = self.catalogue.article(item) else {
            let text = "commands.error.cmd_gift.not_found";
            let with = ("%itemid%", item.to_string());
            self.answer_about(by, text, "%itemid% not found!", (with.0, &with.1));
            return None;
        };
        if article.definition.is_web_box() {
            self.tell(by.id, notice::notice(NOT_TO_BE_GIVEN, &[]));
            return None;
        }
        Some(item)
    }

    /// Any of the boxes that presents come in and the hotel has.
    fn wrapping(&self) -> Option<i32> {
        let boxes = &self.shop.wrapping().boxes;
        let any = RandomState::new().hash_one(());
        let from = any.checked_rem(u64::try_from(boxes.len()).ok()?)?;
        let from = usize::try_from(from).ok()?;
        let (before, after) = boxes.split_at_checked(from)?;
        let mut boxes = after.iter().chain(before).map(|&(_, article)| article);
        boxes.find(|&article| self.catalogue.article(article).is_some())
    }

    /// What a present from the hotel is, for whoever it is.
    fn parcel_for(&self, to: i32, message: &str, money: Option<(i32, i32)>) -> Option<Parcel> {
        Some(Parcel {
            to,
            wrapping: self.wrapping()?,
            costs: 0,
            card: Card {
                message: message.replace('\t', " "),
                sender: ("0".to_owned(), "0".to_owned()),
                is_trusted: true,
                money,
                ..Card::default()
            },
        })
    }

    fn not_sent(&self, by: &Typist) {
        self.answer(
            by,
            "commands.error.cmd_gift.failed",
            "The gift could not be sent.",
        );
    }

    /// Sends somebody a present from the hotel, with furniture or money in it.
    pub(super) fn send_gift(&self, by: &Typist, typed: &Typed) {
        let (Some(name), Some(what)) = (typed.argument(0), typed.argument(1)) else {
            let usage = "commands.description.cmd_gift";
            return self.answer(by, usage, ":gift <username> <itemid>");
        };
        let within = money(what).or_else(|| self.piece_typed(by, Some(what)).map(Within::Piece));
        let Some(within) = within else { return };
        let (called, message) = (name.to_owned(), typed.text(2));
        self.ask_who(by, name, move |hotel, by, whom, _| {
            let Some(whom) = whom else {
                let nobody = "commands.error.cmd_gift.user_not_found";
                let about = ("%username%", called.as_str());
                return hotel.answer_about(by, nobody, "%username% not found online.", about);
            };
            let (article, money, what) = match within {
                Within::Piece(item) => {
                    let article = hotel.catalogue.article(item);
                    let name = article.map(|article| article.definition.name.clone());
                    (Some(item), None, name.unwrap_or_default())
                }
                Within::Money(kind, amount) => {
                    let kind_is = match kind {
                        -1 => "Credits".to_owned(),
                        0 => "Duckets".to_owned(),
                        kind => format!("ActivityPoints_{kind}"),
                    };
                    (None, Some((kind, amount)), format!("{amount} {kind_is}"))
                }
            };
            let Some(parcel) = hotel.parcel_for(whom.user, &message, money) else {
                return hotel.not_sent(by);
            };
            let by = by.clone();
            hotel.ask_then(
                MOVABLES,
                move |store| Ok((store.send_present(article, &parcel)?, parcel)),
                move |hotel, sent, now| {
                    let Ok((gift, parcel)) = sent else {
                        return hotel.not_sent(&by);
                    };
                    hotel.answer_of(
                        by.id,
                        "commands.succes.cmd_gift",
                        "Send %itemname% to %username%!",
                        [("%username%", &called), ("%itemname%", &what)],
                    );
                    hotel.deliver(&parcel, gift, now);
                },
            );
        });
    }

    /// Sends the same piece to many, each in a box of its own.
    pub(super) fn send_gift_to_many(&self, by: &Typist, typed: &Typed, whom: Many) {
        if typed.arguments() == 0 {
            let (usage, otherwise) = match whom {
                Many::Hotel => ("commands.description.cmd_massgift", ":massgift <itemid>"),
                Many::Room => (
                    "commands.description.cmd_roomgift",
                    ":roomgift <item_id> [message]",
                ),
            };
            return self.answer(by, usage, otherwise);
        }
        let Some(item) = self.piece_typed(by, typed.argument(0)) else {
            return;
        };
        if self.wrapping().is_none() {
            return self.not_sent(by);
        }
        let message = typed.text(1);
        let users = self.users_among(by, whom);
        let parcels: Vec<Parcel> = users
            .into_iter()
            .filter_map(|user| self.parcel_for(user, &message, None))
            .collect();
        self.ask_then(
            MOVABLES,
            move |store| {
                let sent = parcels.into_iter().filter_map(|parcel| {
                    let gift = store.send_present(Some(item), &parcel);
                    let gift = gift.inspect_err(
                        |error| tracing::error!(user = parcel.to, %error, "one of many gets no gift"),
                    );
                    Some((parcel, gift.ok()?))
                });
                Ok(sent.collect::<Vec<_>>())
            },
            move |hotel, sent: Result<_, StoreError>, now| {
                for (parcel, gift) in sent.unwrap_or_default() {
                    match (whom, hotel.here(parcel.to)) {
                        (Many::Room, Some(id)) => {
                            hotel.pocket(id, gift, now);
                            hotel.tell(id, packet::rewarded(A_PIECE));
                        }
                        _ => hotel.deliver(&parcel, gift, now),
                    }
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{Within, is_badge, money};

    #[test]
    fn money_is_typed_with_its_kind() {
        assert_eq!(money("Credits:500"), Some(Within::Money(-1, 500)));
        assert_eq!(money("duckets:1:"), Some(Within::Money(0, 1)));
        assert_eq!(money("points:5:20"), Some(Within::Money(5, 20)));
        for none in [
            "500",
            "credits:0",
            "credits:1000001",
            "points:-2:5",
            "points:5",
        ] {
            assert_eq!(money(none), None, "{none}");
        }
    }

    #[test]
    fn a_badge_is_a_word() {
        assert!(is_badge("ACH_Login1") && is_badge(&"A".repeat(32)));
        assert!(!is_badge("") && !is_badge("A-B") && !is_badge(&"A".repeat(33)));
    }
}
