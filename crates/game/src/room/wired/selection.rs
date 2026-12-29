//! What the selectors of a stack find for the other boxes in it.
//!
//! Every selector adds to what those before it have found, or leaves only some of that. The latter have
//! their turn when all of the others have had theirs, wherever they lie. Extras that filter go last.
//!
//! There is a difference between having found nothing and nobody having looked: effects that are about what
//! selectors find do nothing either way, but a stack that calls another passes on whatever set it off if
//! nobody has looked for anything else.

use std::cell::Cell;

use super::event::{Event, Who};
use super::seek::Search;
use super::stack::{Laid, Scene, Stack};
use super::variables::Keeper;
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Extra, Filter, Holder, Ranking, Selector, Setup, Sought, Subject, Variable,
};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::walking::Unit;

/// How much a selection has to hold to be as much work again as a condition.
const WORK_FOR_ONE: usize = 10;

/// The furniture or the people that have been found.
#[derive(Debug, Clone)]
pub(super) struct Found<T> {
    these: Vec<T>,
    /// Whether anybody has looked for them.
    is_sought: bool,
}

impl<T> Default for Found<T> {
    fn default() -> Self {
        Self {
            these: Vec::new(),
            is_sought: false,
        }
    }
}

impl<T> Found<T> {
    /// What selectors in another stack begin with, though nobody has looked for it.
    pub(super) fn given(these: Option<T>) -> Self {
        Self {
            these: these.into_iter().collect(),
            is_sought: false,
        }
    }

    /// What there is, be it because somebody has looked for it or not.
    pub(super) fn these(&self) -> &[T] {
        &self.these
    }

    /// What has been found, if anybody has looked for it.
    pub(super) fn sought(&self) -> Option<&[T]> {
        self.is_sought.then_some(self.these.as_slice())
    }

    /// Somebody has looked, and this is what there is now.
    pub(super) fn set(&mut self, these: Vec<T>) {
        self.these = these;
        self.is_sought = true;
    }
}

/// What the selectors of a stack have found.
#[derive(Debug, Clone, Default)]
pub(super) struct Selection {
    pub(super) furni: Found<ItemId>,
    pub(super) people: Found<Who>,
    /// What they would have found, if none of them could look for they have just now. It counts from when a box
    /// asks for it.
    otherwise: Option<Box<Otherwise>>,
}

/// What selectors would have found.
#[derive(Debug, Clone)]
struct Otherwise {
    furni: Found<ItemId>,
    people: Found<Who>,
    is_asked_for: Cell<bool>,
}

impl Selection {
    /// The furniture that has been found, for a box that is about it.
    pub(super) fn ask_for_furni(&self) -> &[ItemId] {
        self.ask();
        self.furni_now().sought().unwrap_or_default()
    }

    /// The people that have been.
    pub(super) fn ask_for_people(&self) -> &[Who] {
        self.ask();
        self.people_now().sought().unwrap_or_default()
    }

    fn ask(&self) {
        if let Some(otherwise) = &self.otherwise {
            otherwise.is_asked_for.set(true);
        }
    }

    /// Whether no box has asked for what the selectors would have found.
    pub(super) fn is_open(&self) -> bool {
        self.otherwise
            .as_ref()
            .is_some_and(|otherwise| !otherwise.is_asked_for.get())
    }

    fn counting(&self) -> Option<&Otherwise> {
        let otherwise = self.otherwise.as_deref();
        otherwise.filter(|otherwise| otherwise.is_asked_for.get())
    }

    /// The furniture that counts as found by now.
    pub(super) fn furni_now(&self) -> &Found<ItemId> {
        self.counting().map_or(&self.furni, |other| &other.furni)
    }

    /// The people that do.
    pub(super) fn people_now(&self) -> &Found<Who> {
        self.counting().map_or(&self.people, |other| &other.people)
    }

    /// What a stack begins with that another has called: what that one has found, as far as it is anything.
    pub(super) fn passed_on(furni: Vec<ItemId>, people: Vec<Who>) -> Self {
        let mut selection = Self::default();
        if !furni.is_empty() {
            selection.furni.set(furni);
        }
        if !people.is_empty() {
            selection.people.set(people);
        }
        selection
    }

