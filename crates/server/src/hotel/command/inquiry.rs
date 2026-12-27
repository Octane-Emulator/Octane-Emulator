//! All there is to know of somebody.

use std::fmt::Write as _;

use polaris_game::Rights;

use super::{Hotel, Moment, Typist, key, may};
use crate::account::Account;
use crate::command::Typed;
use crate::command::packet::alert;
use crate::date::DateFormat;
use crate::hotel::Message;
use crate::hotel::moderation::News;
use crate::moderation::{Banishment, Portrait};
use crate::shop::in_open_map_order;
use crate::store::StoreError;

const HIDES_MAIL: &str = "acc_hide_mail";
const HIDES_ADDRESS: &str = "acc_hide_ip";

impl Hotel {
    pub(super) fn ask_about(&self, by: &Typist, typed: &Typed, now: Moment) {
        let Some(name) = typed.argument(0) else {
            return self.answer(
                by,
                "commands.error.cmd_userinfo.forgot_username",
                "Please provide an username!",
            );
        };
        let (by, name, now) = (by.clone(), name.to_owned(), now.seconds());
        let wanted = name.clone();
        self.desk.ask(
            key(by.user),
            move |store| Ok(store.portrait(&wanted, now)?.map(Box::new)),
            move |found| Message::Moderation(by.id, Box::new(News::Portrayed(by, name, found))),
        );
    }

    /// Whoever was asked about is known.
    pub(in crate::hotel) fn portray(
        &self,
        by: &Typist,
        name: &str,
        found: Result<Option<Box<Portrait>>, StoreError>,
    ) {
        let found = found.unwrap_or_else(|error| {
            tracing::error!(%error, "nobody can say who somebody is");
            None
        });
        let Some(whom) = found else {
            return self.answer_about(
                by,
                "commands.error.cmd_userinfo.not_found",
                "User %user% not found!",
                ("%user%", name),
            );
        };
        let here = self
            .connections
            .get(&whom.user)
            .and_then(|&id| self.guest(id));
        let mut told = self.who_it_is(&whom, here.map(|guest| &guest.account));
        told.push_str(&self.what_they_have(&whom));
        if let Some(guest) = here {
            told.push_str(&self.what_they_do(&guest.account, guest.stay().map(|stay| stay.room)));
        }
        if !whom.names.is_empty() {
            told.push_str("\r<b>Latest name changes:<b><br/>");
            for (at, name) in &whom.names {
                let _ = write!(told, "{} : {name}<br/>", self.time_of(*at));
            }
        }
        if here.is_some() {
            let _ = write!(told, "\r<b>Other accounts ({}):</b>\r", whom.others.len());
            told.push_str("<b>Username,\tID,\tDate register,\tDate last online</b>\r");
            for other in &whom.others {
                let (joined, last) = (self.time_of(other.joined), self.time_of(other.last_here));
                let _ = write!(
                    told,
                    "{},\t{},\t{joined},\t{last}\r",
                    other.name, other.user
                );
            }
        }
        self.tell(by.id, alert(&told));
    }

    fn time_of(&self, at: i64) -> String {
        DateFormat::new("yyyy-MM-dd HH:mm:ss").write(at, &self.house.timezone)
    }

    /// One of the headings, in the hotel's words.
    fn heading(&self, name: &str, otherwise: &str) -> String {
        self.texts
            .say(&format!("command.cmd_userinfo.{name}"), otherwise)
    }

    fn line(&self, name: &str, otherwise: &str, value: impl std::fmt::Display) -> String {
        format!("{}: {value}\r", self.heading(name, otherwise))
    }

    fn yes_or_no(&self, is_so: bool) -> String {
        if is_so {
            self.texts.say("generic.yes", "Yes")
        } else {
            self.texts.say("generic.no", "No")
        }
    }

