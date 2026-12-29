//! What people may do about invitations, and what comes of it.
//!
//! As with everything about groups, the hotel has this done at its desk, one after the other.

use std::collections::HashMap;

use super::super::affairs::tie;
use super::super::{Actor, Guild, MOST_JOINED, MOST_MEMBERS, Tie};
use super::{
    Extra, Found, Invitation, Openness, Outcome, PER_CHUNK, Row, Search, Shelf, TREND, Withdrawn,
    sort,
};
use crate::store::{Store, StoreError};

/// Somebody who asks others to join a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inviter {
    /// Who.
    pub actor: Actor,
    /// What they are called.
    pub name: String,
}

/// Whom somebody asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invitee {
    /// Who.
    pub user: i32,
    /// Where they are met, or nowhere when they are asked from afar.
    pub place: Place,
    /// Whether they have not been asked too often of late.
    pub is_rested: bool,
}

/// Where somebody is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Nowhere. They are a friend, or not.
    Afar {
        /// Whether they are.
        is_friend: bool,
    },
    /// In this room, if they still are there.
    Room {
        /// Its number.
        room: i32,
        /// Whether they are.
        is_there: bool,
    },
}

/// Somebody has been asked, or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// The group.
    pub guild: i32,
    /// Who.
    pub user: i32,
    /// What came of it.
    pub outcome: Outcome,
    /// The invitation with its group and how many they have now, when it is a new one.
    pub invitation: Option<(Invitation, Guild, i32)>,
}

/// Somebody wants to join by an invitation, or does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    /// The invitation.
    pub invitation: i32,
    /// The group, as far as they are to know.
    pub guild: i32,
    /// Whether they want to.
    pub accepts: bool,
    /// What came of it.
    pub outcome: Outcome,
    /// Whether there still is such an invitation.
    pub is_there: bool,
    /// How many they have, if that is known.
    pub left: Option<i32>,
    /// The group once more.
    pub group: Option<Guild>,
}

/// Has something reported that went wrong, and goes on with something else.
fn or_say<T>(done: Result<T, StoreError>, what: &str, otherwise: T) -> T {
    done.unwrap_or_else(|error| {
        tracing::error!(%error, "{what}");
        otherwise
    })
}

/// How many invitations somebody has, if that can be known.
fn left(store: &dyn Store, user: i32) -> Option<i32> {
    or_say(
        store.count_invitations(user).map(Some),
        "invitations could not be counted",
        None,
    )
}

/// Is rid of the invitation somebody has to a group, if they have one.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn withdraw(store: &dyn Store, guild: i32, user: i32) -> Result<Option<Withdrawn>, StoreError> {
    let Some(invitation) = store.invitation_to(guild, user)? else {
        return Ok(None);
    };
    Ok(store
        .drop_invitation(invitation.id)?
        .then(|| gone(store, invitation.id, guild, user)))
}

/// What whoever was asked is to hear once an invitation is no more.
#[must_use]
pub fn gone(store: &dyn Store, id: i32, guild: i32, user: i32) -> Withdrawn {
    Withdrawn {
        id,
        guild,
        user,
        // Clients are told -1 when nobody knows.
        left: left(store, user).unwrap_or(-1),
    }
}

/// Somebody asks somebody to join a group.
#[must_use]
pub fn invite(store: &dyn Store, guild: i32, whom: Invitee, by: &Inviter, now: i64) -> Asked {
    let asked = |outcome, invitation| Asked {
        guild,
        user: whom.user,
        outcome,
        invitation,
    };
    match try_to_invite(store, guild, whom, by, now) {
        Ok(Ok((invitation, guild))) => {
            let count = left(store, whom.user).unwrap_or(-1);
            asked(Outcome::Done, Some((invitation, guild, count)))
        }
        Ok(Err(why_not)) => asked(why_not, None),
        Err(error) => {
            tracing::error!(%error, guild, user = whom.user, "nobody could be asked to join");
            asked(Outcome::TryAgain, None)
        }
    }
}

