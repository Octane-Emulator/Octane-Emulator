//! Furniture that somebody does away with. There is no way back.

use octane_game::furniture::rarity;
use octane_game::{Command, Item, ItemId};
use octane_net::ConnectionId;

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

/// Whether there is nothing in a chest, and it has no name that somebody has given it.
fn is_plain_chest(item: &Item) -> bool {
    let chest = item.chest.as_ref();
    chest.is_some_and(|chest| chest.amount() == 0 && chest.inside().care.name.is_empty())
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
            Category::FurnitureChest | Category::MoneyChest => {
                is_plain_chest(one) && is_plain_chest(other)
            }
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
        let Some(chosen) = guest.furniture.at_hand(item) else {
            return;
        };
        let category = category_of(&self.catalogue, chosen);
        if is_unique(chosen) && count > 1 {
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
        let user = guest.account.id;
        let gone: Vec<Item> = gone
            .into_iter()
            .filter_map(|item| guest.furniture.discard(item))
            .collect();
        self.tell(id, items_removed(&shown));
        self.tell(id, out_of_date());
        self.do_away_with(user, gone);
    }

    /// Somebody takes something out of the room they are in. They are asked whether they mean it, unless they were.
    pub(super) fn pick_up(&self, id: ConnectionId, item: ItemId, is_meant: bool) {
        self.act(id, |visit| {
            if is_meant {
                Command::PickUp(visit, item)
            } else {
                Command::TryPickUp(visit, item)
            }
        });
    }

    /// Furniture that somebody had is gone for good. They have what was in chests among it, or if that cannot be given to
    /// them those chests. Discs in jukeboxes go back to whoever put them there.
    pub(super) fn do_away_with(&self, user: i32, gone: Vec<Item>) {
        let is_chest = |item: &Item| item.chest.is_some();
        let (chests, others): (Vec<_>, Vec<_>) = gone.into_iter().partition(is_chest);
        self.empty_jukeboxes(&others);
        if !others.is_empty() {
            let others: Vec<ItemId> = others.iter().map(|item| item.id).collect();
            self.desk
                .note(MOVABLES, "that furniture is gone", move |store| {
                    store.delete_furniture(&others)
                });
        }
        if !chests.is_empty() {
            self.take_from(user, chests);
        }
    }
}
