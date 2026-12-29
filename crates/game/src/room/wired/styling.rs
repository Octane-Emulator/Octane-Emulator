//! What boxes have people wear, and the tags they give them.

use super::event::Who;
use super::stack::Scene;
use crate::furniture::wired::{Costume, Outfit, Style, with_tags, without_tags};
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};
use crate::room::{Room, packet};

impl<C: Client> Room<C> {
    /// Does what an effect does about how people look, or about their tags.
    pub(super) fn style(&mut self, scene: &Scene, style: &Style) {
        match style {
            Style::Tag {
                tag,
                users,
                is_taken,
            } => {
                for visit in self.visitors_for(*users, scene) {
                    self.hand_tag(visit, tag, *is_taken);
                }
            }
            Style::Effect(costume) => {
                for who in self.people_for(costume.users, scene) {
                    self.put_costume_on(who, *costume);
                }
            }
            Style::Outfit(outfit) if outfit.is_from_furniture() => {
                self.dress_like_furniture(scene, outfit);
            }
            Style::Outfit(outfit) => self.dress_in(scene, outfit),
            Style::AnyOutfit(outfit) => {
                // The hotel may have thought otherwise since the box was set.
                if !self.settings.wired.wardrobe.barred.contains(&outfit.effect) {
                    self.dress_in(scene, outfit);
                }
            }
        }
    }

    /// Gives somebody a tag, or takes it from them. Everybody sees what tags they have then, if those are others.
    fn hand_tag(&mut self, visit: VisitId, tag: &str, is_taken: bool) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let tags = &mut visitor.profile.tags;
        let changed = if is_taken {
            without_tags(tags, tag)
        } else {
            with_tags(tags, tag)
        };
        let Some(changed) = changed else {
            return;
        };
        let user = visitor.profile.id;
        let told = packet::tags(visitor.unit.id(), &changed);
        tags.clone_from(&changed);
        self.ledger.enter(Entry::Tagged(user, changed));
        self.tell(told);
    }

    /// Tells somebody the tags of whoever goes by a number.
    pub(in crate::room) fn show_tags(&self, visit: VisitId, unit: i32) {
        let mut visitors = self.visitors.iter();
        if let Some(whom) = visitors.find(|visitor| visitor.unit.id() == unit) {
            self.tell_one(visit, packet::tags(unit, &whom.profile.tags));
        }
    }

    /// Has somebody wear an effect, unless what they have on goes before it.
    fn put_costume_on(&mut self, who: Who, costume: Costume) {
        let Some(effect) = costume.effect.map(i32::from) else {
            return;
        };
        let worn = self.bearing_of(who);
        let is_theirs = worn.priority().is_none() && worn.effect() != 0;
        let matters_more = worn
            .priority()
            .is_some_and(|other| other > costume.priority);
        if matters_more || (costume.spares_own && is_theirs) || self.is_reserved(who, effect) {
            return;
        }
        self.have_wear(who, effect, costume.priority);
    }

    /// Has people wear the effect of one piece of furniture, which is the same for all of them but for what is made for men or
    /// for women.
    fn dress_like_furniture(&mut self, scene: &Scene, outfit: &Outfit) {
        let arrangement = &self.ground.arrangement;
        let mut furniture = self.furniture_for(&outfit.picks, scene);
        furniture.retain(|&id| {
            let item = arrangement.item(id);
            item.is_some_and(|item| !item.effects().is_empty())
        });
        let chosen = match *furniture {
            [only] => Some(only),
            _ => self.chance.pick(&furniture).copied(),
        };
        let Some(chosen) = chosen else {
            return;
        };
        for visit in self.visitors_for(outfit.users, scene) {
            let gender = self.visitor(visit).map(|visitor| visitor.profile.gender);
            let item = self.ground.arrangement.item(chosen);
            let effect = item.zip(gender);
            if let Some(effect) = effect.and_then(|(item, gender)| item.effect_for(gender)) {
                self.dress_one(Who::Visitor(visit), effect);
            }
        }
    }

    fn dress_in(&mut self, scene: &Scene, outfit: &Outfit) {
        for visit in self.visitors_for(outfit.users, scene) {
            self.dress_one(Who::Visitor(visit), outfit.effect);
        }
    }

    /// Has somebody wear an effect whatever they have on. Zero only takes off what a box has them wear. It says whether they
    /// wear what they were to.
    fn dress_one(&mut self, who: Who, effect: i32) -> bool {
        let is_nothing = effect == 0 && self.bearing_of(who).priority().is_none();
        if effect < 0 || is_nothing || self.is_reserved(who, effect) {
            return false;
        }
        let has_changed = self.have_wear(who, effect, Costume::TOP_PRIORITY);
        if effect == 0
            && !has_changed
            && let Some(bearing) = self.bearing_of_mut(who)
        {
            // Whoever rides keeps what the saddle has them wear. It is no box any more that does.
            bearing.unmark();
            return true;
        }
        has_changed
    }

    /// The same because a variable says so, for people and bots, and only of the effects boxes offer in the room.
    pub(super) fn set_outfit(&mut self, who: Who, effect: i32) -> bool {
        let wardrobe = &self.settings.wired.wardrobe;
        let offered = wardrobe.in_room(&self.ground.arrangement);
        !matches!(who, Who::Pet(_)) && offered.contains(&effect) && self.dress_one(who, effect)
    }

    /// Whether an effect is not for everybody, and not for them either. Bots and pets may wear any.
    fn is_reserved(&self, who: Who, effect: i32) -> bool {
        let Who::Visitor(visit) = who else {
            return false;
        };
        let lowest = self.settings.gear.reserved.get(&effect);
        let rank = self.visitor(visit).map(|visitor| visitor.keys.rank);
        lowest
            .zip(rank)
            .is_some_and(|(&lowest, rank)| rank < lowest)
    }

    /// Has somebody wear an effect because a box says so, and says whether they do. Whoever rides keeps the one of the
    /// saddle.
    fn have_wear(&mut self, who: Who, effect: i32, priority: u8) -> bool {
        if let Who::Visitor(visit) = who
            && self.saddle_effect(visit).is_some_and(|only| only != effect)
        {
            return false;
        }
        let Some(unit) = self.unit_of(who).map(crate::walking::Unit::id) else {
            return false;
        };
        let packet = self.bearing_of_mut(who).map(|bearing| {
            let packet = bearing.wear(unit, effect);
            bearing.mark(priority);
            packet
        });
        let Some(packet) = packet else {
            return false;
        };
        self.tell(packet);
        true
    }
}