fn try_to_invite(
    store: &dyn Store,
    guild: i32,
    whom: Invitee,
    by: &Inviter,
    now: i64,
) -> Result<Result<(Invitation, Guild), Outcome>, StoreError> {
    let is_afar = matches!(whom.place, Place::Afar { .. });
    if whom.user <= 0 || is_afar && (guild <= 0 || whom.user == by.actor.user) {
        return Ok(Err(Outcome::Nonsense));
    }
    if guild <= 0 {
        return Ok(Err(Outcome::NotHere));
    }
    if whom.user == by.actor.user {
        return Ok(Err(Outcome::Nonsense));
    }
    let found = store.guild(guild)?;
    let (guild, room) = match (found, whom.place) {
        (Some(guild), Place::Afar { .. }) => (guild, 0),
        (Some(guild), Place::Room { room, .. }) if guild.room == room => (guild, room),
        (None, Place::Afar { .. }) => return Ok(Err(Outcome::GroupGone)),
        (_, Place::Room { .. }) => return Ok(Err(Outcome::NotHere)),
    };
    if !guild.is_ruled_by(by.actor) {
        let is_admin = tie(store, guild.id, by.actor.user)?.is_some_and(|m| m.tie == Tie::Admin);
        if !is_admin {
            return Ok(Err(Outcome::NotAllowed));
        }
        if guild.openness.is_closed() && !guild.members_invite {
            return Ok(Err(Outcome::OwnerOnly));
        }
    }
    match whom.place {
        Place::Afar { is_friend: false } => return Ok(Err(Outcome::NoFriend)),
        Place::Room {
            is_there: false, ..
        } => return Ok(Err(Outcome::InvitationGone)),
        _ => {}
    }
    if store.is_blocked(by.actor.user, whom.user)? {
        return Ok(Err(Outcome::Blocked));
    }
    if guild.owner == whom.user {
        return Ok(Err(Outcome::IsIn));
    }
    // Whoever is met in the room of the group can be asked whatever they have said.
    if is_afar && !wants_to_be_asked(store, whom.user, by.actor.user)? {
        return Ok(Err(Outcome::NotWanted));
    }
    if !whom.is_rested {
        return Ok(Err(Outcome::TooMany));
    }
    let mut invitation = Invitation {
        id: 0,
        guild: guild.id,
        user: whom.user,
        inviter: by.actor.user,
        inviter_name: by.name.clone(),
        room,
        since: now,
    };
    Ok(match write(store, &guild, &mut invitation)? {
        Outcome::Done => Ok((invitation, guild)),
        why_not => Err(why_not),
    })
}

/// Whether somebody wants to be asked by a friend.
fn wants_to_be_asked(store: &dyn Store, user: i32, by: i32) -> Result<bool, StoreError> {
    Ok(match store.may_be_invited(user)? {
        Openness::Friends => true,
        Openness::Close => store.is_close(user, by)?,
        Openness::Nobody => false,
    })
}

/// Writes down that somebody was asked, unless something is in the way.
fn write(
    store: &dyn Store,
    guild: &Guild,
    invitation: &mut Invitation,
) -> Result<Outcome, StoreError> {
    let user = invitation.user;
    match store.tie(guild.id, user)?.map(|member| member.tie) {
        Some(Tie::Owner | Tie::Admin | Tie::Member) => return Ok(Outcome::IsIn),
        Some(Tie::Blocked) => return Ok(Outcome::GroupGone),
        None | Some(Tie::Asking) => {}
    }
    if let Some(earlier) = store.invitation_to(guild.id, user)? {
        invitation.id = earlier.id;
        store.renew_invitation(invitation)?;
        return Ok(Outcome::WasAsked);
    }
    if store.count_guilds_of(user)? >= MOST_JOINED {
        return Ok(Outcome::InTooMany);
    }
    if guild.members >= MOST_MEMBERS {
        return Ok(Outcome::GroupFull);
    }
    invitation.id = store.invite(invitation)?;
    Ok(Outcome::Done)
}

