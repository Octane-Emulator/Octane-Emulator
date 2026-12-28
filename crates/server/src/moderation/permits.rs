//! What each thing that moderators do takes, in a hotel that asks for each by itself.
//!
//! Whoever looks after the hotel may do all of it otherwise.

use super::Penalty;
use super::packet::SEES_TICKETS;
use crate::account::Rank;
use crate::session::{ModerationRequest as Request, Pick};

pub(super) const READS_USERS: &str = "acc_modtool_user_logs";
pub(super) const ALERTS: &str = "acc_modtool_user_alert";
pub(crate) const KICKS: &str = "acc_modtool_user_kick";
pub(super) const BANS: &str = "acc_modtool_user_ban";
pub(super) const KNOWS_ROOMS: &str = "acc_modtool_room_info";
pub(super) const READS_ROOMS: &str = "acc_modtool_room_logs";

/// What something takes that a moderator asks for, and to whom it is done. There is nobody where it is not about one user.
///
/// What is not said here takes nothing by itself.
pub(crate) fn needed(request: &Request) -> Option<(&'static str, Option<i32>)> {
    Some(match request {
        Request::Alert(user, _) => (ALERTS, Some(*user)),
        Request::Kick(order) => (KICKS, Some(order.user)),
        Request::Punish(Pick::Ban(_) | Pick::BanComputer, order) => (BANS, Some(order.user)),
        Request::Punish(_, order) => (ALERTS, Some(order.user)),
        Request::AlertRoom { .. } => (ALERTS, None),
        Request::Pick(_) => (SEES_TICKETS, None),
        Request::Evidence(ticket) if *ticket > 0 => (SEES_TICKETS, None),
        Request::Room(room) if *room > 0 => (KNOWS_ROOMS, None),
        Request::RoomLog(room) if *room > 0 => (READS_ROOMS, None),
        Request::UserLog(user) if *user > 0 => (READS_USERS, None),
        _ => return None,
    })
}

/// What doing to somebody what is due to them takes.
pub(crate) const fn needed_for(penalty: Penalty) -> &'static str {
    match penalty {
        Penalty::Ban => BANS,
        Penalty::Warning | Penalty::Mute => ALERTS,
    }
}

/// Whether somebody may press each button of the tool, in the order it asks.
///
/// The last two are to speak to a whole room and to empty it. A hotel that does not ask for each thing by itself has them
/// go by what somebody may know of rooms, as clients have always been told.
pub(super) fn buttons(rank: &Rank, asks_each: bool) -> [bool; 7] {
    let holds = |permission| rank.holds(permission);
    let [reads, speaks, empties] = if asks_each {
        [
            holds(READS_USERS) || holds(READS_ROOMS),
            holds(ALERTS),
            holds(KICKS),
        ]
    } else {
        [holds(READS_USERS), holds(KNOWS_ROOMS), holds(READS_ROOMS)]
    };
    [
        holds(SEES_TICKETS),
        reads,
        holds(ALERTS),
        holds(KICKS),
        holds(BANS),
        speaks,
        empties,
    ]
}

#[cfg(test)]
mod tests {
    use super::{
        ALERTS, BANS, KICKS, KNOWS_ROOMS, READS_ROOMS, READS_USERS, SEES_TICKETS, buttons,
    };
    use crate::account::{Grant, Rank};

    #[test]
    fn buttons_go_by_what_the_hotel_asks_for() {
        let pressed = |permission: &str, asks_each| {
            let rank = Rank {
                permissions: [(permission.to_owned(), Grant::Held)].into(),
                ..Rank::default()
            };
            let pressed = buttons(&rank, asks_each);
            pressed
                .map(|may| if may { '1' } else { '0' })
                .iter()
                .collect::<String>()
        };
        for (permission, together, each) in [
            (SEES_TICKETS, "1000000", "1000000"),
            (READS_USERS, "0100000", "0100000"),
            (ALERTS, "0010000", "0010010"),
            (KICKS, "0001000", "0001001"),
            (BANS, "0000100", "0000100"),
            (KNOWS_ROOMS, "0000010", "0000000"),
            (READS_ROOMS, "0000001", "0100000"),
        ] {
            assert_eq!(pressed(permission, false), together, "{permission}");
            assert_eq!(pressed(permission, true), each, "{permission} by itself");
        }
    }
}
