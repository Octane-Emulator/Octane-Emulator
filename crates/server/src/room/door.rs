//! Who gets into a room.
//!
//! The rules are the reference implementation's and in its order, and only that: what comes of them
//! is the hotel's business.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::{Access, GroupRank, RoomRecord, Standing};
use crate::account::Rank;

/// How often somebody may get a room's password wrong, in this long.
const TRIES: usize = 5;
const TRIES_WINDOW: Duration = Duration::from_secs(10 * 60);

/// How many people's wrong passwords are kept before the old ones are looked for and let go.
const TRIES_KEPT: usize = 1024;

/// Why somebody does not get in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Turned {
    /// They are banned.
    Banned,
    /// The owner has blocked them.
    Blocked,
    /// Nobody opens the door. There is nobody to ask yet: ringing the bell comes later.
    Unanswered,
    /// That is not the password.
    WrongPassword,
    /// Only the owner's friends get in.
    NoFriend,
    /// The room is not for them, and they are not told why.
    Hidden,
    /// There is no more room.
    Full,
}

/// Somebody at a door.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Caller<'a> {
    pub(crate) rank: &'a Rank,
    pub(crate) standing: Standing,
    /// How many people are in the room already.
    pub(crate) crowd: i32,
}

/// Whether somebody gets into a room. `knows_password` is asked only of those who need to know it,
/// since getting it wrong is held against them.
pub(crate) fn admit(
    room: &RoomRecord,
    caller: &Caller<'_>,
    knows_password: impl FnOnce() -> bool,
) -> Result<(), Turned> {
    let Caller {
        rank,
        standing,
        crowd,
    } = *caller;
    let goes_anywhere = standing.is_owner || goes_anywhere(rank);

    if !goes_anywhere {
        if is_barred(rank, standing) {
            return Err(Turned::Banned);
        }
        if standing.is_blocked {
            return Err(Turned::Blocked);
        }
        has_way_in(room, standing, knows_password)?;
    }

    let is_full = crowd >= room.max_users;
    let squeezes_in = standing.is_owner || standing.has_rights || rank.holds("acc_fullrooms");
    if is_full && !squeezes_in {
        return Err(Turned::Full);
    }
    Ok(())
}

/// Whether a ban keeps somebody out.
pub(crate) fn is_barred(rank: &Rank, standing: Standing) -> bool {
    standing.is_banned && !goes_anywhere(rank)
}

fn goes_anywhere(rank: &Rank) -> bool {
    rank.holds("acc_anyroomowner") || rank.holds("acc_enteranyroom")
}

/// Whether the door opens to somebody it does not have to open to.
fn has_way_in(
    room: &RoomRecord,
    standing: Standing,
    knows_password: impl FnOnce() -> bool,
) -> Result<(), Turned> {
    let runs_group = matches!(standing.group, Some(GroupRank::Owner | GroupRank::Admin));
    if standing.has_rights || runs_group {
        return Ok(());
    }
    let is_member = standing.group.is_some();
    match room.access {
        Access::Open => Ok(()),
        Access::Doorbell | Access::Password if is_member => Ok(()),
        Access::Doorbell => Err(Turned::Unanswered),
        Access::Password if knows_password() => Ok(()),
        Access::Password => Err(Turned::WrongPassword),
        Access::Friends if standing.is_friend => Ok(()),
        Access::Friends => Err(Turned::NoFriend),
        Access::Invisible => Err(Turned::Hidden),
    }
}

/// Counts wrong passwords, so that nobody can go through them all.
#[derive(Debug, Default)]
pub(crate) struct PasswordTries {
    wrong: HashMap<(i32, i32), Vec<Instant>>,
}

impl PasswordTries {
    /// Whether what a user typed is a room's password. Once they have been wrong too often, nothing
    /// is, for a while.
    pub(crate) fn check(
        &mut self,
        user: i32,
        room: &RoomRecord,
        typed: &str,
        now: Instant,
    ) -> bool {
        let who = (user, room.id);
        let is_recent = |at: &Instant| now.saturating_duration_since(*at) < TRIES_WINDOW;

        if let Some(wrong) = self.wrong.get_mut(&who) {
            wrong.retain(is_recent);
            if wrong.len() >= TRIES {
                return false;
            }
        }
        if typed.to_lowercase() == room.password.to_lowercase() {
            self.wrong.remove(&who);
            return true;
        }

        if self.wrong.len() >= TRIES_KEPT {
            self.wrong.retain(|_, wrong| wrong.iter().any(is_recent));
        }
        self.wrong.entry(who).or_default().push(now);
        false
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Caller, PasswordTries, Turned, admit};
    use crate::account::{Grant, Rank};
    use crate::room::{Access, GroupRank, RoomRecord, Standing};
    use crate::sample;

    fn room(access: Access) -> RoomRecord {
        RoomRecord {
            access,
            password: "Sesame".to_owned(),
            max_users: 2,
            ..sample::room(1)
        }
    }

    fn rank(permission: &str) -> Rank {
        Rank {
            permissions: [(permission.to_owned(), Grant::Held)].into(),
            ..Rank::default()
        }
    }

    /// What happens to somebody of no particular rank, at a room with nobody in it.
    fn ask(access: Access, standing: Standing) -> Result<(), Turned> {
        let caller = Caller {
            rank: &Rank::default(),
            standing,
            crowd: 0,
        };
        admit(&room(access), &caller, || false)
    }