/// Those of some users whom wired can ask to join a group: who is not in it, and has not been asked already. Whoever the
/// database cannot say that of is left out.
#[must_use]
pub fn askable(store: &dyn Store, guild: &Guild, mut users: Vec<i32>) -> Vec<i32> {
    let is_askable = |user| {
        let tie = store.tie(guild.id, user)?.map(|member| member.tie);
        let is_in = matches!(tie, Some(Tie::Owner | Tie::Admin | Tie::Member));
        Ok(!is_in && user != guild.owner && store.invitation_to(guild.id, user)?.is_none())
    };
    users.retain(|&user| {
        let what = "nobody can say whether somebody can be asked to join";
        or_say(is_askable(user), what, false)
    });
    users
}

/// Wired asks somebody to join a group, whatever they have said of who may ask them. Gives back the invitation with the group
/// and how many they have now, unless something is in the way, which nobody is told.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn invite_by_wired(
    store: &dyn Store,
    (guild, room): (i32, i32),
    user: i32,
    now: i64,
) -> Result<Option<(Invitation, Guild, i32)>, StoreError> {
    let Some(guild) = store.guild(guild)? else {
        return Ok(None);
    };
    // One that they have had since stays as it is.
    if store.invitation_to(guild.id, user)?.is_some() {
        return Ok(None);
    }
    let mut invitation = Invitation {
        id: 0,
        guild: guild.id,
        user,
        inviter: 0,
        inviter_name: String::new(),
        room,
        since: now,
    };
    if write(store, &guild, &mut invitation)? != Outcome::Done {
        return Ok(None);
    }
    let count = left(store, user).unwrap_or(-1);
    Ok(Some((invitation, guild, count)))
}

/// Somebody does not want to join.
#[must_use]
pub fn reject(store: &dyn Store, invitation: i32, user: i32) -> Answered {
    let mut answered = Answered {
        invitation,
        guild: 0,
        accepts: false,
        outcome: Outcome::InvitationGone,
        is_there: false,
        left: None,
        group: None,
    };
    let mut reject = || -> Result<(), StoreError> {
        let found = store.invitation(invitation)?.filter(|i| i.user == user);
        if let Some(found) = found
            && store.drop_invitation(invitation)?
        {
            answered.guild = found.guild;
            answered.outcome = Outcome::Done;
        }
        answered.left = Some(store.count_invitations(user)?);
        Ok(())
    };
    if let Err(error) = reject() {
        tracing::error!(%error, invitation, "an invitation could not be rejected");
        answered.outcome = Outcome::TryAgain;
        answered.is_there = true;
    }
    answered
}

/// Somebody wants to join, however the group is set.
#[must_use]
pub fn accept(store: &dyn Store, invitation: i32, user: i32, now: i64) -> Answered {
    let mut answered = Answered {
        invitation,
        guild: 0,
        accepts: true,
        outcome: Outcome::InvitationGone,
        is_there: false,
        left: None,
        group: None,
    };
    if let Err(error) = try_to_accept(store, &mut answered, user, now) {
        tracing::error!(%error, invitation, "an invitation could not be accepted");
        answered.outcome = Outcome::TryAgain;
        answered.is_there = true;
        answered.group = None;
    }
    answered.left = left(store, user);
    answered
}

