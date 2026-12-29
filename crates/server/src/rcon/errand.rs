//! What a website can have done that the staff do from their own window, and what it can ask of the same things.

use super::data::Data;
use super::reading::Reading;
use super::{Outcome, Reply};
use crate::moderation::packet::Verdict;
use crate::navigator::trim;
use crate::session::{HousekeepingRequest, RoomWish, Tags};

/// What is answered to something that makes no sense.
const INVALID: &str = "housekeeping.error.invalid_input";
/// The longest answer to a call for help.
const LONGEST_ANSWER: usize = 1000;

/// By what names a website asks, in the order it is told of them.
const NAMES: [&str; 31] = [
    "user.kick",
    "user.trade_lock",
    "user.reset_password",
    "user.set_rank",
    "user.grant_item",
    "user.set_hc",
    "user.note.add",
    "user.note.delete",
    "room.open",
    "room.close",
    "room.settings",
    "room.mute",
    "room.kick_all",
    "room.transfer",
    "room.delete",
    "hotel.alert",
    "hotel.maintenance",
    "hotel.maintenance.status",
    "hotel.lockdown",
    "hotel.lockdown.status",
    "hotel.wordfilter.add",
    "hotel.wordfilter.remove",
    "hotel.permission.set",
    "hotel.reload",
    "hotel.dashboard",
    "ban.revoke",
    "ticket.list",
    "ticket.close",
    "ticket.reply",
    "ticket.pick",
    "ticket.release",
];

/// Something the staff do from their own window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Errand {
    /// What they ask there.
    Do(HousekeepingRequest),
    /// To have something read again.
    Read(Reading),
    /// How it is with maintenance.
    Maintenance,
    /// Whether nobody but the highest rank may use the window.
    Lockdown,
    /// How the hotel is doing.
    Overview,
    /// Which calls for help there are.
    Tickets,
    /// To be done with one.
    CloseTicket(i32, Verdict),
    /// To write to whoever has called for help.
    AnswerTicket {
        /// Which call.
        ticket: i32,
        /// What.
        text: String,
        /// Whether that is the end of it.
        closes: bool,
    },
    /// To have a moderator be at one, or the website if that is 0.
    PickTicket {
        /// Which.
        ticket: i32,
        /// Whom.
        moderator: i32,
    },
    /// To have nobody be at one.
    ReleaseTicket(i32),
}

fn invalid() -> Reply {
    Reply::refused(INVALID)
}

/// Everything there can be with it. All of it is read, whatever is asked.
struct Slip {
    user: i32,
    room: i32,
    ban: i32,
    ticket: i32,
    note: i32,
    owner: i32,
    rank: i32,
    seconds: i32,
    minutes: i32,
    hours: i32,
    days: i32,
    article: i32,
    count: i32,
    value: Option<i32>,
    reason: String,
    message: String,
    remark: String,
    recipient: Option<String>,
    word: String,
    replacement: String,
    permission: String,
    target: String,
    mode: String,
    resolution: String,
    is_on: Option<bool>,
    closes: bool,
    wish: RoomWish,
}

impl Slip {
    fn read(data: &mut Data<'_>) -> Self {
        let room = data.number("room_id", 0);
        let mut text = |name| data.text(name, None);
        let wish = RoomWish {
            room,
            name: text("name"),
            description: text("description"),
            max_users: data.some_number("users_max"),
            category: data.some_number("category_id"),
            trade_mode: data.some_number("trade_mode"),
            tags: match data.texts("tags") {
                None => Tags::Same,
                Some(tags) if tags.len() > Tags::MOST => Tags::TooMany,
                Some(tags) => Tags::These(tags),
            },
        };
        let mut text = |name| data.text(name, None).unwrap_or_default();
        Self {
            room,
            wish,
            reason: text("reason"),
            message: text("message"),
            remark: text("note"),
            word: text("word"),
            replacement: text("replacement"),
            permission: text("permission"),
            target: text("target"),
            mode: text("mode"),
            resolution: text("resolution"),
            recipient: data.text("recipient", None),
            user: data.number("user_id", 0),
            ban: data.number("ban_id", 0),
            ticket: data.number("ticket_id", 0),
            note: data.number("note_id", 0),
            owner: data.number("owner_id", 0),
            rank: data.number("rank", 0),
            seconds: data.number("seconds", 0),
            minutes: data.number("minutes", 0),
            hours: data.number("hours", 0),
            days: data.number("days", 0),
            article: data.number("item_id", 0),
            count: data.number("quantity", 0),
            value: data.some_number("value"),
            is_on: data.some_flag("enabled"),
            closes: data.flag("close"),
        }
    }

