//! How much is seen of furniture and people, and how they shine, for as long as the room is open.
//!
//! Boxes have something look so to everybody, those who come in later included, or only to some. Whoever sees something in
//! a way of their own sees it that way, however it looks to the others. It is all forgotten when a piece is taken out of the
//! room, and when somebody leaves: what only they have seen, and what was done to them.

use std::collections::{BTreeMap, BTreeSet};

use octane_protocol::{Packet, WriteError};

use super::stack::Scene;
use super::{Wired, look_packet};
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Appearance, Glow, Look, Onlookers, Picks, Veil, hundredths_of_whole, time_for,
};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};

/// How much a room remembers of how things look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LookLimits {
    /// Of how many pieces of furniture it does how much one sees of them. Each counts once more for everybody who sees it
    /// in a way of their own.
    pub veils: usize,
    /// Of how much else, counted the same way.
    pub others: usize,
    /// Of how many pieces one packet says how much somebody sees of them.
    pub veils_at_once: usize,
    /// Of how much else.
    pub others_at_once: usize,
}

impl Default for LookLimits {
    fn default() -> Self {
        Self {
            veils: 5_000,
            others: 5_000,
            veils_at_once: 1_000,
            others_at_once: 1_000,
        }
    }
}

/// One way in which things can look otherwise.
#[derive(Debug)]
struct Layer<K, V> {
    /// To everybody.
    everybody: BTreeMap<K, V>,
    /// To those who see it in a way of their own.
    own: BTreeMap<VisitId, BTreeMap<K, V>>,
}

impl<K, V> Default for Layer<K, V> {
    fn default() -> Self {
        Self {
            everybody: BTreeMap::new(),
            own: BTreeMap::new(),
        }
    }
}

impl<K: Copy + Ord, V: Copy> Layer<K, V> {
    /// How much it remembers.
    fn len(&self) -> usize {
        let own: usize = self.own.values().map(BTreeMap::len).sum();
        self.everybody.len() + own
    }

    /// Has some things look so to somebody, or to everybody if it is nobody, or not any more. Says which of them do: there
    /// may only be `room` for so much more.
    fn set(
        &mut self,
        viewer: Option<VisitId>,
        things: &[K],
        look: Option<V>,
        mut room: usize,
    ) -> Vec<K> {
        let looks = match viewer {
            Some(viewer) => self.own.entry(viewer).or_default(),
            None => &mut self.everybody,
        };
        let mut set = things.to_vec();
        set.retain(|thing| {
            let Some(look) = look else {
                looks.remove(thing);
                return true;
            };
            if !looks.contains_key(thing) {
                if room == 0 {
                    return false;
                }
                room -= 1;
            }
            looks.insert(*thing, look);
            true
        });
        self.own.retain(|_, looks| !looks.is_empty());
        set
    }

    /// How something looks to somebody, or to those who see it as everybody does, if it looks in any way otherwise.
    fn get(&self, viewer: Option<VisitId>, thing: K) -> Option<V> {
        let own = viewer.and_then(|viewer| self.own.get(&viewer)?.get(&thing));
        own.or_else(|| self.everybody.get(&thing)).copied()
    }

    /// Whatever looks otherwise to somebody.
    fn seen_by(&self, viewer: VisitId) -> BTreeSet<K> {
        let own = self.own.get(&viewer).into_iter().flat_map(BTreeMap::keys);
        self.everybody.keys().chain(own).copied().collect()
    }

    /// Something is gone.
    fn forget(&mut self, thing: K) {
        self.everybody.remove(&thing);
        for looks in self.own.values_mut() {
            looks.remove(&thing);
        }
        self.own.retain(|_, looks| !looks.is_empty());
    }
}

/// How everything in a room looks that looks otherwise than it is.
#[derive(Debug, Default)]
pub(super) struct Looks {
    /// How little is seen of furniture.
    veils: Layer<ItemId, Veil>,
    /// How it shines.
    glows: Layer<ItemId, Glow>,
    /// The same of people.
    people_veils: Layer<VisitId, Veil>,
    people_glows: Layer<VisitId, Glow>,
}

impl Looks {
    /// Something has been taken out of the room.
    pub(super) fn forget(&mut self, id: ItemId) {
        self.veils.forget(id);
        self.glows.forget(id);
    }

    /// Somebody has left.
    pub(super) fn part_with(&mut self, visit: VisitId) {
        self.veils.own.remove(&visit);
        self.glows.own.remove(&visit);
        self.people_veils.own.remove(&visit);
        self.people_glows.own.remove(&visit);
        self.people_veils.forget(visit);
        self.people_glows.forget(visit);
    }