fn try_to_accept(
    store: &dyn Store,
    answered: &mut Answered,
    user: i32,
    now: i64,
) -> Result<(), StoreError> {
    let found = store.invitation(answered.invitation)?;
    let Some(invitation) = found.filter(|invitation| invitation.user == user) else {
        return Ok(());
    };
    answered.guild = invitation.guild;
    let Some(guild) = store.guild(invitation.guild)? else {
        answered.outcome = Outcome::GroupGone;
        store.drop_invitation(invitation.id)?;
        return Ok(());
    };
    let was = store.tie(guild.id, user)?.map(|member| member.tie);
    let why_not = match was {
        Some(Tie::Owner | Tie::Admin | Tie::Member) => Some(Outcome::IsIn),
        Some(Tie::Blocked) => Some(Outcome::GroupGone),
        None | Some(Tie::Asking) => None,
    };
    if let Some(why_not) = why_not {
        answered.outcome = why_not;
        store.drop_invitation(invitation.id)?;
        return Ok(());
    }
    let is_full = guild.members >= MOST_MEMBERS;
    let is_in_too_many = store.count_guilds_of(user)? >= MOST_JOINED;
    if is_in_too_many || is_full {
        answered.outcome = if is_in_too_many {
            Outcome::InTooMany
        } else {
            Outcome::GroupFull
        };
        answered.is_there = true;
        answered.group = Some(guild);
        return Ok(());
    }
    store.accept_invitation(&invitation, was, now)?;
    answered.outcome = Outcome::Done;
    answered.group = store.guild(guild.id)?;
    Ok(())
}

/// Somebody wants to join none of the groups they were asked for. Says how many are left.
#[must_use]
pub fn reject_all(store: &dyn Store, user: i32) -> (Outcome, Option<i32>) {
    let done = store.drop_invitations_of(user).map(|()| Outcome::Done);
    let outcome = or_say(done, "invitations could not be rejected", Outcome::TryAgain);
    (outcome, left(store, user))
}

/// Somebody who runs a group does not ask somebody any more.
#[must_use]
pub fn cancel(
    store: &dyn Store,
    guild: i32,
    invitation: i32,
    by: Actor,
) -> (Outcome, Option<Withdrawn>) {
    let cancel = || -> Result<(Outcome, Option<Withdrawn>), StoreError> {
        let Some(found) = store.guild(guild)? else {
            return Ok((Outcome::GroupGone, None));
        };
        let may = found.is_ruled_by(by)
            || tie(store, guild, by.user)?.is_some_and(|member| member.tie.runs());
        if !may {
            return Ok((Outcome::NotAllowed, None));
        }
        let asked = store.invitation(invitation)?.filter(|i| i.guild == guild);
        Ok(match asked {
            Some(asked) if store.drop_invitation(invitation)? => {
                let gone = gone(store, invitation, guild, asked.user);
                (Outcome::Done, Some(gone))
            }
            _ => (Outcome::InvitationGone, None),
        })
    };
    or_say(
        cancel(),
        "an invitation could not be cancelled",
        (Outcome::TryAgain, None),
    )
}

/// Who may ask somebody to join groups.
#[must_use]
pub fn settings(store: &dyn Store, user: i32) -> (Outcome, Openness) {
    or_say(
        store.may_be_invited(user).map(|by| (Outcome::Done, by)),
        "nobody can say who may ask somebody",
        (Outcome::TryAgain, Openness::Friends),
    )
}

/// Somebody says who may ask them. Without a number that says something they are told what is.
#[must_use]
pub fn set(store: &dyn Store, user: i32, by: i32) -> (Outcome, Openness) {
    let Some(by) = Openness::numbered(by) else {
        return (Outcome::Nonsense, settings(store, user).1);
    };
    let is_kept = or_say(
        store.set_may_be_invited(user, by),
        "it could not be written down who may ask somebody",
        false,
    );
    if is_kept {
        (Outcome::Done, by)
    } else {
        (Outcome::TryAgain, settings(store, user).1)
    }
}