    /// Whether anybody has looked for anything.
    pub(super) const fn is_sought(&self) -> bool {
        self.furni.is_sought || self.people.is_sought
    }

    /// How much there is of it. A stack is about its trigger and whoever set that off, as long as nobody has
    /// looked for others.
    pub(super) fn size(&self, event: &Event) -> usize {
        let (furni, people) = self.counts(event, false);
        furni + people
    }

    /// The same for the furniture and for the people. While selectors still look, only what they have found
    /// counts.
    pub(super) fn counts(&self, event: &Event, is_selecting: bool) -> (usize, usize) {
        let usual = |many: usize| if is_selecting { 0 } else { many };
        let furni = self.furni_now().sought().map_or(usual(1), <[ItemId]>::len);
        let people = self.people_now().sought();
        let whoever = usize::from(event.who.is_some());
        (furni, people.map_or(usual(whoever), <[Who]>::len))
    }

    /// How much more work it makes of a stack.
    pub(super) fn work(&self, event: &Event) -> u32 {
        u32::try_from(self.size(event).div_euclid(WORK_FOR_ONE)).unwrap_or(u32::MAX)
    }

    /// Whether there is what some of the selectors that have looked cannot do without: anything around what
    /// they looked around.
    fn suffices(&self, selectors: &[&Selector], event: &Event) -> bool {
        selectors.iter().all(|selector| match selector.seeks {
            Sought::FurniNear(_) => self.furni.sought().is_none_or(|furni| !furni.is_empty()),
            Sought::PeopleNear(_) => self
                .people
                .sought()
                .map_or(event.who.is_some(), |people| !people.is_empty()),
            _ => true,
        })
    }
}

/// What came of having the selectors of a stack look.
#[derive(Debug)]
pub(super) struct Looked {
    /// Those that did. They light up once the stack goes off.
    pub(super) selectors: Vec<ItemId>,
    /// Whether they found what the stack cannot do without.
    pub(super) suffices: bool,
}

/// What a selector is set to.
pub(super) fn selector(setup: &Setup) -> Option<&Selector> {
    match setup {
        Setup::Selector(selector) => Some(selector),
        _ => None,
    }
}

impl<C: Client> Room<C> {
    /// Has the selectors of a stack look, and the filters leave some of what they find.
    pub(super) fn select(&mut self, stack: &Stack, scene: &mut Scene) -> Looked {
        let is_somebody_there = self.is_somebody_there(&scene.event);
        let can_look = |(_, setup): &&Laid| {
            selector(setup).is_some_and(|own| is_somebody_there || !own.seeks.needs_somebody())
        };
        let all: Vec<Laid> = stack.selectors.iter().filter(can_look).cloned().collect();
        let errand = self.errand();
        let is_awake = |laid: &&Laid| {
            let now = self.wired.clock.now();
            let placed = self.wired.boxes.get_mut(&laid.0);
            placed.is_some_and(|placed| placed.memory.may_act(errand, now, 0))
        };
        let awake: Vec<Laid> = all.iter().filter(is_awake).cloned().collect();
        self.have_looked(&awake, scene, &mut Search::default());
        self.sift(stack, scene);
        if awake.len() < all.len() && !scene.selection.is_sought() {
            self.look_otherwise(stack, scene);
        }
        let selectors: Vec<&Selector> = awake
            .iter()
            .filter_map(|(_, setup)| selector(setup))
            .collect();
        Looked {
            suffices: scene.selection.suffices(&selectors, &scene.event),
            selectors: awake.iter().map(|&(id, _)| id).collect(),
        }
    }