    const EVERY_ACCESS: [Access; 5] = [
        Access::Open,
        Access::Doorbell,
        Access::Password,
        Access::Friends,
        Access::Invisible,
    ];

    #[test]
    fn a_stranger_gets_in_only_where_it_is_open() {
        let answers = EVERY_ACCESS.map(|access| ask(access, Standing::default()));
        assert_eq!(
            answers,
            [
                Ok(()),
                Err(Turned::Unanswered),
                Err(Turned::WrongPassword),
                Err(Turned::NoFriend),
                Err(Turned::Hidden),
            ]
        );
    }

    #[test]
    fn whoever_has_a_right_to_the_room_gets_in_anywhere() {
        for access in EVERY_ACCESS {
            for standing in [
                Standing {
                    is_owner: true,
                    ..Standing::default()
                },
                Standing {
                    has_rights: true,
                    ..Standing::default()
                },
                Standing {
                    group: Some(GroupRank::Admin),
                    ..Standing::default()
                },
            ] {
                assert_eq!(ask(access, standing), Ok(()), "{access:?} {standing:?}");
            }
        }
    }

    #[test]
    fn a_member_of_the_group_neither_rings_nor_knows_the_password() {
        let member = Standing {
            group: Some(GroupRank::Member),
            ..Standing::default()
        };
        let answers = EVERY_ACCESS.map(|access| ask(access, member));
        assert_eq!(
            answers,
            [
                Ok(()),
                Ok(()),
                Ok(()),
                Err(Turned::NoFriend),
                Err(Turned::Hidden),
            ]
        );
    }

    #[test]
    fn a_friend_gets_in_where_friends_do() {
        let friend = Standing {
            is_friend: true,
            ..Standing::default()
        };
        assert_eq!(ask(Access::Friends, friend), Ok(()));
        assert_eq!(ask(Access::Doorbell, friend), Err(Turned::Unanswered));
    }

    #[test]
    fn a_ban_holds_whatever_rights_somebody_has_and_staff_are_above_it() {
        let banned = Standing {
            is_banned: true,
            is_blocked: true,
            has_rights: true,
            ..Standing::default()
        };
        assert_eq!(ask(Access::Open, banned), Err(Turned::Banned));
        let blocked = Standing {
            is_banned: false,
            ..banned
        };
        assert_eq!(ask(Access::Open, blocked), Err(Turned::Blocked));

        for permission in ["acc_anyroomowner", "acc_enteranyroom"] {
            let caller = Caller {
                rank: &rank(permission),
                standing: banned,
                crowd: 0,
            };
            assert_eq!(admit(&room(Access::Invisible), &caller, || false), Ok(()));
        }
    }

    #[test]
    fn a_full_room_still_takes_its_own() {
        let ask = |standing: Standing, rank: &Rank, crowd| {
            let caller = Caller {
                rank,
                standing,
                crowd,
            };
            admit(&room(Access::Open), &caller, || false)
        };
        let nobody = Rank::default();
        let with_rights = Standing {
            has_rights: true,
            ..Standing::default()
        };
        assert_eq!(ask(Standing::default(), &nobody, 1), Ok(()));
        assert_eq!(ask(Standing::default(), &nobody, 2), Err(Turned::Full));
        assert_eq!(ask(with_rights, &nobody, 2), Ok(()));
        assert_eq!(ask(Standing::default(), &rank("acc_fullrooms"), 9), Ok(()));
        // Going anywhere is not the same as squeezing in.
        assert_eq!(
            ask(Standing::default(), &rank("acc_enteranyroom"), 2),
            Err(Turned::Full)
        );
    }

    /// Getting it wrong is held against somebody, so it is not asked of those who need not know it.
    #[test]
    fn the_password_opens_and_is_asked_only_where_it_is_needed() {
        let nobody = Rank::default();
        let stranger = Standing::default();
        let caller = Caller {
            rank: &nobody,
            standing: stranger,
            crowd: 0,
        };
        assert_eq!(admit(&room(Access::Password), &caller, || true), Ok(()));

        let never = || unreachable!("nobody has to know the password here");
        assert_eq!(admit(&room(Access::Open), &caller, never), Ok(()));
        let friend_of_the_house = Standing {
            has_rights: true,
            ..stranger
        };
        let caller = Caller {
            standing: friend_of_the_house,
            ..caller
        };
        assert_eq!(admit(&room(Access::Password), &caller, never), Ok(()));
    }

    #[test]
    fn a_password_may_be_guessed_at_five_times() {
        let room = room(Access::Password);
        let mut tries = PasswordTries::default();
        let start = Instant::now();

        for _ in 0..5 {
            assert!(!tries.check(1, &room, "guess", start));
        }
        assert!(!tries.check(1, &room, "sesame", start), "too late");
        assert!(tries.check(2, &room, "sesame", start), "somebody else");

        let later = start + Duration::from_secs(10 * 60);
        assert!(tries.check(1, &room, "SESAME", later));
    }

    #[test]
    fn getting_it_right_wipes_the_slate() {
        let room = room(Access::Password);
        let mut tries = PasswordTries::default();
        let now = Instant::now();
        for _ in 0..3 {
            for _ in 0..4 {
                assert!(!tries.check(1, &room, "guess", now));
            }
            assert!(tries.check(1, &room, "Sesame", now));
        }
    }
}