/// Somebody looks through the groups.
#[must_use]
pub fn search(store: &dyn Store, search: Search, user: i32, now: i64) -> Found {
    let search = search.trimmed();
    let shelf = Shelf::numbered(search.shelf).filter(|_| search.chunk >= 0);
    let (outcome, (rows, count)) = match shelf {
        None => (Outcome::Nonsense, (Vec::new(), 0)),
        Some(shelf) => match rows(store, &search, shelf, user, now) {
            Ok(found) => (Outcome::Done, found),
            Err(error) => {
                tracing::error!(%error, "groups could not be listed");
                (Outcome::TryAgain, (Vec::new(), 0))
            }
        },
    };
    Found {
        search,
        outcome,
        count,
        rows,
    }
}

fn rows(
    store: &dyn Store,
    search: &Search,
    shelf: Shelf,
    user: i32,
    now: i64,
) -> Result<(Vec<Row>, i32), StoreError> {
    let ties = store.ties_of(user)?;
    let tie_to = |guild: &Guild| {
        if guild.owner == user {
            return Some(Tie::Owner);
        }
        let tie = ties.iter().find(|&&(id, _, _)| id == guild.id);
        tie.map(|&(_, tie, _)| tie)
    };
    let all: Vec<Row> = match shelf {
        Shelf::Trending => {
            let (found, count) = store.trending(search, now.saturating_sub(TREND))?;
            let guilds = store.guilds(&found.iter().map(|&(id, _)| id).collect::<Vec<_>>())?;
            let joined: HashMap<i32, i32> = found.into_iter().collect();
            let rows = guilds.into_iter().map(|guild| Row {
                tie: tie_to(&guild),
                extra: Extra::Joined(joined.get(&guild.id).copied().unwrap_or(0)),
                guild,
            });
            return Ok((rows.collect(), count));
        }
        Shelf::Newest => {
            let (found, count) = store.newest(search)?;
            let rows = store.guilds(&found)?.into_iter().map(|guild| Row {
                tie: tie_to(&guild),
                extra: Extra::Made(guild.made),
                guild,
            });
            return Ok((rows.collect(), count));
        }
        Shelf::Invitations => {
            let invitations = store.invitations_of(user)?;
            let ids: Vec<i32> = invitations.iter().map(|asked| asked.guild).collect();
            let guilds = store.guilds(&ids)?;
            let find = |id| guilds.iter().find(|guild| guild.id == id);
            invitations
                .into_iter()
                .filter_map(|asked| {
                    let guild = find(asked.guild).filter(|guild| search.matches(guild))?;
                    Some(Row {
                        guild: guild.clone(),
                        tie: None,
                        extra: Extra::Invitation(asked),
                    })
                })
                .collect()
        }
        Shelf::All | Shelf::Owned | Shelf::Run => {
            let ids: Vec<i32> = ties.iter().map(|&(id, _, _)| id).collect();
            let since = |guild: &Guild| {
                let tie = ties.iter().find(|&&(id, _, _)| id == guild.id);
                tie.map_or(0, |&(_, _, since)| since)
            };
            let mut own: Vec<(Guild, i64)> = store
                .guilds(&ids)?
                .into_iter()
                .filter(|guild| search.matches(guild))
                .filter(|guild| match shelf {
                    Shelf::Owned => tie_to(guild) == Some(Tie::Owner),
                    Shelf::Run => tie_to(guild) == Some(Tie::Admin),
                    _ => true,
                })
                .map(|guild| (since(&guild), guild))
                .map(|(since, guild)| (guild, since))
                .collect();
            sort(&mut own, search.order);
            own.into_iter()
                .map(|(guild, _)| Row {
                    tie: tie_to(&guild),
                    extra: Extra::None,
                    guild,
                })
                .collect()
        }
    };
    let count = i32::try_from(all.len()).unwrap_or(i32::MAX);
    let size = usize::try_from(PER_CHUNK).unwrap_or(usize::MAX);
    let from = usize::try_from(search.chunk)
        .unwrap_or(0)
        .saturating_mul(size);
    Ok((all.into_iter().skip(from).take(size).collect(), count))
}