    /// Some selectors have looked just now for something else that happened at the same time. What the other boxes
    /// are about is still what they find.
    pub(super) fn look_otherwise(&mut self, stack: &Stack, scene: &mut Scene) {
        let is_somebody_there = self.is_somebody_there(&scene.event);
        let can_look = |(_, setup): &&Laid| {
            selector(setup).is_some_and(|own| is_somebody_there || !own.seeks.needs_somebody())
        };
        let all: Vec<Laid> = stack.selectors.iter().filter(can_look).cloned().collect();
        let mut again = scene.clone();
        again.selection = Selection::default();
        let mut search = Search::default();
        search.is_ahead = true;
        // It was told already what they miss.
        self.wired.begin_looking();
        self.have_looked(&all, &mut again, &mut search);
        self.sift(stack, &mut again);
        self.wired.end_looking();
        let Selection { furni, people, .. } = again.selection;
        if furni.is_sought || people.is_sought {
            scene.selection.otherwise = Some(Box::new(Otherwise {
                furni,
                people,
                is_asked_for: Cell::new(false),
            }));
        }
    }

    /// The furniture that the selectors beside a trigger find because of something that has happened, or
    /// nothing if none of them looks for any.
    pub(super) fn found_beside(&mut self, trigger: ItemId, event: &Event) -> Vec<ItemId> {
        let scene = self.looked_beside(trigger, event);
        let found = scene
            .as_ref()
            .and_then(|scene| scene.selection.furni.sought());
        found.map(<[ItemId]>::to_vec).unwrap_or_default()
    }

    /// The people they find, or nobody if none of them looks for any.
    pub(super) fn people_beside(&mut self, trigger: ItemId, event: &Event) -> Vec<Who> {
        let scene = self.looked_beside(trigger, event);
        let found = scene
            .as_ref()
            .and_then(|scene| scene.selection.people.sought());
        found.map(<[Who]>::to_vec).unwrap_or_default()
    }

    /// What happens as the selectors beside a trigger see it that have looked.
    fn looked_beside(&mut self, trigger: ItemId, event: &Event) -> Option<Scene> {
        let arrangement = &self.ground.arrangement;
        let lies = arrangement.floor_item(trigger)?;
        let stack = Stack::at(lies.position, arrangement, &self.wired);
        let mut scene = Scene::new(trigger, event.clone(), 0);
        self.have_looked(&stack.selectors, &mut scene, &mut Search::default());
        self.sift(&stack, &mut scene);
        Some(scene)
    }

    /// The furniture that the selectors beside the trigger of a stack find now, whatever they have found before.
    pub(super) fn found_anew(&mut self, scene: &Scene) -> Vec<ItemId> {
        let arrangement = &self.ground.arrangement;
        let Some(lies) = arrangement.floor_item(scene.trigger) else {
            return Vec::new();
        };
        let stack = Stack::at(lies.position, arrangement, &self.wired);
        let mut again = scene.clone();
        again.selection = Selection::default();
        let mut search = Search::default();
        search.is_ahead = true;
        self.have_looked(&stack.selectors, &mut again, &mut search);
        self.sift(&stack, &mut again);
        let found = again.selection.furni.sought();
        found.map(<[ItemId]>::to_vec).unwrap_or_default()
    }

    /// A selector is about what the selectors beside the trigger find, and is the first to look: has all of
    /// them look for it, itself included, which finds nothing yet.
    pub(super) fn ask_ahead(&mut self, scene: &mut Scene, search: &mut Search) {
        let arrangement = &self.ground.arrangement;
        let Some(lies) = arrangement.floor_item(scene.trigger) else {
            return;
        };
        let stack = Stack::at(lies.position, arrangement, &self.wired);
        let mut ahead = Scene::new(scene.trigger, scene.event.clone(), scene.firing);
        self.have_looked(&stack.selectors, &mut ahead, search);
        self.sift(&stack, &mut ahead);
        let Selection { furni, people, .. } = ahead.selection;
        if furni.is_sought {
            scene.selection.furni = furni;
        }
        if people.is_sought {
            scene.selection.people = people;
        }
    }