    /// How much more there is room for, besides how little is seen of furniture.
    fn room_for_others(&self, limits: LookLimits) -> usize {
        let others = self.glows.len() + self.people_glows.len() + self.people_veils.len();
        limits.others.saturating_sub(others)
    }
}

/// What some things look like, those together that look the same, in the order of the first of each.
fn alike<V: PartialEq>(things: impl IntoIterator<Item = (i32, V)>) -> Vec<(V, Vec<i32>)> {
    let mut groups: Vec<(V, Vec<i32>)> = Vec::new();
    for (thing, look) in things {
        match groups.iter_mut().find(|(other, _)| *other == look) {
            Some((_, things)) => things.push(thing),
            None => groups.push((look, vec![thing])),
        }
    }
    for (_, things) in &mut groups {
        things.sort_unstable();
    }
    groups
}

impl Veil {
    /// The same as it is remembered. That somebody sees all of something is, for others may not. That everybody does is not.
    fn for_onlooker(self, onlooker: Option<VisitId>) -> Option<Self> {
        (onlooker.is_some() || !self.is_none()).then_some(self)
    }
}

impl Wired {
    /// How many hundredths of something are seen, by somebody or by those who see it as everybody does.
    pub(super) fn opacity(&self, viewer: Option<VisitId>, id: ItemId) -> u8 {
        let veil = self.looks.veils.get(viewer, id);
        veil.unwrap_or_default().opacity()
    }
}

impl<C: Client> Room<C> {
    /// Has something look otherwise.
    pub(super) fn change_looks(&mut self, scene: &Scene, look: &Look) {
        let onlookers = self.onlookers(look.seen_by, scene);
        let is_only_of_people =
            look.is_of_people && matches!(look.becomes, Appearance::Veiled { .. });
        let furniture = if is_only_of_people {
            Vec::new()
        } else {
            self.furniture_to_look(&look.furni, scene)
        };
        let mut people = if look.is_of_people {
            self.visitors_for(look.people, scene)
        } else {
            Vec::new()
        };
        people.sort_unstable_by_key(|&visit| self.unit_number(visit));
        people.dedup();
        if furniture.is_empty() && people.is_empty() {
            return;
        }
        for onlooker in onlookers {
            match look.becomes {
                Appearance::Veiled { veil, .. } if is_only_of_people => {
                    self.veil_people(onlooker, &people, veil);
                }
                Appearance::Veiled { veil, seconds } => {
                    self.veil(onlooker, &furniture, veil, time_for(veil, seconds));
                }
                Appearance::Glows(glow) => self.have_shine(onlooker, &furniture, &people, glow),
            }
        }
    }

    /// The furniture such an effect is about, by its numbers, and no more than can be picked for one.
    fn furniture_to_look(&self, picks: &Picks, scene: &Scene) -> Vec<ItemId> {
        let mut furniture = self.furniture_for(picks, scene);
        furniture.sort_unstable();
        furniture.dedup();
        furniture.truncate(self.settings.wired.limits.picks);
        furniture
    }

    /// Whoever is to see it. Nobody stands for everybody.
    fn onlookers(&self, seen_by: Onlookers, scene: &Scene) -> Vec<Option<VisitId>> {
        if seen_by.is_everybody {
            return vec![None];
        }
        let mut onlookers = Vec::new();
        for visit in self.visitors_for(seen_by.users, scene) {
            if !onlookers.contains(&Some(visit)) {
                onlookers.push(Some(visit));
            }
        }
        onlookers
    }

    /// Those who have to be told that something looks otherwise to somebody, or to everybody if it is nobody. Whoever sees it
    /// in a way of their own is told of that, and not of what others see.
    fn told_with(&self, onlooker: Option<VisitId>) -> Vec<VisitId> {
        match onlooker {
            Some(visit) => vec![visit],
            None => self.visitors.iter().map(|visitor| visitor.visit).collect(),
        }
    }

    /// The number somebody has in the room.
    fn unit_number(&self, visit: VisitId) -> Option<i32> {
        self.visitor(visit).map(|visitor| visitor.unit.id())
    }

    /// Has so much be seen of furniture, and in so many thousandths of a second. Says whether the room had room to remember
    /// that of any of it.
    fn veil(
        &mut self,
        onlooker: Option<VisitId>,
        furniture: &[ItemId],
        veil: Veil,
        time: i32,
    ) -> bool {
        let easing = veil.easing.into();
        let veil = Veil { easing: 0, ..veil };
        let room = self.settings.wired.looks.veils;
        let veils = &mut self.wired.looks.veils;
        let room = room.saturating_sub(veils.len());
        let set = veils.set(onlooker, furniture, veil.for_onlooker(onlooker), room);
        if set.is_empty() {
            return false;
        }
        for visit in self.told_with(onlooker) {
            self.tell_of_veils(visit, &set, easing, time);
        }
        true
    }

