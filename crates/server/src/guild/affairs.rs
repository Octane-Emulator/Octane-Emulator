//! What people may do about groups, and what comes of it.
//!
//! All of this asks the database, so the hotel has it done at its desk. Nothing else changes a group
//! meanwhile: it is done one after the other.

use super::invitation::{Invited, Withdrawn, affairs as invitations};
use super::packet::{Missed, Unjoined};
use super::{
    Actor, Charter, Flaw, Founded, Guild, Leaf, MOST_ASKING, MOST_JOINED, MOST_LET_IN,
    MOST_MEMBERS, Member, Openness, Tie,
};
use crate::store::{Store, StoreError};

/// A group, and what somebody is to it as far as they are to know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    /// The group.
    pub guild: Guild,
    /// What they are to it. Somebody who may not come back is not told so.
    pub tie: Option<Tie>,
}

/// Some of those who are something to a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The group.
    pub guild: Guild,
    /// Who.
    pub members: Vec<Member>,
    /// Those who were asked to join, when it is those they want to see.
    pub invited: Option<Vec<Invited>>,
    /// How many there are on all pages.
    pub count: i32,
    /// Which page it is.
    pub leaf: Leaf,
    /// Whether whoever asked runs the group.
    pub is_run_by_them: bool,
}

/// Somebody has tried to get into a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joined {
    /// The group, and what they are to it now.
    pub look: Look,
    /// Why they did not get in.
    pub why_not: Option<Unjoined>,
    /// Whether they are shown the group.
    pub is_shown: bool,
    /// That they had been asked, which has nothing left to do.
    pub withdrawn: Option<Withdrawn>,
}

/// Why somebody who had asked did not get into a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setback {
    /// They may not be in it.
    Unjoined(Unjoined),
    /// They are not waiting for it.
    Missed(Missed),
}

/// People have been let into a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LetIn {
    /// The group.
    pub guild: Guild,
    /// Who.
    pub who: Vec<i32>,
    /// What stood in the way of others.
    pub setbacks: Vec<Setback>,
    /// Whether whoever let them in has another list to look at.
    pub is_list_new: bool,
    /// The invitations of theirs that there is no more need for.
    pub withdrawn: Vec<Withdrawn>,
}

/// Somebody has not been let into a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declined {
    /// The group.
    pub guild: Guild,
    /// Who.
    pub user: i32,
    /// Those who are in it, if they had asked.
    pub members: Option<(Vec<Member>, i32)>,
}

/// Somebody has been put out of a group, or has left it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    /// The group.
    pub guild: Guild,
    /// Who.
    pub user: i32,
    /// Whether they were in it, and had not only asked.
    pub was_in: bool,
}

/// Somebody runs a group from now on, or no longer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ranked {
    /// The group.
    pub guild: Guild,
    /// Who.
    pub user: i32,
    /// What they are to it now.
    pub member: Option<Member>,
}

/// A group is gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deleted {
    /// The group.
    pub guild: Guild,
    /// Those who were asked to join it.
    pub withdrawn: Vec<Withdrawn>,
}

/// Something about a group that is to be otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// What it is called, and what it says of itself.
    Text(String, String),
    /// Its colours.
    Colours((i32, i32)),
    /// Its badge, if it has been as it is for long enough.
    Badge(String, bool),
    /// How it is set.
    Settings {
        /// Who may join it.
        openness: Openness,
        /// Whether its members may decorate its room.
        members_decorate: bool,
        /// Whether it has a forum.
        has_forum: bool,
        /// Whether it is long enough ago that it was given one, or lost it.
        may_switch_forum: bool,
        /// Whether its members may ask others to join while it is closed, if that is said.
        members_invite: Option<bool>,
    },
}

