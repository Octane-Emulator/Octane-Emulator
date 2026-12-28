//! Statues on which somebody promises to achieve something. The hotel knows what was promised; a statue only shows it.

use super::Room;
use super::ledger::Entry;
use super::visitor::{Client, VisitId};
use crate::furniture::details::Details;
use crate::furniture::{Engraving, Item, ItemId, Shown};
use crate::wall_clock::now;

/// What somebody wants with a statue of theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromiseWish {
    /// To see what is promised, or to promise to get further with the achievement of this number if nothing is.
    See(i32),
    /// To promise something else.
    TakeBack,
}

fn is_statue(item: &Item) -> bool {
    item.definition.kind.shown == Shown::Details(Details::Promise)
}

/// The state of something that leaves the room, if it is a statue whose promise was broken. It is as good as new then.
pub(super) fn renewed(item: &Item) -> Option<String> {
    let is_broken =
        is_statue(item) && Engraving::read(&item.state).at(now()).outcome == Engraving::BROKEN;
    is_broken.then(|| Engraving::default().state())
}

impl<C: Client> Room<C> {
    /// Somebody wants something with a promise. It is theirs to make only on what is theirs.
    pub(super) fn ask_promise(&self, visit: VisitId, id: ItemId, wish: PromiseWish) {
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let item = self.ground.arrangement.item(id);
        if let Some(item) = item.filter(|item| Some(item.owner.id) == user) {
            let name = item.definition.name.clone();
            self.ledger
                .enter(Entry::PromiseAsked(visit, id, name, wish));
        }
    }

    /// Something else is on a statue from now on.
    pub(super) fn show_promise(&mut self, id: ItemId, engraving: &Engraving) {
        let state = engraving.state();
        let item = self.ground.arrangement.item(id);
        if item.is_some_and(|item| is_statue(item) && *item.state != *state) {
            self.adorn_with(id, state);
        }
    }

    /// Has the statues show it whose promises are broken by now.
    pub(super) fn break_promises(&mut self) {
        let now = now();
        let statues = self.ground.arrangement.floor_items();
        let statues = statues.filter(|item| is_statue(&item.item));
        let broken = statues.filter_map(|item| {
            let was = Engraving::read(&item.item.state);
            let is = was.clone().at(now);
            (is != was).then_some((item.item.id, is))
        });
        for (id, engraving) in broken.collect::<Vec<_>>() {
            self.show_promise(id, &engraving);
        }
    }
}
