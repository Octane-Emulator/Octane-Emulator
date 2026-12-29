//! What effects have people do, and what they do with people and furniture together.

use super::event::Who;
use super::moves::Move;
use super::stack::Scene;
use crate::furniture::ItemId;
use crate::furniture::wired::{Bidding, Deed, FurniSource, Picks};
use crate::room::Room;
use crate::room::order::Order;
use crate::room::visitor::{Client, VisitId, Visitor};
use crate::walking::{Pace, Unit};

impl<C: Client> Room<C> {
    /// Does what an effect does that is about people. Of all others it does nothing.
    pub(super) fn deal_with_people(&mut self, scene: &Scene, id: ItemId, deed: &Deed) {
        match deed {
            Deed::WalkTo {
                picks,
                users,
                is_at_once,
            } => {
                let furniture = self.furniture_for(picks, scene);
                for who in self.people_for(*users, scene) {
                    self.have_go_to_any(who, &furniture, *is_at_once);
                }
            }
            Deed::Bid {
                what,
                users,
                message,
            } => {
                for who in self.people_for(*users, scene) {
                    self.bid(who, *what, message, scene);
                }
            }
            Deed::Push { users, push } => {
                let manner = self.manner_for_people(id, scene);
                for who in self.people_for(*users, scene) {
                    self.push_somebody(&manner, who, *push);
                }
            }
            Deed::PushFar {
                users,
                push,
                squares,
            } => {
                let manner = self.manner_for_people(id, scene);
                for who in self.people_for(*users, scene) {
                    self.push_far(&manner, who, *push, *squares);
                }
            }
            Deed::Freeze { users, freeze } => {
                for who in self.people_for(*users, scene) {
                    if let Who::Visitor(visit) = who {
                        self.freeze(visit, *freeze);
                    }
                }
            }
            Deed::Thaw(users) => {
                for who in self.people_for(*users, scene) {
                    if let Who::Visitor(visit) = who {
                        self.thaw_soon(visit);
                    }
                }
            }
            Deed::Bring { picks, users } => {
                let furniture = self.furniture_for(picks, scene);
                let mut people = self.people_for(*users, scene);
                people.retain(|who| matches!(who, Who::Visitor(_)));
                self.bring(id, scene, furniture, &people);
            }
            Deed::PutOn {
                picks,
                users,
                resume,
            } => {
                let Some(&onto) = self.furniture_for(picks, scene).last() else {
                    return;
                };
                let manner = self.manner_for_people(id, scene);
                for who in self.people_for(*users, scene) {
                    if matches!(who, Who::Visitor(_)) {
                        self.put_somebody_on(&manner, who, onto, *resume);
                    }
                }
            }
            Deed::Gather { picks, onto } => self.gather(scene, id, picks, onto),
            _ => {}
        }
    }

    /// Has somebody walk to any of some furniture, or be taken there.
    fn have_go_to_any(&mut self, who: Who, furniture: &[ItemId], is_at_once: bool) {
        let Some(&item) = self.chance.pick(furniture) else {
            return;
        };
        let to = self.ground.arrangement.floor_item(item);
        let Some(to) = to.map(|item| item.position) else {
            return;
        };
        if is_at_once {
            self.send_off(who, to, true);
        } else {
            self.have_walk(who, to);
        }
    }

    /// Has somebody do something and read why.
    fn bid(&mut self, who: Who, what: Bidding, message: &str, scene: &Scene) {
        let Who::Visitor(visit) = who else {
            if what == Bidding::Hurry
                && let Some(unit) = self.unit_of_mut(who)
            {
                unit.set_pace(Pace::Fast);
            }
            return;
        };
        let does = match what {
            Bidding::Sit => self.have_sit(visit),
            Bidding::LieDown => self.have_lie(visit),
            Bidding::Hurry => {
                self.order(visit, Order::Go(Pace::Fast));
                true
            }
        };
        if does && !message.is_empty() {
            let name = self.visitor(visit).map(|v| v.profile.name.clone());
            let text = self.counted_in(message, &name.unwrap_or_default());
            let text = self.worded(text, scene);
            self.let_know(visit, &text);
        }
    }

    /// Whether somebody could sit or lie down where they are. Nobody does so on a horse.
    fn could_rest(&self, visit: VisitId) -> bool {
        let visitor = self.visitor(visit).filter(|_| !self.rides(visit));
        visitor.is_some_and(|visitor| visitor.can_rest(&self.ground))
    }

    /// Has somebody sit down where they are. Says whether they could.
    fn have_sit(&mut self, visit: VisitId) -> bool {
        if !self.could_rest(visit) {
            return false;
        }
        let is_seated = |room: &Self| room.visitor(visit).is_some_and(Visitor::is_seated);
        let was_seated = is_seated(self);
        let was_due = self.is_to_be_told(visit);
        self.order(visit, Order::SitDown);
        if !was_seated && is_seated(self) {
            self.tell_now(visit, was_due);
        }
        true
    }

    /// Has somebody lie down where they are, if there is room in front of them. Says whether they do.
    fn have_lie(&mut self, visit: VisitId) -> bool {
        if !self.could_rest(visit) {
            return false;
        }
        let who = Who::Visitor(visit);
        let was_due = self.is_to_be_told(visit);
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.leave_the_floor(&self.ground);
        }
        self.tell_where(who);
        if let Some(unit) = self.unit_of_mut(who) {
            unit.face_the_walls();
        }
        self.order(visit, Order::LieDown);
        let lies = self.visitor(visit).is_some_and(Visitor::is_lying);
        if lies {
            self.tell_now(visit, was_due);
        }
        lies
    }

    /// Whether clients are to hear of somebody at the next cycle anyway.
    fn is_to_be_told(&self, visit: VisitId) -> bool {
        let unit = self.unit_of(Who::Visitor(visit));
        unit.is_some_and(Unit::is_to_be_told)
    }

    /// Tells everybody where somebody is, and again at the next cycle only if that was due before they did
    /// anything.
    fn tell_now(&mut self, visit: VisitId, was_due: bool) {
        let who = Who::Visitor(visit);
        self.tell_where(who);
        if !was_due && let Some(unit) = self.unit_of_mut(who) {
            unit.is_up_to_date();
        }
    }

    /// Moves furniture to other furniture, each piece to the next of the others.
    fn gather(&mut self, scene: &Scene, id: ItemId, picks: &Picks, onto: &Picks) {
        let furniture = self.furniture_for(picks, scene);
        let onto = self.others_for(onto, scene);
        let manner = self.manner_of(id, scene);
        for (item, other) in furniture.into_iter().zip(onto.into_iter().cycle()) {
            let to = self.ground.arrangement.floor_item(other);
            let to = to.filter(|_| item != other).map(|other| other.position);
            if let (Some(to), Some(piece)) = (to, self.piece(item)) {
                self.go(&manner, item, Move::slide(&piece, to));
            }
        }
    }

    /// The furniture of the second lot a box has. It was picked as such, and is the second only for the
    /// client.
    pub(super) fn others_for(&self, others: &Picks, scene: &Scene) -> Vec<ItemId> {
        let source = match others.source {
            FurniSource::SecondPicks => FurniSource::Picked,
            source => source,
        };
        self.furniture_from(source, others.items.iter().copied(), scene)
    }
}