/// Something about a group is otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    /// The group as it is now.
    pub guild: Guild,
    /// What was to be changed.
    pub what: Change,
    /// Whether it has got a forum, or lost it.
    pub switched_forum: bool,
    /// What people in its room are to it. Those who are nothing to it are not here.
    pub there: Vec<(i32, Tie)>,
    /// What whoever has changed it is to it.
    pub tie: Option<Tie>,
}

/// The level of those who were asked to join.
const INVITED: i32 = 4;

type Answer<T> = Result<Option<T>, StoreError>;

/// What somebody is to a group, as far as anybody is told: whoever may not come back is nothing to it.
pub(super) fn tie(store: &dyn Store, guild: i32, user: i32) -> Answer<Member> {
    let member = store.tie(guild, user)?;
    Ok(member.filter(|member| member.tie != Tie::Blocked))
}

/// Whether somebody may let others into a group and put them out.
fn runs(store: &dyn Store, guild: &Guild, actor: Actor) -> Result<bool, StoreError> {
    if guild.is_ruled_by(actor) {
        return Ok(true);
    }
    Ok(tie(store, guild.id, actor.user)?.is_some_and(|member| member.tie.runs()))
}

/// Somebody looks at a group.
///
/// # Errors
///
/// [`StoreError`] when the database cannot say.
pub fn look(store: &dyn Store, guild: i32, user: i32) -> Answer<Look> {
    let Some(guild) = store.guild(guild)? else {
        return Ok(None);
    };
    let tie = tie(store, guild.id, user)?.map(|member| member.tie);
    Ok(Some(Look { guild, tie }))
}

/// Somebody looks at who is in a group.
///
/// # Errors
///
/// [`StoreError`] when the database cannot say.
pub fn members(store: &dyn Store, guild: i32, mut leaf: Leaf, actor: Actor) -> Answer<Page> {
    let Some(guild) = store.guild(guild)? else {
        return Ok(None);
    };
    let is_run_by_them =
        actor.runs_all || tie(store, guild.id, actor.user)?.is_some_and(|member| member.tie.runs());
    if leaf.level >= 2 && !is_run_by_them {
        leaf.level = 0;
    }
    let (members, invited, count) = if leaf.level == INVITED {
        let (invited, count) = store.invited(guild.id, &leaf)?;
        (Vec::new(), Some(invited), count)
    } else {
        let (members, count) = store.guild_members(guild.id, &leaf)?;
        (members, None, count)
    };
    Ok(Some(Page {
        guild,
        members,
        invited,
        count,
        leaf,
        is_run_by_them,
    }))
}

/// Somebody has a group made. What is wrong with it otherwise is only said once it is known that the
/// room is theirs.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn found(
    store: &dyn Store,
    charter: &Charter,
    flaw: Option<Flaw>,
    now: i64,
) -> Result<Founded, StoreError> {
    let room = if charter.room > 0 {
        store.guild_of_room(charter.room)?
    } else {
        None
    };
    let flaw = match room {
        None => Some(Flaw::NoRoom),
        Some((_, guild)) if guild != 0 => Some(Flaw::RoomIsTaken),
        Some((owner, _)) if owner != charter.user => {
            let room = store.room(charter.room, 0, now)?;
            let name = room.map(|(room, _)| room.name);
            return Ok(Founded::NotTheirs(name.unwrap_or_default()));
        }
        Some(_) => flaw,
    };
    if let Some(flaw) = flaw {
        return Ok(Founded::Refused(flaw));
    }
    if store.count_guilds_of(charter.user)? >= MOST_JOINED {
        return Ok(Founded::Refused(Flaw::InTooMany));
    }
    if charter.is_locked {
        return Ok(Founded::Refused(Flaw::Locked));
    }
    let Some((guild, paid)) = store.found_guild(charter, now)? else {
        return Ok(Founded::Refused(Flaw::TooPoor));
    };
    Ok(Founded::Done {
        guild: Box::new(guild),
        paid,
        dismissed: store.take_all_rights(charter.room)?,
    })
}

