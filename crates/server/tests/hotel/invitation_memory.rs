//! The questions about invitations to groups, answered from memory.

use polaris_server::guild::invitation::records::InvitationRecords;
use polaris_server::guild::invitation::{Invitation, Invited, Openness, Search};
use polaris_server::guild::{Leaf, Tie};
use polaris_server::store::StoreError;

use crate::memory::Memory;

/// A hundred of these.
fn chunk<T>(all: Vec<T>, chunk: i32) -> (Vec<T>, i32) {
    let count = i32::try_from(all.len()).unwrap();
    let from = usize::try_from(chunk * 100).unwrap();
    (all.into_iter().skip(from).take(100).collect(), count)
}

impl InvitationRecords for Memory {
    fn invite(&self, invitation: &Invitation) -> Result<i32, StoreError> {
        let mut tables = self.tables()?;
        let id = tables.invitations.last().map_or(1, |last| last.id + 1);
        tables.invitations.push(Invitation {
            id,
            ..invitation.clone()
        });
        Ok(id)
    }

    fn renew_invitation(&self, invitation: &Invitation) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let found = tables
            .invitations
            .iter_mut()
            .find(|i| i.id == invitation.id);
        found.unwrap().clone_from(invitation);
        Ok(())
    }

    fn invitation(&self, id: i32) -> Result<Option<Invitation>, StoreError> {
        let tables = self.tables()?;
        Ok(tables.invitations.iter().find(|i| i.id == id).cloned())
    }

    fn invitation_to(&self, guild: i32, user: i32) -> Result<Option<Invitation>, StoreError> {
        let tables = self.tables()?;
        let mut invitations = tables.invitations.iter();
        Ok(invitations
            .find(|i| i.guild == guild && i.user == user)
            .cloned())
    }

    fn invitations_of(&self, user: i32) -> Result<Vec<Invitation>, StoreError> {
        let tables = self.tables()?;
        let invitations = tables.invitations.iter().rev();
        Ok(invitations.filter(|i| i.user == user).cloned().collect())
    }

    fn asked_to_join(&self, guild: i32) -> Result<Vec<(i32, i32)>, StoreError> {
        let tables = self.tables()?;
        let invitations = tables.invitations.iter().filter(|i| i.guild == guild);
        Ok(invitations.map(|i| (i.id, i.user)).collect())
    }

    fn count_invitations(&self, user: i32) -> Result<i32, StoreError> {
        Ok(i32::try_from(self.invitations_of(user)?.len()).unwrap())
    }

    fn drop_invitation(&self, id: i32) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        let before = tables.invitations.len();
        tables.invitations.retain(|i| i.id != id);
        Ok(tables.invitations.len() < before)
    }

    fn drop_invitations_of(&self, user: i32) -> Result<(), StoreError> {
        self.tables()?.invitations.retain(|i| i.user != user);
        Ok(())
    }

    fn accept_invitation(
        &self,
        invitation: &Invitation,
        _was: Option<Tie>,
        now: i64,
    ) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let who = (invitation.guild, invitation.user);
        tables.ties.insert(who, (Tie::Member, now));
        tables.invitations.retain(|i| i.id != invitation.id);
        Ok(())
    }

    fn invited(&self, guild: i32, leaf: &Leaf) -> Result<(Vec<Invited>, i32), StoreError> {
        let tables = self.tables()?;
        let invitations = tables.invitations.iter().rev();
        let invited = invitations.filter(|i| i.guild == guild).map(|i| Invited {
            invitation: i.clone(),
            name: format!("user-{}", i.user),
            figure: "hd-180-1".to_owned(),
        });
        Ok(chunk(invited.collect(), leaf.page))
    }

    fn may_be_invited(&self, user: i32) -> Result<Openness, StoreError> {
        let tables = self.tables()?;
        Ok(tables
            .may_be_invited
            .get(&user)
            .copied()
            .unwrap_or_default())
    }

    fn set_may_be_invited(&self, user: i32, by: Openness) -> Result<bool, StoreError> {
        self.tables()?.may_be_invited.insert(user, by);
        Ok(true)
    }

    fn is_close(&self, _user: i32, _friend: i32) -> Result<bool, StoreError> {
        Ok(false)
    }

    fn is_blocked(&self, user: i32, other: i32) -> Result<bool, StoreError> {
        let tables = self.tables()?;
        Ok(tables.blocked.contains(&(user, other)) || tables.blocked.contains(&(other, user)))
    }

    fn ties_of(&self, user: i32) -> Result<Vec<(i32, Tie, i64)>, StoreError> {
        let tables = self.tables()?;
        let ties = tables.ties.iter();
        let ties = ties.filter(|&(&(_, of), &(tie, _))| of == user && tie.rank().is_some());
        Ok(ties
            .map(|(&(guild, _), &(tie, since))| (guild, tie, since))
            .collect())
    }

    fn trending(&self, search: &Search, since: i64) -> Result<(Vec<(i32, i32)>, i32), StoreError> {
        let tables = self.tables()?;
        let mut found = Vec::new();
        for (&id, guild) in &tables.guilds {
            let ties = tables.ties.iter();
            let joined = ties.filter(|&(&(of, _), &(_, at))| of == id && at > since);
            let joined = i32::try_from(joined.count()).unwrap();
            if joined > 0 && guild.name.contains(&search.query) {
                found.push((id, joined));
            }
        }
        Ok(chunk(found, search.chunk))
    }

    fn newest(&self, search: &Search) -> Result<(Vec<i32>, i32), StoreError> {
        let tables = self.tables()?;
        let guilds = tables.guilds.iter().rev();
        let found = guilds.filter(|(_, guild)| guild.name.contains(&search.query));
        Ok(chunk(found.map(|(&id, _)| id).collect(), search.chunk))
    }
}
