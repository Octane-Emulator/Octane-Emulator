//! The groups people in a room are in: the one they show, and the one that the room belongs to.

use std::sync::Arc;

use polaris_protocol::Packet;

use super::packet;
use super::profile::{Group, GroupRole};
use super::{Client, Room, VisitId};
use crate::furniture::Crest;

/// What opens for somebody that does not for everybody, besides what their groups open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is something of its own, and any of them may be true with any other"
)]
pub struct Keys {
    /// They are in the club.
    pub is_in_club: bool,
    /// The gates of every group open for them.
    pub opens_guild_gates: bool,
    /// They may move furniture in any room.
    pub moves_furniture: bool,
    /// Every room is theirs, and so is what they take out of one.
    pub owns_any_room: bool,
    /// The owner of the room has given them rights, whatever else they may do in it.
    pub has_rights: bool,
    /// They try the room out as somebody without rights would find it.
    pub tries_out: bool,
    /// Their rank.
    pub rank: i32,
}

impl<C: Client> Room<C> {
    /// Something else opens for somebody from now on, and these are the groups they are in.
    pub(super) fn hand_keys(&mut self, visit: VisitId, keys: Keys, groups: Vec<i32>) {
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.keys = keys;
            visitor.profile.groups = groups;
        }
    }

    /// The furniture of a group comes to look like this, and everybody sees it if they are to.
    pub(super) fn dress(&mut self, crest: &Arc<Crest>, is_told: bool) {
        for id in self.ground.arrangement.dress(crest) {
            if is_told {
                self.show_anew(id);
            }
        }
    }

    /// Tells everybody which group the last to come in shows, and them which groups the others show.
    pub(super) fn tell_badges(&self) {
        let Some(newcomer) = self.visitors.last() else {
            return;
        };
        if let Some(group) = &newcomer.profile.favourite_group
            && let Some(packet) = self.sound(packet::group_badges(&[group]))
        {
            self.broadcast(&packet);
        }

        let mut groups: Vec<&Group> = Vec::new();
        for visitor in &self.visitors {
            if let Some(group) = &visitor.profile.favourite_group
                && groups.iter().all(|known| known.id != group.id)
            {
                groups.push(group);
            }
        }
        packet::as_in_a_map(&mut groups);
        if let Some(packet) = self.sound(packet::group_badges(&groups)) {
            newcomer.client.send(&packet);
        }
    }

    /// Has somebody show another group with their name, or none.
    pub(super) fn wear(&mut self, visit: VisitId, group: Option<&Group>, is_told: bool) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let unit = visitor.unit.id();
        visitor.profile.favourite_group = group.cloned();
        if !is_told {
            return;
        }
        if let Some(group) = group {
            self.tell(packet::group_badges(&[group]));
        }
        self.tell(packet::favourite_group(unit, group));
    }

    /// Has everybody see how many points somebody has now for what they have achieved.
    pub(super) fn honour(&mut self, visit: VisitId, score: i32, wears: Option<Packet>) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        visitor.profile.achievement_score = score;
        let looks = packet::looks(&visitor.profile, visitor.unit.id());
        if let Some(wears) = wears {
            self.broadcast(&wears);
        }
        self.tell(looks);
    }

    /// Whoever comes in from now on hears what a group is called now.
    pub(super) fn know_group(&mut self, group: &Group) {
        for visitor in &mut self.visitors {
            if let Some(shown) = &mut visitor.profile.favourite_group
                && shown.id == group.id
            {
                shown.clone_from(group);
            }
        }
    }

    /// Has somebody be something else in the group of the room.
    pub(super) fn enrol(&mut self, visit: VisitId, role: GroupRole, is_told: bool) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        visitor.profile.group_role = role;
        if !is_told {
            return;
        }
        let record = visitor.unit.announce();
        self.tell(packet::enrolled(&record, role));
    }
}