/// Somebody who is not in a group wants to be.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn join(store: &dyn Store, guild: i32, user: i32, now: i64) -> Answer<Joined> {
    let Some(guild) = store.guild(guild)? else {
        return Ok(None);
    };
    if guild.openness.is_closed() {
        return Ok(Some(Joined {
            look: Look { guild, tie: None },
            why_not: Some(Unjoined::Closed),
            is_shown: false,
            withdrawn: None,
        }));
    }
    let is_exclusive = guild.openness == Openness::Exclusive;
    let member = store.tie(guild.id, user)?;
    let why_not = if member.as_ref().is_some_and(|m| m.tie == Tie::Blocked) {
        Some(Unjoined::Closed)
    } else if store.count_guilds_of(user)? >= MOST_JOINED {
        Some(Unjoined::InTooMany)
    } else if guild.members >= MOST_MEMBERS {
        Some(Unjoined::Full)
    } else if is_exclusive && guild.asking >= MOST_ASKING {
        Some(Unjoined::TooManyAsk)
    } else {
        None
    };
    let mut withdrawn = None;
    if why_not.is_none() && member.is_none() {
        let tie = if is_exclusive {
            Tie::Asking
        } else {
            Tie::Member
        };
        store.enter_guild(guild.id, user, tie, now)?;
        if tie == Tie::Member {
            withdrawn = invitations::withdraw(store, guild.id, user)?;
        }
    }
    Ok(look(store, guild.id, user)?.map(|look| Joined {
        look,
        why_not,
        is_shown: true,
        withdrawn,
    }))
}

/// Somebody lets somebody into a group who has asked, or everybody.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn let_in(
    store: &dyn Store,
    guild: i32,
    whom: Option<i32>,
    actor: Actor,
    now: i64,
) -> Answer<LetIn> {
    let Some(mut guild) = store.guild(guild)? else {
        return Ok(None);
    };
    if !runs(store, &guild, actor)? {
        return Ok(None);
    }
    let mut done = LetIn {
        guild: guild.clone(),
        who: Vec::new(),
        setbacks: Vec::new(),
        is_list_new: whom.is_none(),
        withdrawn: Vec::new(),
    };
    let asking = if let Some(user) = whom {
        let missed = match tie(store, guild.id, user)?.map(|member| member.tie) {
            None => Some(Missed::Gone),
            Some(Tie::Asking) => None,
            Some(_) => Some(Missed::IsIn),
        };
        if let Some(missed) = missed {
            done.setbacks.push(Setback::Missed(missed));
            return Ok(Some(done));
        }
        vec![user]
    } else {
        let asking = store.asking(guild.id, MOST_LET_IN)?;
        if asking.is_empty() {
            return Ok(None);
        }
        asking
    };
    for user in asking {
        if let Some(setback) = admit(store, &guild, user, now)? {
            done.setbacks.push(setback);
        } else {
            guild.members = guild.members.saturating_add(1);
            done.who.push(user);
            done.is_list_new = true;
            let withdrawn = invitations::withdraw(store, guild.id, user)?;
            done.withdrawn.extend(withdrawn);
        }
    }
    if let Some(guild) = store.guild(guild.id)? {
        done.guild = guild;
    }
    Ok(Some(done))
}

/// Lets somebody in who has asked, unless something is in the way.
fn admit(store: &dyn Store, guild: &Guild, user: i32, now: i64) -> Answer<Setback> {
    let unjoined = if store.count_guilds_of(user)? >= MOST_JOINED {
        Some(if store.is_in_club(user, now)? {
            Unjoined::TheyAreInTooManyForTheClub
        } else {
            Unjoined::TheyAreInTooMany
        })
    } else {
        (guild.members >= MOST_MEMBERS).then_some(Unjoined::Full)
    };
    if let Some(unjoined) = unjoined {
        return Ok(Some(Setback::Unjoined(unjoined)));
    }
    let is_in = store.let_into_guild(guild.id, user, now)?;
    Ok((!is_in).then_some(Setback::Missed(Missed::Gone)))
}

