//! What boxes have people carry out, and whom they keep from saying anything.

use std::collections::HashMap;

use polaris_game::VisitId;

use super::{Hotel, Moment};
use crate::account::Account;

impl Hotel {
    /// The number of somebody who sets a box to a command, if they may have it carried out.
    pub(super) fn commander(&self, account: &Account, line: &str) -> Option<i32> {
        let dictated = self.vocabulary.dictated(line, Some(&account.rank));
        dictated.map(|_| account.id)
    }

    /// A box has people carry out a command, each as themselves and as far as they may. Whoever has set it has to be allowed
    /// to have it do so by now as well, and has to be in the hotel for that unless anybody may.
    pub(super) fn carry_out_for_box(&mut self, who: &[VisitId], by: i32, line: &str, now: Moment) {
        let author = self.connections.get(&by).and_then(|&id| self.guest(id));
        let rank = author.map(|guest| &guest.account.rank);
        let Some((instruction, typed)) = self.vocabulary.dictated(line, rank) else {
            tracing::warn!(user = by, line, "may not have a box do that");
            return;
        };
        for visit in who {
            // They may have left by now.
            if let Some(id) = self.visits.get(visit).map(|visit| visit.id) {
                self.carry_out_for(id, instruction, &typed, true, now);
            }
        }
    }

    /// A box keeps somebody from saying anything in the room they are in, which holds when they come back as well. If somebody
    /// has them be quiet for longer since, of which the room did not know yet, that holds.
    pub(super) fn muted_by_box(&mut self, room: i32, visit: VisitId, until: i64) {
        let user = self.visits.get(&visit).map(|visit| visit.user);
        if let (Some(user), Some(open)) = (user, self.open.get_mut(&room)) {
            hold(&mut open.mutes, user, until);
        }
    }

    /// Wired shows somebody's view around who may say nothing while it does, or does so no longer.
    pub(super) fn gagged(&mut self, visit: VisitId, is_gagged: bool) {
        if let Some(visit) = self.visits.get_mut(&visit) {
            visit.is_gagged = is_gagged;
        }
    }
}

/// Notes until when somebody may say nothing, unless that is so for longer already.
fn hold(mutes: &mut HashMap<i32, i64>, user: i32, until: i64) {
    let holds = mutes.entry(user).or_insert(until);
    *holds = until.max(*holds);
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::hold;

    #[test]
    fn a_box_does_not_have_anybody_talk_sooner() {
        let mut mutes = HashMap::from([(1, 300)]);
        hold(&mut mutes, 1, 100);
        hold(&mut mutes, 2, 100);
        assert_eq!((mutes.get(&1), mutes.get(&2)), (Some(&300), Some(&100)));
        hold(&mut mutes, 1, 400);
        assert_eq!(mutes.get(&1), Some(&400));
    }
}
