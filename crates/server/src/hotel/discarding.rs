//! Furniture that somebody does away with. There is no way back.

use polaris_game::furniture::rarity;
use polaris_game::{Item, ItemId};
use polaris_net::ConnectionId;

use super::Hotel;
use super::ledger::MOVABLES;
use crate::furniture::packet::out_of_date;
use crate::furniture::{Catalogue, Category};
use crate::recycler::packet::items_removed;

/// How many pieces go at once at most.
const MOST: i32 = 1000;

/// Whether this is a piece that no other can stand for.
const fn is_unique(item: &Item) -> bool {
    item.limited.is_some() || item.rented_for >= 0
}

/// Whether a chest goes with what is in it is not settled here, so it stays.
pub(super) const fn is_chest(category: Category) -> bool {
    matches!(category, Category::FurnitureChest | Category::MoneyChest)
}

/// Whether a client shows both of these in one pile.
fn is_like(one: &Item, other: &Item, category: Category) -> bool {
    let guild = |item: &Item| item.crest.as_ref().map_or(0, |crest| crest.guild);
    let rare = |item: &Item| rarity(&item.state).unwrap_or(0);
    one.definition.id == other.definition.id
        && match category {
            Category::Poster => one.state == other.state,
            Category::Group => guild(one) == guild(other),
            Category::Seed => rare(one) == rare(other),
            _ => true,
        }
}

/// What a piece is shown among.
pub(super) fn category_of(catalogue: &Catalogue, item: &Item) -> Category {
    let article = catalogue.article(item.definition.id);
    article.map_or(Category::Plain, |article| article.category)
}

impl Hotel {
    /// Does away with so many pieces like this one, if somebody has as many.
    pub(super) fn throw_away(&mut self, id: ConnectionId, item: ItemId, count: i32) {
        let Some(count) = usize::try_from(count)
            .ok()
            .filter(|_| (1..=MOST).contains(&count))
        else {
            return;
        };
        let Some(guest) = self.sessions.get_mut(&id).and_then(super::Session::guest) else {
            return;
        };
        let Some(chosen) = guest.furniture.get(item) else {
            return;
        };
        let category = category_of(&self.catalogue, chosen);
        if is_chest(category) || (is_unique(chosen) && count > 1) {
            return;
        }
        let others = guest.furniture.look().filter(|other| {
            other.id != chosen.id && !is_unique(other) && is_like(chosen, other, category)
        });
        let spare = count.saturating_sub(1);
        let mut gone = vec![(chosen.id, chosen.shown_id())];
        gone.extend(others.take(spare).map(|other| (other.id, other.shown_id())));
        if gone.len() != count {
            return;
        }
        let (gone, shown): (Vec<ItemId>, Vec<i32>) = gone.into_iter().unzip();
        for &item in &gone {
            guest.furniture.discard(item);
        }
        self.tell(id, items_removed(&shown));
        self.tell(id, out_of_date());
        self.desk
            .note(MOVABLES, "that furniture is gone", move |store| {
                store.delete_furniture(&gone)
            });
    }
}