/// Somebody does not let somebody in who has asked, or does not want in any more.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn decline(store: &dyn Store, guild: i32, user: i32, actor: Actor) -> Answer<Declined> {
    let Some(mut guild) = store.guild(guild)? else {
        return Ok(None);
    };
    if user != actor.user && !runs(store, &guild, actor)? {
        return Ok(None);
    }
    let member = tie(store, guild.id, user)?;
    let has_asked = member.is_some_and(|member| member.tie == Tie::Asking);
    let members = if has_asked {
        if store.leave_guild(guild.id, user, Tie::Asking)? {
            guild.asking = guild.asking.saturating_sub(1);
        }
        let first = Leaf {
            page: 0,
            level: 0,
            query: String::new(),
        };
        Some(store.guild_members(guild.id, &first)?)
    } else {
        None
    };
    Ok(Some(Declined {
        guild,
        user,
        members,
    }))
}

/// Somebody puts somebody out of a group, for good or not, or leaves it.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn remove(
    store: &dyn Store,
    guild: i32,
    user: i32,
    for_good: bool,
    actor: Actor,
) -> Answer<Removed> {
    let Some(guild) = store.guild(guild)? else {
        return Ok(None);
    };
    // Even whoever runs every group has to be in this one.
    let Some(by) = tie(store, guild.id, actor.user)? else {
        return Ok(None);
    };
    if user == guild.owner {
        return Ok(None);
    }
    let Some(whom) = tie(store, guild.id, user)? else {
        return Ok(None);
    };
    let is_oneself = user == actor.user;
    let rules = guild.is_ruled_by(actor) || by.tie == Tie::Owner;
    let may = is_oneself || rules || (by.tie == Tie::Admin && !whom.tie.runs());
    if !may {
        return Ok(None);
    }
    if for_good && whom.tie != Tie::Asking && !is_oneself {
        store.change_tie(guild.id, user, whom.tie, Tie::Blocked)?;
    } else {
        store.leave_guild(guild.id, user, whom.tie)?;
    }
    let guild = store.guild(guild.id)?;
    let was_in = whom.tie.rank().is_some();
    Ok(guild.map(|guild| Removed {
        guild,
        user,
        was_in,
    }))
}

/// Has somebody be in a group no more without anybody putting them out, if they are in it. Whoever has only asked to be goes
/// on asking, and the owner stays.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn dismiss(store: &dyn Store, guild: &Guild, user: i32) -> Answer<Removed> {
    let tie = store.tie(guild.id, user)?.map(|member| member.tie);
    let Some(tie) = tie.filter(|tie| matches!(tie, Tie::Admin | Tie::Member)) else {
        return Ok(None);
    };
    if !store.leave_guild(guild.id, user, tie)? {
        return Ok(None);
    }
    // They are out of it, so that has to be seen to even if nobody can say how the group is now.
    let now = store.guild(guild.id).unwrap_or_else(|error| {
        tracing::error!(%error, guild = guild.id, "a group could not be read again");
        Some(guild.clone())
    });
    let was_in = true;
    Ok(now.map(|guild| Removed {
        guild,
        user,
        was_in,
    }))
}

/// Somebody lets somebody come back to a group who might not. Says whether that was so.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn unblock(store: &dyn Store, guild: i32, user: i32, actor: Actor) -> Result<bool, StoreError> {
    let Some(guild) = store.guild(guild)? else {
        return Ok(false);
    };
    Ok(runs(store, &guild, actor)? && store.leave_guild(guild.id, user, Tie::Blocked)?)
}