    /// What is asked of the staff's own window by this name.
    fn request(self, name: &str) -> Result<HousekeepingRequest, Reply> {
        use HousekeepingRequest as Ask;
        Ok(match name {
            "user.kick" => Ask::Kick(self.user, self.reason),
            "user.trade_lock" => Ask::LockTrading(self.user, self.hours, self.reason),
            "user.reset_password" => Ask::ResetPassword(self.user),
            "user.set_rank" => Ask::SetRank {
                user: self.user,
                rank: self.rank,
                seconds: self.seconds,
            },
            "user.grant_item" => Ask::GiveItems {
                user: self.user,
                article: self.article,
                count: self.count,
            },
            "user.set_hc" => Ask::SetClub(self.user, self.days),
            "user.note.add" => Ask::EditNotes {
                action: "add".to_owned(),
                user: self.user,
                note: 0,
                text: self.remark,
            },
            "user.note.delete" => Ask::EditNotes {
                action: "delete".to_owned(),
                user: self.user,
                note: self.note,
                text: String::new(),
            },
            "room.open" => Ask::SetOpen(self.room, true),
            "room.close" => Ask::SetOpen(self.room, false),
            "room.settings" => Ask::SetRoom(self.wish),
            "room.mute" => Ask::MuteRoom(self.room, self.minutes),
            "room.kick_all" => Ask::EmptyRoom(self.room),
            "room.transfer" => Ask::HandOver(self.room, self.owner),
            "room.delete" => Ask::DeleteRoom(self.room),
            "hotel.alert" => {
                let whom = self.recipient.unwrap_or_else(|| "hotel".to_owned());
                Ask::Alert(self.message, whom)
            }
            "hotel.maintenance" => {
                let (action, minutes) = match trim(&self.mode) {
                    // It has a name of its own.
                    "status" => return Err(invalid()),
                    "now" => ("start", 0),
                    mode => (mode, self.minutes),
                };
                Ask::Maintain {
                    action: action.to_owned(),
                    message: self.message,
                    minutes,
                }
            }
            "hotel.lockdown" => Ask::LockDown(self.is_on.ok_or_else(invalid)?),
            "hotel.wordfilter.add" => Ask::EditWords {
                action: "add".to_owned(),
                word: self.word,
                replacement: self.replacement,
            },
            "hotel.wordfilter.remove" => Ask::EditWords {
                action: "remove".to_owned(),
                word: self.word,
                replacement: String::new(),
            },
            "hotel.permission.set" => Ask::SetPermission {
                permission: self.permission,
                rank: self.rank,
                value: self.value.ok_or_else(invalid)?,
            },
            "ban.revoke" => Ask::LiftBan(self.ban),
            _ => {
                let names = NAMES.join(", ");
                return Err(Reply::refused(format!(
                    "Unknown action. Use one of: {names}"
                )));
            }
        })
    }
}

impl Errand {
    pub(super) fn read(data: &mut Data<'_>) -> Result<Self, Reply> {
        let name = data.words("action", usize::MAX, "action is required");
        let slip = Slip::read(data);
        data.verdict()?;
        let ticket = slip.ticket;
        Ok(match trim(&name) {
            "hotel.maintenance.status" => Self::Maintenance,
            "hotel.lockdown.status" => Self::Lockdown,
            "hotel.dashboard" => Self::Overview,
            "hotel.reload" => Self::Read(Reading::in_window(trim(&slip.target))?),
            "ticket.list" => Self::Tickets,
            "ticket.close" => {
                let verdict = match trim(&slip.resolution) {
                    "resolved" => Verdict::Handled,
                    "useless" => Verdict::Useless,
                    "abusive" => Verdict::Abusive,
                    _ => return Err(invalid()),
                };
                Self::CloseTicket(ticket, verdict)
            }
            "ticket.reply" => {
                let text = trim(&slip.message);
                if text.is_empty() || text.encode_utf16().count() > LONGEST_ANSWER {
                    return Err(invalid());
                }
                Self::AnswerTicket {
                    ticket,
                    text: text.to_owned(),
                    closes: slip.closes,
                }
            }
            "ticket.pick" => Self::PickTicket {
                ticket,
                moderator: slip.user.max(0),
            },
            "ticket.release" => Self::ReleaseTicket(ticket),
            name => Self::Do(slip.request(name)?),
        })
    }
}

/// What a website is told when something is not to be done, by what the staff would be told in their window.
#[must_use]
pub fn refusal(why: &str) -> Reply {
    let outcome = match why.strip_prefix("housekeeping.error.").unwrap_or(why) {
        "user_not_found" | "new_owner_not_found" => Outcome::NoUser,
        "room_not_found" | "room_not_active" => Outcome::NoRoom,
        "db_failed" | "hash_failed" | "economy_failed" | "note_failed" | "wordfilter_failed"
        | "permission_failed" | "reload_failed" => Outcome::Failed,
        _ => Outcome::Refused,
    };
    Reply::new(outcome, why)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Errand, INVALID, NAMES};
    use crate::rcon::{Order, RconCare, Reply};

    #[test]
    fn every_name_is_that_of_something() {
        for name in NAMES {
            let read = Order::read(
                "housekeeping",
                &json!({"action": name}),
                &RconCare::default(),
            );
            let is_known = match read {
                Ok(Order::KeepHouse(_)) => true,
                Err(reply) => reply == Reply::refused(INVALID) || name == "hotel.reload",
                Ok(_) => false,
            };
            assert!(is_known, "{name}");
        }
    }

    #[test]
    fn everything_with_it_has_to_be_readable_whatever_is_asked() {
        let read =
            |data: serde_json::Value| Order::read("housekeeping", &data, &RconCare::default());
        assert_eq!(
            read(json!({"action": "ticket.list"})),
            Ok(Order::KeepHouse(Errand::Tickets))
        );
        let odd = json!({"action": "ticket.list", "users_max": "many"});
        assert_eq!(read(odd), Err(Reply::failed()));
        assert_eq!(read(json!({})), Err(Reply::refused("action is required")));
    }
}