    /// Has some selectors look: first those that add to what is found, then those that leave some of it.
    fn have_looked(&mut self, selectors: &[Laid], scene: &mut Scene, search: &mut Search) {
        let is_somebody_there = self.is_somebody_there(&scene.event);
        let was_selecting = std::mem::replace(&mut scene.is_selecting, true);
        for narrows in [false, true] {
            for (id, setup) in selectors {
                if let Some(selector) = selector(setup)
                    && selector.narrows == narrows
                    && (is_somebody_there || !selector.seeks.needs_somebody())
                {
                    self.seek(*id, selector, scene, search);
                }
            }
        }
        scene.is_selecting = was_selecting;
    }

    /// Leaves only as much as the filters of a stack do. Where nobody has looked, one leaves nothing.
    ///
    /// Those that go by a variable have their turn first, by their numbers, and how many the others leave is
    /// settled before any of them has.
    fn sift(&mut self, stack: &Stack, scene: &mut Scene) {
        let most = [false, true].map(|of_people| self.most_left(stack, of_people, scene));
        let mut rankings: Vec<(ItemId, &Ranking)> = rankings(stack).collect();
        rankings.sort_by_key(|&(id, _)| id);
        for of in [Holder::Furni, Holder::User] {
            let own = rankings.iter().filter(|(_, ranking)| ranking.of == of);
            for (_, ranking) in own {
                self.rank(ranking, scene);
            }
        }

        let [furni, people] = most;
        let found = &mut scene.selection;
        if let Some((most, is_random)) = furni {
            if is_random && found.furni.these.len() > most {
                self.chance.shuffle(&mut found.furni.these);
            }
            found.furni.cut(most);
        }
        if let Some((most, _)) = people {
            if found.people.these.len() > most {
                self.chance.shuffle(&mut found.people.these);
            }
            found.people.cut(most);
        }
    }

    /// Leaves the first of what has been found in the order of a variable, or nothing if nobody has looked.
    fn rank(&self, ranking: &Ranking, scene: &mut Scene) {
        if ranking.of == Holder::Furni {
            let found = scene.selection.furni.sought().unwrap_or_default();
            let first = self.first_of(found.iter().copied(), ranking, scene, |id| {
                (Some(Keeper::Piece(id)), id.get())
            });
            scene.selection.furni.set(first);
        } else {
            let found = scene.selection.people.sought().unwrap_or_default();
            let first = self.first_of(found.iter().copied(), ranking, scene, |who| {
                let unit = self.unit_of(who).map(Unit::id);
                (self.keeper_of(who), unit.unwrap_or_default())
            });
            scene.selection.people.set(first);
        }
    }

    /// How much the filters of a stack leave, if there are any that leave some, and whether chance picks what.
    fn most_left(&self, stack: &Stack, of_people: bool, scene: &Scene) -> Option<(usize, bool)> {
        let filters = stack.extras.iter().filter_map(|(_, setup)| match &**setup {
            Setup::Extra(Extra::Filter(filter)) => Some(filter),
            _ => None,
        });
        let amount = |filter: &Filter| {
            let Some(variable) = filter.variable else {
                return filter.amount;
            };
            // It is whoever or whatever set the stack off that has the variable.
            let what = Subject {
                variable: Some(Variable::Made(variable)),
                holder: filter.holder,
                ..Subject::default()
            };
            Filter::amount(self.number_by(&what, scene).unwrap_or_default())
        };
        filters
            .filter(|filter| filter.of_people == of_people)
            .map(|filter| (usize::from(amount(filter)), filter.is_random))
            .filter(|&(amount, _)| amount > 0)
            .reduce(|(least, is_any_random), (amount, is_random)| {
                (least.min(amount), is_any_random || is_random)
            })
    }
}

/// What the extras of a stack go by that leave the first in the order of a variable.
fn rankings(stack: &Stack) -> impl Iterator<Item = (ItemId, &Ranking)> {
    stack
        .extras
        .iter()
        .filter_map(|(id, setup)| match &**setup {
            Setup::Extra(Extra::Rank(ranking)) => Some((*id, ranking)),
            _ => None,
        })
}

impl<T> Found<T> {
    /// Leaves the first so many of what has been found, which is nothing if nobody has looked.
    fn cut(&mut self, most: usize) {
        let most = if self.is_sought { most } else { 0 };
        self.these.truncate(most);
        self.is_sought = true;
    }
}