/// Somebody has somebody run a group with them, or no longer.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn rank(
    store: &dyn Store,
    guild: i32,
    user: i32,
    is_to_run: bool,
    actor: Actor,
) -> Answer<Ranked> {
    let Some(guild) = store.guild(guild)? else {
        return Ok(None);
    };
    if !guild.is_ruled_by(actor) {
        return Ok(None);
    }
    if is_to_run {
        let is_member = tie(store, guild.id, user)?.is_some_and(|m| m.tie == Tie::Member);
        if !is_member || user == guild.owner {
            return Ok(None);
        }
        store.change_tie(guild.id, user, Tie::Member, Tie::Admin)?;
    } else if user != guild.owner {
        // Whoever does not run it is told of all the same.
        store.change_tie(guild.id, user, Tie::Admin, Tie::Member)?;
    }
    let member = tie(store, guild.id, user)?;
    Ok(Some(Ranked {
        guild,
        user,
        member,
    }))
}

/// Somebody has something about a group be otherwise. `there` are those in its room.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn change(
    store: &dyn Store,
    guild: i32,
    what: Change,
    actor: Actor,
    there: &[i32],
) -> Answer<Changed> {
    let Some(mut guild) = store.guild(guild)? else {
        return Ok(None);
    };
    if !guild.is_ruled_by(actor) {
        return Ok(None);
    }
    let mut switched_forum = false;
    match &what {
        Change::Text(name, description) => {
            if guild.name == *name && guild.description == *description {
                return Ok(None);
            }
            guild.name.clone_from(name);
            guild.description.clone_from(description);
        }
        Change::Colours(colours) => {
            if guild.colours == *colours {
                return Ok(None);
            }
            guild.colours = *colours;
        }
        Change::Badge(badge, has_rested) => {
            if guild.badge.eq_ignore_ascii_case(badge) || !has_rested {
                return Ok(None);
            }
            guild.badge.clone_from(badge);
        }
        Change::Settings {
            openness,
            members_decorate,
            has_forum,
            may_switch_forum,
            members_invite,
        } => {
            guild.openness = *openness;
            guild.members_decorate = *members_decorate;
            if let Some(members_invite) = members_invite {
                guild.members_invite = *members_invite;
            }
            if guild.has_forum != *has_forum && *may_switch_forum {
                if !has_forum {
                    store.clear_forum(guild.id)?;
                }
                guild.has_forum = *has_forum;
                switched_forum = true;
            }
        }
    }
    store.set_guild(&guild)?;

    let mut ties = Vec::new();
    for &user in there {
        ties.extend(store.tie(guild.id, user)?.map(|member| (user, member.tie)));
    }
    let tie = tie(store, guild.id, actor.user)?.map(|member| member.tie);
    Ok(Some(Changed {
        guild,
        what,
        switched_forum,
        there: ties,
        tie,
    }))
}

/// Somebody deletes a group.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn delete(store: &dyn Store, guild: i32, actor: Actor) -> Answer<Deleted> {
    let Some(guild) = store.guild(guild)?.filter(|g| g.is_ruled_by(actor)) else {
        return Ok(None);
    };
    let withdrawn = raze(store, guild.id)?;
    Ok(Some(Deleted { guild, withdrawn }))
}

/// Deletes a group, whoever wants that. Gives back what those are to hear who were asked to join it.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn raze(store: &dyn Store, guild: i32) -> Result<Vec<Withdrawn>, StoreError> {
    let asked = store.asked_to_join(guild)?;
    store.delete_guild(guild)?;
    let gone = asked.into_iter();
    Ok(gone
        .map(|(id, user)| invitations::gone(store, id, guild, user))
        .collect())
}

/// How much furniture somebody would have back who is put out of a group, for those who may know.
///
/// # Errors
///
/// [`StoreError`] when the database cannot say.
pub fn furniture_of(store: &dyn Store, guild: i32, user: i32, by: i32) -> Answer<i32> {
    let Some(guild) = store.guild(guild)? else {
        return Ok(None);
    };
    let may_know = user == by
        || guild.owner == by
        || tie(store, guild.id, by)?.is_some_and(|member| member.tie.runs());
    may_know
        .then(|| store.count_furniture(guild.room, user))
        .transpose()
}
