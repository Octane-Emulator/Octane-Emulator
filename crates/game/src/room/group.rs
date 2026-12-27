//! The groups people in a room are in: the one they show, and the one that the room belongs to.

use super::packet;
use super::profile::{Group, GroupRole};
use super::{Client, Room, VisitId};

impl<C: Client> Room<C> {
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