    fn who_it_is(&self, whom: &Portrait, here: Option<&Account>) -> String {
        let rank = self.ranks.find(whom.rank);
        let hides = |what| rank.is_some_and(|rank| may(rank, what, Rights::Owner));
        let mut told = format!(
            "{}:  <b>{}</b> (<b>{}</b>)\r",
            self.heading("userinfo", "Userinfo"),
            whom.name,
            whom.user
        );
        told.push_str(&self.line("user_id", "ID", whom.user));
        told.push_str(&self.line("user_name", "Username", &whom.name));
        let motto = whom.motto.replace('<', "[").replace('>', "]");
        told.push_str(&self.line("motto", "Motto", motto));
        let rank_name = rank.map_or("", |rank| &rank.name);
        let rank_line = format!("{rank_name} ({}) ", whom.rank);
        told.push_str(&self.line("rank", "Rank", rank_line));
        told.push_str(&self.line("online", "Online", self.yes_or_no(here.is_some())));
        if !hides(HIDES_MAIL) {
            told.push_str(&self.line("email", "Email", &whom.mail));
        }
        if !hides(HIDES_ADDRESS) {
            told.push_str(&self.line("ip_register", "Register IP", &whom.first_address));
            if here.is_some() {
                told.push_str(&self.line("ip_current", "Current IP", &whom.address));
            }
        }
        if let Some(account) = here {
            told.push_str(&self.line("achievement_score", "Score", account.achievement_score));
        }
        told
    }

    /// Their bans, and their money.
    fn what_they_have(&self, whom: &Portrait) -> String {
        let mut told = self.line("total_bans", "Total bans", whom.bans);
        let is_banned = self.yes_or_no(whom.ban.is_some());
        told.push_str(&self.line("banned", "Banned", is_banned));
        told.push('\r');
        if let Some(ban) = &whom.ban {
            let title = self.heading("ban_info", "Recent Ban Info");
            let _ = write!(told, "<b>{title}</b>\r{}\r", self.ban_told(whom, ban));
        }
        let title = self.heading("currencies", "Currencies");
        let _ = write!(told, "<b>{title}</b>\r");
        told.push_str(&self.line("credits", "Credits", whom.credits));
        for currency in in_open_map_order(whom.money.iter().map(|&(currency, _)| currency)) {
            let has = whom.money.iter().find(|&&(other, _)| other == currency);
            let amount = has.map_or(0, |&(_, amount)| amount);
            let name = self.texts.say(&format!("seasonal.name.{currency}"), "");
            let _ = write!(told, "{name}: {amount}\r");
        }
        told.push('\r');
        told
    }

    fn ban_told(&self, whom: &Portrait, ban: &Banishment) -> String {
        format!(
            "Banned User Id: {}\rType: {}\rReason: <i>{}</i>\rModerator Id: {}\rDate: {}\r\
             Expire Date: {}\rIP: {}\rMachineID: {}\rTopic: {}",
            whom.user,
            ban.reach,
            ban.reason,
            ban.staff,
            self.time_of(ban.at),
            self.time_of(ban.until),
            ban.address,
            ban.machine,
            ban.topic
        )
    }

    /// Where they are, and what they let others do.
    fn what_they_do(&self, account: &Account, room: Option<i32>) -> String {
        let title = self.heading("current_activity", "Current Activity");
        let mut told = format!("<b>{title}</b>\r");
        let room = room.and_then(|room| self.open.get(&room));
        let title = self.heading("room", "Room");
        if let Some(room) = room {
            let (name, id) = (&room.record.name, room.record.id);
            let _ = write!(told, "{title}: {name}({id})\r");
        } else {
            let _ = write!(told, "{title}: -");
        }
        let (respect, privacy) = (&account.respect, &account.preferences.privacy);
        told.push_str(&self.line("respect_left", "Respect Left", respect.for_people));
        told.push_str(&self.line("pet_respect_left", "Pet Respect Left", respect.for_pets));
        let mut allows = |name, otherwise, is_so| {
            told.push_str(&self.line(name, otherwise, self.yes_or_no(is_so)));
        };
        allows("allow_trade", "Allow Trade", account.may_trade);
        allows("allow_follow", "Allow Follow", !privacy.blocks_following);
        allows(
            "allow_friend_request",
            "Allow Friend Request",
            !privacy.blocks_friend_requests,
        );
        told
    }
}