    /// Changes how many hundredths of something everybody sees, and nothing else about it. Says whether it could.
    pub(super) fn set_opacity(&mut self, id: ItemId, number: i32) -> bool {
        let veil = self.wired.looks.veils.get(None, id).unwrap_or_default();
        let transparency = hundredths_of_whole(100_i32.saturating_sub(number));
        let veil = Veil {
            transparency,
            ..veil
        };
        self.veil(None, &[id], veil, 0)
    }

    /// Tells somebody how much they see of furniture, if their client understands that.
    fn tell_of_veils(&self, viewer: VisitId, furniture: &[ItemId], easing: i32, time: i32) {
        let Some(visitor) = self.visitor(viewer).filter(|v| v.understands.veils) else {
            return;
        };
        let arrangement = &self.ground.arrangement;
        let seen = furniture.iter().map(|&id| look_packet::Seen {
            id,
            is_on_wall: arrangement.wall_item(id).is_some(),
            veil: self
                .wired
                .looks
                .veils
                .get(Some(viewer), id)
                .unwrap_or_default(),
        });
        let seen: Vec<_> = seen.collect();
        // An empty one says as much as any other.
        let mut parts = seen.chunks(self.settings.wired.looks.veils_at_once.max(1));
        let first = parts.next().unwrap_or_default();
        for part in std::iter::once(first).chain(parts) {
            let packet = look_packet::furniture_seen(self.id.get(), part, easing, time);
            if let Some(packet) = self.sound(packet) {
                visitor.client.send(&packet);
            }
        }
    }

    /// Tells somebody of all furniture they see less of than there is, whose client has just said that it understands that.
    pub(in crate::room) fn show_veils(&self, visit: VisitId) {
        let furniture = self.wired.looks.veils.seen_by(visit);
        let furniture: Vec<ItemId> = furniture.into_iter().collect();
        self.tell_of_veils(visit, &furniture, 0, 0);
    }

    fn veil_people(&mut self, onlooker: Option<VisitId>, people: &[VisitId], veil: Veil) {
        let looks = &mut self.wired.looks;
        let room = looks.room_for_others(self.settings.wired.looks);
        let look = veil.for_onlooker(onlooker);
        let set = looks.people_veils.set(onlooker, people, look, room);
        for visit in self.told_with(onlooker) {
            self.tell_of_veiled(visit, &set);
        }
    }

    /// Tells somebody how much they see of people.
    fn tell_of_veiled(&self, viewer: VisitId, people: &[VisitId]) {
        let veils = &self.wired.looks.people_veils;
        let seen = people.iter().filter_map(|&visit| {
            let veil = veils.get(Some(viewer), visit).unwrap_or_default();
            Some((self.unit_number(visit)?, veil))
        });
        self.tell_alike(viewer, seen, look_packet::people_veiled);
    }

    fn have_shine(
        &mut self,
        onlooker: Option<VisitId>,
        furniture: &[ItemId],
        people: &[VisitId],
        glow: Glow,
    ) {
        let look = (!glow.is_none()).then_some(glow);
        let limits = self.settings.wired.looks;
        let looks = &mut self.wired.looks;
        let room = looks.room_for_others(limits);
        let furniture = looks.glows.set(onlooker, furniture, look, room);
        let room = looks.room_for_others(limits);
        let people = looks.people_glows.set(onlooker, people, look, room);
        for visit in self.told_with(onlooker) {
            self.tell_of_glows(visit, &furniture, &people);
        }
    }

    /// Tells somebody how furniture and people shine as they see them.
    fn tell_of_glows(&self, viewer: VisitId, furniture: &[ItemId], people: &[VisitId]) {
        let looks = &self.wired.looks;
        let pieces = furniture.iter().map(|&id| {
            let glow = looks.glows.get(Some(viewer), id).unwrap_or(Glow::NONE);
            (self.on_the_wire(id), glow)
        });
        self.tell_alike(viewer, pieces, look_packet::furniture_glows);
        let people = people.iter().filter_map(|&visit| {
            let glow = looks.people_glows.get(Some(viewer), visit);
            Some((self.unit_number(visit)?, glow.unwrap_or(Glow::NONE)))
        });
        self.tell_alike(viewer, people, look_packet::people_glow);
    }

