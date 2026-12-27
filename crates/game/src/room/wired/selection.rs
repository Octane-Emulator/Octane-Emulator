//! What the selectors of a stack find for the other boxes in it.
//!
//! Every selector adds to what those before it have found, or leaves only some of that. The latter have
//! their turn when all of the others have had theirs, wherever they lie. Extras that filter go last.
//!
//! There is a difference between having found nothing and nobody having looked: effects that are about what
//! selectors find do nothing either way, but a stack that calls another passes on whatever set it off if
//! nobody has looked for anything else.

use super::event::{Event, Who};
use super::seek::Search;
use super::stack::{Laid, Scene, Stack};
use crate::furniture::ItemId;
use crate::furniture::wired::{Extra, Selector, Setup, Sought};
use crate::room::Room;
use crate::room::visitor::Client;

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
}

impl Selection {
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
        let furni = self.furni.sought().map_or(1, <[ItemId]>::len);
        let people = self.people.sought();
        furni + people.map_or(usize::from(event.who.is_some()), <[Who]>::len)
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
        let is_awake = |laid: &&Laid| {
            let clock = &self.wired.clock;
            let placed = self.wired.boxes.get_mut(&laid.0);
            placed.is_some_and(|placed| placed.memory.may_act(clock, 0))
        };
        let awake: Vec<Laid> = stack.selectors.iter().filter(is_awake).cloned().collect();
        self.have_looked(&awake, scene, &mut Search::default());
        self.sift(stack, &mut scene.selection);
        if awake.len() < stack.selectors.len() && !scene.selection.is_sought() {
            // Some have looked just now for something else that happened at the same time. What the other
            // boxes are about is still what they find.
            let mut search = Search::default();
            search.is_ahead = true;
            self.have_looked(&stack.selectors, scene, &mut search);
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

    /// The furniture that the selectors beside a trigger find because of something that has happened, or
    /// nothing if none of them looks for any.
    pub(super) fn found_beside(&mut self, trigger: ItemId, event: &Event) -> Vec<ItemId> {
        let arrangement = &self.ground.arrangement;
        let Some(lies) = arrangement.floor_item(trigger) else {
            return Vec::new();
        };
        let stack = Stack::at(lies.position, arrangement, &self.wired);
        let mut scene = Scene::new(trigger, event.clone(), 0);
        self.have_looked(&stack.selectors, &mut scene, &mut Search::default());
        self.sift(&stack, &mut scene.selection);
        let found = scene.selection.furni.sought();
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
        self.sift(&stack, &mut ahead.selection);
        let Selection { furni, people } = ahead.selection;
        if furni.is_sought {
            scene.selection.furni = furni;
        }
        if people.is_sought {
            scene.selection.people = people;
        }
    }

    /// Has some selectors look: first those that add to what is found, then those that leave some of it.
    fn have_looked(&mut self, selectors: &[Laid], scene: &mut Scene, search: &mut Search) {
        for narrows in [false, true] {
            for (id, setup) in selectors {
                if let Some(selector) = selector(setup)
                    && selector.narrows == narrows
                {
                    self.seek(*id, selector, scene, search);
                }
            }
        }
    }

    /// Leaves only as much as the filters of a stack do. Where nobody has looked, one leaves nothing.
    fn sift(&mut self, stack: &Stack, found: &mut Selection) {
        if let Some((most, is_random)) = most_left(stack, false) {
            if is_random && found.furni.these.len() > most {
                self.chance.shuffle(&mut found.furni.these);
            }
            found.furni.cut(most);
        }
        if let Some((most, _)) = most_left(stack, true) {
            if found.people.these.len() > most {
                self.chance.shuffle(&mut found.people.these);
            }
            found.people.cut(most);
        }
    }
}

impl<T> Found<T> {
    /// Leaves the first so many of what has been found, which is nothing if nobody has looked.
    fn cut(&mut self, most: usize) {
        let most = if self.is_sought { most } else { 0 };
        self.these.truncate(most);
        self.is_sought = true;
    }
}

/// How much the filters of a stack leave, if there are any, and whether chance picks what.
///
/// One that leaves as many as a variable says leaves them all, for there are no variables here yet.
fn most_left(stack: &Stack, of_people: bool) -> Option<(usize, bool)> {
    let filters = stack.extras.iter().filter_map(|(_, setup)| match &**setup {
        Setup::Extra(Extra::Filter(filter)) => Some(filter),
        _ => None,
    });
    filters
        .filter(|filter| filter.of_people == of_people)
        .filter(|filter| filter.variable.is_none() && filter.amount > 0)
        .map(|filter| (usize::from(filter.amount), filter.is_random))
        .reduce(|(least, is_any_random), (amount, is_random)| {
            (least.min(amount), is_any_random || is_random)
        })
}
