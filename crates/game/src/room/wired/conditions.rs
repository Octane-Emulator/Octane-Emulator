//! Whether what a condition looks at is as it wants it.

use super::event::Who;
use super::stack::Scene;
use crate::floor::Position;
use crate::furniture::wired::{
    Aspects, Being, Check, Condition, FurniSource, GameCheck, Looks, Picks, Quantifier, Snapshot,
    Source, UserSource, Wealth,
};
use crate::furniture::{Item, ItemId};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::walking::Unit;

impl Quantifier {
    /// Whether something is so for enough of these. For none of them it is so for all.
    pub(super) fn holds<T>(
        self,
        of: impl IntoIterator<Item = T>,
        is_so: impl FnMut(T) -> bool,
    ) -> bool {
        let mut of = of.into_iter();
        match self {
            Self::All => of.all(is_so),
            Self::Any => of.any(is_so),
        }
    }
}

impl<C: Client> Room<C> {
    /// Whether a condition is met.
    ///
    /// The opposite of one is not always met where it is not: with no furniture to look at, there is
    /// nothing on it, and nobody, whichever way one asks.
    pub(super) fn is_met(&self, id: ItemId, condition: &Condition, scene: &Scene) -> bool {
        let wants = !condition.is_negated;
        match &condition.check {
            Check::Has {
                what,
                by_row,
                quantifier,
            } => self.is_had(what, *by_row, *quantifier, scene) == wants,
            Check::Survey(survey) => self.surveys(survey, scene),
            Check::Wealth {
                has,
                users,
                quantifier,
            } => self.are_wealthy(&self.people_for(*users, scene), has, *quantifier, wants),
            Check::Game(GameCheck::HighScore(check)) => self.have_scored(check, scene, wants),
            Check::Game(check) => self.is_so_of_games(check, scene) == wants,
            Check::Timing(timing) => self.is_time(timing) == wants,
            Check::Place(check) => self.is_so_of_furniture(check, scene, wants),
            Check::Person(check) => self.is_so_of_people(id, check, scene, wants),
            Check::Filmed { users, quantifier } => {
                self.are_guided(*users, *quantifier, scene, wants)
            }
            Check::Windows(check) => self.have_open(check, scene, wants),
            Check::Stock(stock) => self.is_stocked(stock, scene, wants),
            Check::Stored(stored) => self.is_stored(stored, scene) == wants,
            Check::Compares {
                what,
                order,
                with,
                quantifier,
            } => self.compares(what, *order, with, *quantifier, scene),
            Check::Aged(age) => self.is_aged(age, scene),
            Check::Matches(snapshot) => self.is_as_it_was(snapshot, scene) == wants,
            Check::Stands {
                picks,
                users,
                quantifier,
            } => {
                let people = self.whereabouts(*users, scene);
                if people.is_empty() {
                    return (*quantifier == Quantifier::All) == wants;
                }
                let furniture = self.furniture_for(picks, scene);
                let are_there = !furniture.is_empty()
                    && quantifier.holds(people, |at| self.is_any_at(at, &furniture));
                are_there == wants
            }
            Check::Occupied { picks, quantifier } => {
                let furniture = self.furniture_for(picks, scene);
                furniture.is_empty()
                    || quantifier.holds(furniture, |id| self.is_occupied(id) == wants)
            }
            Check::Covered { picks, quantifier } => {
                let furniture = self.furniture_for(picks, scene);
                !furniture.is_empty()
                    && quantifier.holds(furniture, |id| self.is_covered(id) == wants)
            }
            // The stack is gone through for this by itself.
            Check::MovesFit => wants,
            // The half second the clocks were started in does not count.
            Check::Before(time) => self.wired.elapsed() <= u64::from(*time) + 1,
            Check::After(time) => self.wired.elapsed() > u64::from(*time),
            Check::Crowd { least, most, users } => {
                let count = match users {
                    UserSource::Trigger => self.visitors.len(),
                    _ => self.whereabouts(*users, scene).len(),
                };
                (usize::from(*least)..=usize::from(*most)).contains(&count) == wants
            }
            Check::Alike {
                picks,
                others,
                quantifier,
            } => self.are_alike(picks, others, *quantifier, scene) == wants,
            Check::Count {
                comparison,
                quantity,
                of,
                items,
            } => {
                let count = match *of {
                    Source::People(users) => self.people_for(users, scene).len(),
                    Source::Furni(source) => {
                        let picked = items.iter().copied();
                        self.furniture_from(source, picked, scene).len()
                    }
                };
                comparison.is_met(count.cmp(&usize::from(*quantity))) == wants
            }
            // Nobody faces none of the ways, not even if there is nobody.
            Check::People {
                are: Being::Facing(0),
                ..
            } => false,
            Check::People {
                are,
                users,
                quantifier,
            } => {
                let people = self.people_for(*users, scene);
                quantifier.holds(people, |who| self.is_so_of(who, *are)) == wants
            }
        }
    }

    /// Whether people have something of the hotel's, or have not if that is wanted.
    fn are_wealthy(&self, who: &[Who], has: &Wealth, of: Quantifier, wants: bool) -> bool {
        match has {
            // Of nobody it is not so that they have it, be it any or all of them.
            Wealth::Badge { is_worn: false, .. } if !wants && who.is_empty() => true,
            // Nobody of them has it, or not all, where it is the opposite of any or of all.
            Wealth::Badge { .. } => of.holds(who, |&who| self.is_wealthy(who, has, true)) == wants,
            // And here any or all of them have another amount.
            Wealth::Fund { .. } => of.holds(who, |&who| self.is_wealthy(who, has, wants)),
        }
    }

