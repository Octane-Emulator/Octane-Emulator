//! What a selector finds.

use std::collections::BTreeSet;

use super::event::{Cause, Who};
use super::selection::Found;
use super::setting::is_box;
use super::stack::{Scene, Stack};
use crate::floor::Position;
use crate::furniture::wired::{
    Action, FurniSource, Holder, Relation, Selector, Sought, Source, Surroundings, UserSource,
    Variable, hundredths,
};
use crate::furniture::{FloorItem, Item, ItemId, TeamColour};
use crate::room::Room;
use crate::room::bearing::Bearing;
use crate::room::profile::GroupRole;
use crate::room::visitor::Client;
use crate::walking::{Status, Unit};

/// How many selectors may look for one stack, with those in the other stacks they ask.
const MOST_ASKED: u32 = 1_000;

/// How far apart the top of one thing and the bottom of another may be if the one stands on the other.
const GAP: f64 = 0.000_1;

/// How the selectors of a stack are getting on.
#[derive(Debug, Default)]
pub(super) struct Search {
    /// The stacks whose selectors are looking, each because of the one before.
    path: Vec<Position>,
    /// How many selectors have looked.
    asked: u32,
    /// Whether they only look for one of them that is about what they find.
    pub(super) is_ahead: bool,
}

/// Whoever somebody is and what they do, for selectors that go by it.
pub(super) struct Person<'a> {
    pub(super) who: Who,
    unit: &'a Unit,
    pub(super) name: &'a str,
    bearing: Bearing,
    is_asleep: bool,
    /// What they have done just now.
    lately: Option<Action>,
    /// What everybody can still see that they have done.
    shown: Option<Action>,
}

impl<C: Client> Room<C> {
    /// Has a selector look, and settles what is found now.
    pub(super) fn seek(
        &mut self,
        id: ItemId,
        selector: &Selector,
        scene: &mut Scene,
        search: &mut Search,
    ) {
        search.asked += 1;
        if search.asked > MOST_ASKED {
            return;
        }
        if selector.seeks.is_about_found() && !search.is_ahead && !scene.selection.is_sought() {
            // What they miss is told when they look for themselves.
            self.wired.begin_looking();
            search.is_ahead = true;
            self.ask_ahead(scene, search);
            search.is_ahead = false;
            self.wired.end_looking();
        }
        match &selector.seeks {
            Sought::FurniNear(around) => self.seek_furniture_near(selector, around, scene),
            Sought::PeopleNear(around) => self.seek_people_near(selector, around, scene),
            Sought::Elsewhere {
                by_all,
                count,
                items,
            } => {
                let boxes = self.stacks_of(items);
                if boxes.is_empty() {
                    let found = self.sent_or_picked(items, scene);
                    self.settle_furniture(selector, found, scene);
                } else {
                    // What is missing for others is theirs to tell of.
                    self.wired.begin_looking();
                    let found = self.ask_others(id, *by_all, *count, boxes, scene, search);
                    self.wired.end_looking();
                    found.settle(self, selector, scene);
                }
            }
            sought => {
                if let Some(found) = self.furniture_sought(sought, scene) {
                    self.settle_furniture(selector, found, scene);
                } else if let Some(found) = self.people_sought(sought, scene) {
                    self.settle_people_found(selector, found, scene);
                }
            }
        }
    }

    fn settle_furniture(&self, selector: &Selector, found: Vec<ItemId>, scene: &mut Scene) {
        let furni = &mut scene.selection.furni;
        let all = self.all_furniture().map(|item| item.id);
        furni.set(selector.settle(distinct(found), all, furni.these()));
    }

    fn settle_people_found(&self, selector: &Selector, found: Vec<Who>, scene: &mut Scene) {
        let people = &mut scene.selection.people;
        // Bots and pets are in no group, nor among those who are not in one.
        let is_about_groups = matches!(selector.seeks, Sought::Members { .. });
        let all = self.persons().into_iter().map(|person| person.who);
        let all = all.filter(|who| !is_about_groups || matches!(who, Who::Visitor(_)));
        people.set(selector.settle(distinct(found), all, people.these()));
    }

    /// All there is in the room, what hangs on the walls last.
    fn all_furniture(&self) -> impl Iterator<Item = &Item> {
        let arrangement = &self.ground.arrangement;
        let floor = arrangement.floor_items().map(|item| &item.item);
        floor.chain(arrangement.wall_items().map(|item| &item.item))
    }

