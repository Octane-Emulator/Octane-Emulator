//! Whether something is so of people that conditions ask about them.

use super::event::Who;
use super::seek::Person;
use super::stack::Scene;
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Action, Company, Likeness, Outfit, PersonCheck, Quality, Quantifier, Range, Sorts, is_same,
};
use crate::room::Room;
use crate::room::rights::Rights;
use crate::room::visitor::Client;

impl Sorts {
    /// Whether somebody is of one of them.
    fn have(self, who: Who) -> bool {
        match who {
            Who::Visitor(_) => self.has_players(),
            Who::Bot(_) => self.has_bots(),
            Who::Pet(_) => self.has_pets(),
        }
    }
}

impl Person<'_> {
    /// Whether they go by a name. People do by theirs alone, and bots and pets by any that is the same but for capitals.
    fn is_called(&self, name: &str) -> bool {
        !name.is_empty()
            && match self.who {
                Who::Visitor(_) => self.name == name,
                Who::Bot(_) | Who::Pet(_) => is_same(self.name, name),
            }
    }
}

impl<C: Client> Room<C> {
    /// Whether what a condition asks about people is so, or is not if that is wanted.
    pub(super) fn is_so_of_people(
        &self,
        id: ItemId,
        check: &PersonCheck,
        scene: &Scene,
        wants: bool,
    ) -> bool {
        match check {
            PersonCheck::Is {
                what,
                users,
                quantifier,
            } => {
                // Where there is no group nobody is in it, and nobody is not in it either.
                if self.group_meant(what) == Some(0) {
                    return false;
                }
                let people = self.people_for(*users, scene);
                if check.asks_each() {
                    // What is neither so nor not so of somebody, as they are no user, is not what is wanted.
                    let is_it = |who| self.has_quality(who, what, scene) == Some(wants);
                    quantifier.holds(people, is_it)
                } else {
                    let is_it = |who| self.has_quality(who, what, scene) == Some(true);
                    quantifier.holds(people, is_it) == wants
                }
            }
            PersonCheck::Among(likeness) => self.are_among(likeness, scene) == wants,
            PersonCheck::Dressed { outfit, quantifier } => {
                self.are_dressed(outfit, *quantifier, scene) == wants
            }
            PersonCheck::Once(once) => self.lets_by(once, id, scene) == wants,
        }
    }

    /// The group a condition is about, if it is about one. Zero is none.
    fn group_meant(&self, what: &Quality) -> Option<i32> {
        match *what {
            Quality::Member {
                is_other: true,
                group,
            } => Some(group),
            Quality::Member { .. } => Some(self.settings.group),
            _ => None,
        }
    }

    /// Whether something is so of somebody. Of a bot or a pet most of it is neither so nor not so.
    fn has_quality(&self, who: Who, what: &Quality, scene: &Scene) -> Option<bool> {
        match what {
            Quality::Near(range) => return Some(self.is_in_range(who, *range, scene)),
            Quality::Does(action) => return Some(self.does(who, *action, scene)),
            _ => {}
        }
        let Who::Visitor(visit) = who else {
            return None;
        };
        let visitor = self.visitor(visit)?;
        let profile = &visitor.profile;
        Some(match what {
            Quality::Gender(gender) => profile.gender == *gender,
            Quality::Entitled => visitor.rights > Rights::None,
            Quality::Ranked { order, rank } => {
                order.holds(visitor.keys.rank.into(), i64::from(*rank))
            }
            Quality::Member { .. } => {
                let group = self.group_meant(what)?;
                profile.groups.contains(&group)
            }
            Quality::Motto(text) => {
                let motto = || profile.motto.to_lowercase();
                !text.is_empty() && motto().contains(&text.to_lowercase())
            }
            Quality::Level(check) => {
                let level = visitor.level();
                check.order.holds(level.into(), i64::from(check.level))
            }
            Quality::Tagged(tag) => {
                !tag.is_empty() && profile.tags.iter().any(|own| is_same(own, tag))
            }
            Quality::Near(_) | Quality::Does(_) => return None,
        })
    }

    /// Whether somebody is so far away from the trigger.
    fn is_in_range(&self, who: Who, range: Range, scene: &Scene) -> bool {
        let trigger = self.ground.arrangement.floor_item(scene.trigger);
        let (Some(trigger), Some(unit)) = (trigger, self.unit_of(who)) else {
            return false;
        };
        let (from, to) = (trigger.position, unit.position());
        range.holds(from.x.abs_diff(to.x), from.y.abs_diff(to.y))
    }

    /// Whether somebody does something, has just done it, or has set the trigger off with it.
    fn does(&self, who: Who, action: Action, scene: &Scene) -> bool {
        scene.event.is_of(who, action)
            || self
                .persons()
                .iter()
                .any(|person| person.who == who && person.is_seen_to(action))
    }

    /// Whether people are of some sorts and among some others. If none of those is of these sorts nobody is.
    fn are_among(&self, likeness: &Likeness, scene: &Scene) -> bool {
        let people = self.people_for(likeness.users, scene);
        if people.is_empty() {
            return likeness.quantifier == Quantifier::All;
        }
        let everybody = self.persons();
        let called = |name: &str| -> Vec<Who> {
            let called = everybody.iter().filter(|person| person.is_called(name));
            called.map(|person| person.who).collect()
        };
        let mut others = match likeness.among {
            Company::From(users) => self.people_for(users, scene),
            Company::Named => called(&likeness.name),
        };
        if likeness.is_certain {
            let called = called(&likeness.name);
            others.retain(|other| called.contains(other));
        }
        others.retain(|&other| likeness.sorts.have(other));
        !others.is_empty()
            && likeness
                .quantifier
                .holds(people, |who| others.contains(&who))
    }

    /// Whether people wear an effect that a box has them wear. Zero is that they wear none, though they may have put on
    /// something themselves.
    fn are_dressed(&self, outfit: &Outfit, quantifier: Quantifier, scene: &Scene) -> bool {
        let people = self.people_for(outfit.users, scene);
        let worn = |who| self.bearing_of(who).worn_by_box();
        if !outfit.is_from_furniture() {
            return quantifier.holds(people, |who| worn(who) == outfit.effect);
        }
        let furniture = self.furniture_for(&outfit.picks, scene).into_iter();
        let furniture = furniture.filter_map(|id| self.ground.arrangement.item(id));
        let effects: Vec<i32> = furniture
            .flat_map(crate::furniture::Item::effects)
            .collect();
        // Those of furniture are never zero.
        quantifier.holds(people, |who| effects.contains(&worn(who)))
    }
}