    /// Whether something is so of somebody.
    fn is_so_of(&self, who: Who, are: Being) -> bool {
        // Zero stands for anything there is.
        let is_it = |has: i32, wanted: u16| match wanted {
            0 => has != 0,
            wanted => has == i32::from(wanted),
        };
        match are {
            Being::Frozen(_) => matches!(who, Who::Visitor(visit) if self.is_frozen(visit)),
            Being::Wearing(effect) => is_it(self.bearing_of(who).effect(), effect),
            Being::Holding(item) => is_it(self.bearing_of(who).holding(), item),
            Being::Facing(ways) => {
                let way = self.unit_of(who).map(|unit| unit.body().rotation());
                way.is_some_and(|way| (ways >> way) & 1 == 1)
            }
        }
    }

    /// Where the people are that a box is about.
    pub(super) fn whereabouts(&self, users: UserSource, scene: &Scene) -> Vec<Position> {
        let people = self.people_for(users, scene);
        let units = people.into_iter().filter_map(|who| self.unit_of(who));
        units.map(Unit::position).collect()
    }

    pub(super) fn is_any_at(&self, position: Position, furniture: &[ItemId]) -> bool {
        let mut there = self.ground.arrangement.at(position);
        there.any(|item| furniture.contains(&item.item.id))
    }

    /// Whether anybody is on something, be it a bot or a pet.
    fn is_occupied(&self, id: ItemId) -> bool {
        let Some(item) = self.ground.arrangement.floor_item(id) else {
            return false;
        };
        let occupied = &self.ground.occupied;
        item.footprint().any(|square| occupied.contains(square))
    }

    /// Whether anything is on top of something.
    fn is_covered(&self, id: ItemId) -> bool {
        let arrangement = &self.ground.arrangement;
        arrangement.floor_item(id).is_some_and(|item| {
            let is_above = |square| {
                let mut there = arrangement.at(square);
                there.any(|other| other.item.id != id && other.z >= item.top())
            };
            item.footprint().any(is_above)
        })
    }

    fn are_alike(
        &self,
        picks: &Picks,
        others: &Picks,
        quantifier: Quantifier,
        scene: &Scene,
    ) -> bool {
        let sorts = |ids: Vec<ItemId>| -> Vec<i32> {
            let items = ids
                .iter()
                .filter_map(|&id| self.ground.arrangement.item(id));
            items.map(|item| item.definition.id).collect()
        };
        let sort_of_these = sorts(self.furniture_for(picks, scene));
        let sort_of_others = sorts(self.others_for(others, scene));
        if sort_of_these.is_empty() {
            return quantifier == Quantifier::All;
        }
        quantifier.holds(sort_of_these, |sort| sort_of_others.contains(&sort))
    }

    fn is_as_it_was(&self, snapshot: &Snapshot, scene: &Scene) -> bool {
        if snapshot.looks.is_empty() {
            return false;
        }
        let arrangement = &self.ground.arrangement;
        let is_same = |looks: &Looks, id| self.is_like(id, looks, snapshot.aspects);
        if snapshot.source == FurniSource::Picked {
            let present = snapshot.looks.iter();
            let present = present.filter(|looks| arrangement.item(looks.id).is_some());
            return snapshot
                .quantifier
                .holds(present, |looks| is_same(looks, looks.id));
        }

        // Other furniture is to be as some of the same sort was, best of all in the same state.
        let model = |item: &Item| {
            let of_its_sort = |looks: &&Looks| {
                let picked = arrangement.item(looks.id);
                picked.is_some_and(|picked| picked.definition.id == item.definition.id)
            };
            let mut models = snapshot.looks.iter().filter(of_its_sort);
            let first = models.clone().next();
            models
                .find(|looks| item.is_in_state(&looks.state))
                .or(first)
        };
        let picks = Picks {
            source: snapshot.source,
            items: Vec::new(),
        };
        let furniture = self.furniture_for(&picks, scene);
        snapshot.quantifier.holds(furniture, |id| {
            let looks = arrangement.item(id).and_then(model);
            looks.is_some_and(|looks| is_same(looks, id))
        })
    }

    /// Whether a piece is as another was, as far as it matters. On a wall, only its state, its place and
    /// how high it is do.
    fn is_like(&self, id: ItemId, looks: &Looks, aspects: Aspects) -> bool {
        let arrangement = &self.ground.arrangement;
        let has_state = |item: &Item| !aspects.state || item.is_in_state(&looks.state);
        if let Some(item) = arrangement.floor_item(id) {
            let square = (item.position.x, item.position.y);
            return has_state(&item.item)
                && (!aspects.position || square == looks.square)
                && (!aspects.altitude || item.z.total_cmp(&looks.z).is_eq())
                && (!aspects.rotation || item.rotation.rotation() == looks.rotation);
        }
        arrangement.wall_item(id).is_some_and(|item| {
            has_state(&item.item)
                && (!aspects.position || looks.wall.as_deref() == Some(item.place.as_str()))
                && (!aspects.altitude || looks.z.total_cmp(&0.0).is_eq())
        })
    }
}