    /// The furniture on a square, by its number.
    fn on(&self, square: Position) -> impl Iterator<Item = ItemId> {
        self.ground.arrangement.at(square).map(|item| item.item.id)
    }

    /// Everybody in the room, bots and pets included, in the order they came.
    pub(super) fn persons(&self) -> Vec<Person<'_>> {
        let now = self.wired.now();
        let visitors = self.visitors.iter().map(|visitor| Person {
            who: Who::Visitor(visitor.visit),
            unit: &visitor.unit,
            name: &visitor.profile.name,
            bearing: visitor.bearing,
            is_asleep: visitor.idleness.is_asleep(),
            lately: visitor.doings.lately(now),
            shown: visitor.doings.shown(now),
        });
        let bots = self.residents.iter().map(|resident| Person {
            who: Who::Bot(resident.bot.id),
            unit: &resident.unit,
            name: &resident.bot.name,
            bearing: resident.bearing,
            is_asleep: false,
            lately: None,
            shown: None,
        });
        let pets = self.companions.iter().map(|companion| Person {
            who: Who::Pet(companion.pet.id),
            unit: &companion.unit,
            name: &companion.pet.name,
            bearing: Bearing::default(),
            is_asleep: false,
            lately: None,
            shown: None,
        });
        let mut everybody: Vec<Person<'_>> = visitors.chain(bots).chain(pets).collect();
        everybody.sort_by_key(|person| person.unit.id());
        everybody
    }

    /// The furniture a selector seeks, or nothing if it seeks people. One that is about no part of the room
    /// does not look at all.
    fn furniture_sought(&self, sought: &Sought, scene: &Scene) -> Option<Vec<ItemId>> {
        let arrangement = &self.ground.arrangement;
        Some(match sought {
            Sought::FurniIn(area) => {
                if area.is_empty() {
                    return None;
                }
                let layout = &self.ground.layout;
                let columns = 0..layout.width();
                let squares = columns.flat_map(|x| (0..layout.length()).map(move |y| (x, y)));
                squares
                    .filter(|&(x, y)| area.contains(x, y))
                    .flat_map(|(x, y)| self.on(Position::new(x, y)))
                    .collect()
            }
            Sought::Alike { picks, same_state } => {
                let sort = |item: &Item| {
                    let state = same_state.then(|| item.settled_state().into_owned());
                    (item.definition.id, state)
                };
                let models = match picks.source {
                    FurniSource::Selector => Vec::new(),
                    _ => self.picked_at(picks, scene),
                };
                let models = models.into_iter().filter_map(|id| arrangement.item(id));
                let sorts: BTreeSet<_> = models.map(sort).collect();
                let is_alike = |item: &&Item| sorts.contains(&sort(item));
                self.all_furniture()
                    .filter(is_alike)
                    .map(|item| item.id)
                    .collect()
            }
            Sought::High {
                comparison,
                hundredths: height,
            } => {
                let is_there =
                    |item: &&FloorItem| comparison.is_met(hundredths(item.z).cmp(height));
                let there = arrangement.floor_items().filter(is_there);
                there.map(|item| item.item.id).collect()
            }
            Sought::OnFurni { relation, picks } => {
                let others = self.furniture_for(picks, scene).into_iter();
                let others = others.filter_map(|id| arrangement.floor_item(id));
                others
                    .flat_map(|other| {
                        let there = other.footprint().flat_map(|square| arrangement.at(square));
                        there.filter(move |item| relation.is_so(item, other))
                    })
                    .map(|item| item.item.id)
                    .collect()
            }
            Sought::These(items) => {
                let here = |id: &ItemId| arrangement.item(*id).is_some();
                items.iter().copied().filter(here).collect()
            }
            Sought::Having(having) if having.of == Holder::Furni => {
                having.variable.as_ref()?;
                self.furniture_having(having, scene)
            }
            // Without a signal there is nothing amiss: it finds nothing.
            Sought::FurniSignalled if scene.event.cause != Cause::Signalled => Vec::new(),
            Sought::FurniSignalled => {
                self.furniture_from(FurniSource::Signal, [].into_iter(), scene)
            }
            _ => return None,
        })
    }

    /// The people a selector seeks, or nothing if it seeks furniture.
    fn people_sought(&self, sought: &Sought, scene: &Scene) -> Option<Vec<Who>> {
        let whoever = |is_sought: &dyn Fn(&Person<'_>) -> bool| {
            let everybody = self.persons().into_iter();
            let found = everybody.filter(is_sought).map(|person| person.who);
            Some(found.collect())
        };
        match sought {
            Sought::PeopleIn(area) if !area.is_empty() => whoever(&|person| {
                let Position { x, y } = person.unit.position();
                area.contains(x, y)
            }),
            Sought::PeopleOnFurni(picks) => {
                let arrangement = &self.ground.arrangement;
                let furniture = self.furniture_for(picks, scene).into_iter();
                let furniture = furniture.filter_map(|id| arrangement.floor_item(id));
                let squares: BTreeSet<Position> =
                    furniture.flat_map(FloorItem::footprint).collect();
                whoever(&|person| squares.contains(&person.unit.position()))
            }
            Sought::Having(having) => {
                having.variable.as_ref()?;
                let everybody = self.persons().into_iter().map(|person| person.who);
                Some(self.people_having(everybody.collect(), having, scene))
            }
            Sought::PeopleSignalled if scene.event.cause != Cause::Signalled => Some(Vec::new()),
            Sought::PeopleSignalled => Some(self.people_for(UserSource::Signal, scene)),
            Sought::Sorts(sorts) => whoever(&|person| match person.who {
                Who::Visitor(_) => sorts.has_players(),
                Who::Bot(_) => sorts.has_bots(),
                Who::Pet(_) => sorts.has_pets(),
            }),
            Sought::Players(team) => whoever(&|person| {
                let Who::Visitor(visit) = person.who else {
                    return false;
                };
                let plays_in = self.side_of(visit).map(TeamColour::number);
                plays_in.is_some_and(|number| team.is_none_or(|team| i32::from(team) == number))
            }),
            Sought::Doing(action) => {
                whoever(&|person| person.does(*action) || scene.event.is_of(person.who, *action))
            }
            Sought::Named(names) => {
                let names: BTreeSet<&str> = names.split('\t').filter(|n| !n.is_empty()).collect();
                whoever(&|person| names.contains(person.name.to_lowercase().as_str()))
            }
            Sought::Holding(thing) => whoever(&|person| {
                matches!(person.who, Who::Visitor(_)) && person.bearing.holding() == *thing
            }),
            Sought::Members { is_other, group } => {
                let is_in = |groups: &[i32]| *group > 0 && groups.contains(group);
                let visitors = self.visitors.iter().filter(|visitor| {
                    let profile = &visitor.profile;
                    if *is_other {
                        is_in(&profile.groups)
                    } else {
                        profile.group_role != GroupRole::None
                    }
                });
                Some(visitors.map(|v| Who::Visitor(v.visit)).collect())
            }
            _ => None,
        }
    }

    fn seek_furniture_near(&self, selector: &Selector, around: &Surroundings, scene: &mut Scene) {
        let at = self.middles(around, scene);
        if around.squares.is_empty() || at.is_empty() {
            return;
        }
        let on = |squares: Vec<Position>| {
            let there = squares.into_iter().flat_map(|square| self.on(square));
            distinct(there.collect())
        };
        let found = on(self.squares(&at, |at| around.chosen(at)));
        let near = if selector.inverts {
            on(self.squares(&at, |at| around.all(at)))
        } else {
            Vec::new()
        };
        let furni = &mut scene.selection.furni;
        furni.set(selector.settle_near(found, near, furni.these()));
    }

    fn seek_people_near(&self, selector: &Selector, around: &Surroundings, scene: &mut Scene) {
        let at = self.middles(around, scene);
        if around.squares.is_empty() || at.is_empty() {
            return;
        }
        let on = |squares: Vec<Position>| {
            let squares: BTreeSet<Position> = squares.into_iter().collect();
            let mut everybody = self.persons();
            everybody.retain(|person| squares.contains(&person.unit.position()));
            everybody.iter().map(|person| person.who).collect()
        };
        let found = on(self.squares(&at, |at| around.chosen(at)));
        let near: Vec<Who> = if selector.inverts {
            on(self.squares(&at, |at| around.all(at)))
        } else {
            Vec::new()
        };
        let people = &mut scene.selection.people;
        people.set(selector.settle_near(found, near, people.these()));
    }

    /// Where those are that a selector looks around, each place once.
    fn middles(&self, around: &Surroundings, scene: &Scene) -> Vec<Position> {
        let place = |id: ItemId| {
            let item = self.ground.arrangement.floor_item(id);
            item.map(|item| item.position)
        };
        let actor = || {
            let actor = scene.event.who.and_then(|who| self.unit_of(who));
            actor.map(Unit::position)
        };
        let of_item = || scene.event.item.and_then(place);
        // What becomes of what is there by itself, or of a table, does so on no square.
        let is_nowhere = scene.event.varied.as_ref().is_some_and(|varied| {
            varied.table.is_some() || matches!(varied.variable, Variable::BuiltIn(_))
        });
        let one = |at: Option<Position>| at.into_iter().collect();
        let places: Vec<Position> = match around.around {
            Source::People(UserSource::Trigger) if is_nowhere => one(actor()),
            Source::People(UserSource::Trigger) => one(actor().or_else(of_item)),
            Source::People(users @ (UserSource::Signal | UserSource::Clicked)) => {
                // Whom a bot has got to is as good as whom somebody has clicked.
                let target = scene.event.target.filter(|_| users == UserSource::Clicked);
                if let Some(target) = target.and_then(|who| self.unit_of(who)) {
                    return vec![target.position()];
                }
                let people = scene.selection.people.these().iter();
                let places = people.filter_map(|&who| self.unit_of(who));
                let places: Vec<Position> = places.map(Unit::position).collect();
                if places.is_empty() {
                    one(actor())
                } else {
                    places
                }
            }
            Source::Furni(FurniSource::Trigger) => one(of_item()),
            Source::Furni(FurniSource::Picked) => {
                around.items.iter().copied().filter_map(place).collect()
            }
            Source::Furni(FurniSource::Signal) => {
                let furni = scene.selection.furni.these().iter();
                let places: Vec<Position> = furni.copied().filter_map(place).collect();
                if places.is_empty() {
                    one(of_item())
                } else {
                    places
                }
            }
            Source::People(_) | Source::Furni(_) => Vec::new(),
        };
        distinct(places)
    }

    /// The squares of the room that are drawn around some places, each once.
    fn squares<I: Iterator<Item = (i32, i32)>>(
        &self,
        middles: &[Position],
        drawn: impl Fn((i32, i32)) -> I,
    ) -> Vec<Position> {
        let layout = &self.ground.layout;
        let row = usize::from(layout.width());
        let mut is_drawn = vec![false; row * usize::from(layout.length())];
        let mut squares = Vec::new();
        for middle in middles {
            for (x, y) in drawn((middle.x.into(), middle.y.into())) {
                let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
                    continue;
                };
                let square = Position::new(x, y);
                let index = usize::from(y) * row + usize::from(x);
                if layout.holds(square)
                    && let Some(is_drawn) = is_drawn.get_mut(index)
                    && !std::mem::replace(is_drawn, true)
                {
                    squares.push(square);
                }
            }
        }
        squares
    }

    /// The squares that some boxes lie on, each once. A chest goes for a box here.
    fn stacks_of(&self, items: &[ItemId]) -> Vec<Position> {
        let arrangement = &self.ground.arrangement;
        let boxes = items.iter().filter_map(|&id| arrangement.floor_item(id));
        let boxes = boxes.filter(|item| is_box(&item.item) || item.item.chest.is_some());
        distinct(boxes.map(|item| item.position).collect())
    }

    /// The furniture that came along with a signal, or else what was picked.
    fn sent_or_picked(&self, picked: &[ItemId], scene: &Scene) -> Vec<ItemId> {
        let sent = self.furniture_at(FurniSource::Signal, [].into_iter(), scene);
        if sent.is_empty() {
            self.furniture_at(FurniSource::Picked, picked.iter().copied(), scene)
        } else {
            sent
        }
    }

    /// Has the selectors in other stacks look, and gives back what they find: all of it, or what every stack
    /// finds. A stack that is looking already finds nothing, so that none asks itself.
    fn ask_others(
        &mut self,
        id: ItemId,
        by_all: bool,
        count: u8,
        mut stacks: Vec<Position>,
        scene: &Scene,
        search: &mut Search,
    ) -> Elsewhere {
        let count = usize::from(count);
        if count > 0 && count < stacks.len() {
            self.chance.shuffle(&mut stacks);
            stacks.truncate(count);
        }
        let own = self.ground.arrangement.floor_item(id);
        let own = own.map(|item| item.position);
        let own = own.filter(|own| !search.path.contains(own));
        search.path.extend(own);

        let mut found = Elsewhere::default();
        for (index, square) in stacks.into_iter().enumerate() {
            let there = self.ask_stack(square, scene, search);
            if by_all && index > 0 {
                found.furni.retain(|id| there.furni.contains(id));
                found.people.retain(|who| there.people.contains(who));
            } else {
                found.furni.extend(there.furni);
                found.people.extend(there.people);
            }
        }
        if own.is_some() {
            search.path.pop();
        }
        found
    }

    /// Has the selectors in another stack look, in the order they lie.
    fn ask_stack(&mut self, square: Position, scene: &Scene, search: &mut Search) -> Elsewhere {
        let stack = Stack::at(square, &self.ground.arrangement, &self.wired);
        if stack.selectors.is_empty() || search.path.contains(&square) {
            return Elsewhere::default();
        }
        search.path.push(square);
        let mut there = Scene::new(scene.trigger, scene.event.clone(), scene.firing);
        there.selection.furni = Found::given(Some(scene.trigger));
        there.selection.people = Found::given(scene.event.who);
        for (id, setup) in &stack.selectors {
            if let Some(selector) = super::selection::selector(setup) {
                self.seek(*id, selector, &mut there, search);
            }
        }
        search.path.pop();
        let (furni, people) = (there.selection.furni, there.selection.people);
        Elsewhere {
            furni: furni.sought().unwrap_or_default().to_vec(),
            people: people.sought().unwrap_or_default().to_vec(),
        }
    }
}