    /// Tells somebody how some things look, of those together that look alike.
    fn tell_alike<V: Copy + PartialEq>(
        &self,
        viewer: VisitId,
        things: impl Iterator<Item = (i32, V)>,
        packet: impl Fn(&[i32], V) -> Result<Packet, WriteError>,
    ) {
        let Some(visitor) = self.visitor(viewer) else {
            return;
        };
        let most = self.settings.wired.looks.others_at_once.max(1);
        for (look, things) in alike(things) {
            for things in things.chunks(most) {
                if let Some(packet) = self.sound(packet(things, look)) {
                    visitor.client.send(&packet);
                }
            }
        }
    }

    /// The number a client knows a piece by where it takes both what stands on the floor and what hangs on a wall.
    fn on_the_wire(&self, id: ItemId) -> i32 {
        let number = self.ground.arrangement.known(id).shown();
        if self.ground.arrangement.wall_item(id).is_some() {
            number.wrapping_neg()
        } else {
            number
        }
    }

    /// Tells the last to come in how all looks that looks otherwise than it is.
    pub(in crate::room) fn describe_looks(&self) {
        let Some(newcomer) = self.visitors.last() else {
            return;
        };
        let visit = newcomer.visit;
        let looks = &self.wired.looks;
        let pieces = looks.glows.seen_by(visit).into_iter().filter_map(|id| {
            let glow = looks.glows.get(Some(visit), id)?;
            Some((self.on_the_wire(id), glow))
        });
        let pieces: Vec<(i32, Glow)> = pieces.collect();
        let mut veiled: Vec<(i32, Veil)> = Vec::new();
        for other in looks.people_veils.seen_by(visit) {
            let veil = looks.people_veils.get(Some(visit), other);
            veiled.extend(self.unit_number(other).zip(veil));
        }
        let mut glowing: Vec<(i32, Glow)> = Vec::new();
        for other in looks.people_glows.seen_by(visit) {
            let glow = looks.people_glows.get(Some(visit), other);
            glowing.extend(self.unit_number(other).zip(glow));
        }
        veiled.sort_unstable_by_key(|&(number, _)| number);
        glowing.sort_unstable_by_key(|&(number, _)| number);
        let most = self.settings.wired.looks.others_at_once.max(1);
        let states = look_packet::furniture_looks(&pieces, most).into_iter();
        let states = states.chain(look_packet::people_look(&veiled, &glowing, most));
        for packet in states {
            if let Some(packet) = self.sound(packet) {
                newcomer.client.send(&packet);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Layer, alike};
    use crate::room::visitor::VisitId;

    const ANNA: VisitId = VisitId::new(1);
    const BRUNO: VisitId = VisitId::new(2);

    #[test]
    fn somebodys_own_look_counts_before_that_of_everybody() {
        let mut layer = Layer::default();
        assert_eq!(layer.set(None, &[1, 2], Some('a'), 9), [1, 2]);
        assert_eq!(layer.set(Some(ANNA), &[2, 3], Some('b'), 9), [2, 3]);
        assert_eq!(layer.get(Some(ANNA), 2), Some('b'));
        assert_eq!(layer.get(Some(BRUNO), 2), Some('a'));
        assert_eq!(layer.get(None, 3), None);
        assert_eq!(layer.seen_by(ANNA).len(), 3);
        assert_eq!(layer.seen_by(BRUNO).len(), 2);

        // Without it they see what the others do again.
        assert_eq!(layer.set(Some(ANNA), &[2], None, 0), [2]);
        assert_eq!(layer.get(Some(ANNA), 2), Some('a'));
        layer.forget(3);
        assert_eq!((layer.len(), layer.own.len()), (2, 0));
    }

    #[test]
    fn there_is_only_room_for_so_much() {
        let mut layer = Layer::default();
        assert_eq!(layer.set(None, &[1, 2, 3], Some('a'), 2), [1, 2]);
        assert_eq!(layer.set(None, &[1, 2, 3], Some('b'), 0), [1, 2]);
        assert_eq!(layer.set(Some(ANNA), &[1], Some('b'), 0), Vec::<i32>::new());
        assert_eq!(layer.own.len(), 0);
        assert_eq!(layer.get(None, 1), Some('b'), "what is known may change");
    }

    #[test]
    fn what_looks_alike_is_told_together() {
        let groups = alike([(5, 'a'), (3, 'b'), (-9, 'a')]);
        assert_eq!(groups, [('a', vec![-9, 5]), ('b', vec![3])]);
    }
}