/// What the selectors in other stacks have found.
#[derive(Debug, Default)]
struct Elsewhere {
    furni: Vec<ItemId>,
    people: Vec<Who>,
}

impl Elsewhere {
    /// Settles what is found now that the others have found this.
    fn settle<C: Client>(self, room: &Room<C>, selector: &Selector, scene: &mut Scene) {
        room.settle_furniture(selector, self.furni, scene);
        room.settle_people_found(selector, self.people, scene);
    }
}

impl Person<'_> {
    /// Whether they do something, or have done so a moment ago.
    fn does(&self, action: Action) -> bool {
        self.is_at(action)
            || (action == Action::Wave && self.unit.status(Status::Wave).is_some())
            || self.lately.is_some_and(|lately| action.is_done_by(lately))
    }

    /// Whether they do something, or everybody can still see that they have.
    pub(super) fn is_seen_to(&self, action: Action) -> bool {
        self.is_at(action) || self.shown.is_some_and(|shown| action.is_done_by(shown))
    }

    /// Whether they are doing something right now that lasts.
    fn is_at(&self, action: Action) -> bool {
        let is_in = |status| self.unit.status(status).is_some();
        let is_down = is_in(Status::Sit) || is_in(Status::Lay);
        match action {
            Action::Sit => is_in(Status::Sit),
            Action::Lie => is_in(Status::Lay),
            Action::Stand => !is_down,
            Action::Asleep => self.is_asleep,
            Action::Awake => !self.is_asleep,
            Action::Sign(None) => is_in(Status::Sign),
            Action::Sign(Some(sign)) => {
                self.unit.status(Status::Sign) == Some(sign.to_string().as_str())
            }
            Action::Dance(None) => self.bearing.is_dancing(),
            Action::Dance(Some(dance)) => self.bearing.dancing() == i32::from(dance),
            Action::Wave | Action::Kiss | Action::Laugh | Action::Respect => false,
        }
    }
}

impl Relation {
    /// Whether a piece is where it is to be next to another one, on a square that both are on.
    fn is_so(self, item: &FloorItem, other: &FloorItem) -> bool {
        if item.item.id == other.item.id {
            return matches!(self, Self::Level | Self::Anywhere);
        }
        let height = |z: f64| f64::from(hundredths(z)) / 100.0;
        match self {
            Self::Above => height(item.z) >= height(other.top()) - GAP,
            Self::Below => height(item.top()) <= height(other.z) + GAP,
            Self::Level => hundredths(item.z) == hundredths(other.z),
            Self::Anywhere => true,
        }
    }
}

/// These in the same order, each once.
fn distinct<T: Copy + Ord>(mut these: Vec<T>) -> Vec<T> {
    let mut seen = BTreeSet::new();
    these.retain(|&one| seen.insert(one));
    these
}
