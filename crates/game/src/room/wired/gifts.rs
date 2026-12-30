//! What boxes give people, and what conditions ask of what they have.

use std::fmt;
use std::sync::Arc;

use super::event::Who;
use super::stack::Scene;
use crate::furniture::ItemId;
use crate::furniture::wired::{Boon, Deed, Effect, Fund, Gift, Raffle, Setup, Stock, Wealth};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::Client;

/// What the hotel does once it knows what there is to win.
type Told = Box<dyn FnOnce(Option<Raffle>) + Send>;

/// The hotel wants to know what there is to win in a box.
///
/// It always hears something: that there is no such box if the room is gone before it gets to this.
pub struct PrizeCall {
    item: ItemId,
    tell: Option<Told>,
}

impl PrizeCall {
    /// A question about this box. `tell` is given what is in it, or nothing if it is not here or has no prizes to give.
    pub fn new(item: ItemId, tell: impl FnOnce(Option<Raffle>) + Send + 'static) -> Self {
        Self {
            item,
            tell: Some(Box::new(tell)),
        }
    }

    fn answer(mut self, raffle: Option<Raffle>) {
        if let Some(tell) = self.tell.take() {
            tell(raffle);
        }
    }
}

impl Drop for PrizeCall {
    fn drop(&mut self) {
        if let Some(tell) = self.tell.take() {
            tell(None);
        }
    }
}

impl fmt::Debug for PrizeCall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PrizeCall")
            .field("item", &self.item)
            .finish_non_exhaustive()
    }
}

impl<C: Client> Room<C> {
    /// Says what there is to win in a box.
    pub(super) fn tell_of_prizes(&self, call: PrizeCall) {
        let placed = self.wired.boxes.get(&call.item);
        let raffle = placed.and_then(|placed| match &*placed.setup {
            Setup::Effect(Effect {
                deed: Deed::Raffle(raffle),
                ..
            }) => Some(Raffle::clone(raffle)),
            _ => None,
        });
        call.answer(raffle);
    }

    /// Has the hotel give people something, or take it from them.
    pub(super) fn grant(&mut self, scene: &Scene, gift: &Gift) {
        for visit in self.visitors_for(gift.users, scene) {
            let pocket = self.visitor(visit).map(|visitor| &visitor.pocket);
            if !pocket.is_some_and(|pocket| pocket.expect(&gift.what)) {
                continue;
            }
            if let Boon::Score(amount) = gift.what
                && let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit)
            {
                let score = &mut visitor.profile.achievement_score;
                *score = score.saturating_add(amount);
            }
            self.ledger.enter(Entry::Granted(visit, gift.what.clone()));
        }
    }

    /// Has the hotel see whether people win something.
    pub(super) fn draw_prizes(&self, scene: &Scene, id: ItemId, raffle: &Raffle) {
        for visit in self.visitors_for(raffle.users, scene) {
            let raffle = Box::new(raffle.clone());
            self.ledger.enter(Entry::Raffled(visit, id, raffle));
        }
    }

    /// Somebody has won something out of a box, which counts if there is only so much of it.
    pub(super) fn count_prize(&mut self, id: ItemId, raffle: &Raffle) {
        let Some(placed) = self.wired.boxes.get_mut(&id) else {
            return;
        };
        if let Setup::Effect(Effect {
            deed: Deed::Raffle(now),
            ..
        }) = Arc::make_mut(&mut placed.setup)
            && now.limit > 0
            && now.goes_on(raffle)
        {
            now.won = now.won.saturating_add(1);
            let setup = Setup::clone(&placed.setup);
            self.ledger.enter(Entry::Wired(id, Box::new(setup)));
        }
    }

    /// Whether somebody has something, or has it not where the opposite is wanted. Bots and pets are neither here nor there,
    /// and nor is what nobody knows yet.
    pub(super) fn is_wealthy(&self, who: Who, has: &Wealth, wants: bool) -> bool {
        let Who::Visitor(visit) = who else {
            return false;
        };
        let Some(pocket) = self.visitor(visit).map(|visitor| &visitor.pocket) else {
            return false;
        };
        let is_so = match has {
            Wealth::Badge { code, is_worn } => pocket.has_badge(code, *is_worn),
            Wealth::Fund {
                of, order, amount, ..
            } => {
                let much = match of {
                    Fund::Credits => pocket.credits(),
                    Fund::Duckets => pocket.duckets(),
                    Fund::Diamonds => pocket.diamonds(),
                    Fund::Things => match pocket.furniture() {
                        Some(things) => i32::try_from(things).unwrap_or(i32::MAX),
                        None => return false,
                    },
                };
                order.holds(much.into(), (*amount).into())
            }
        };
        is_so == wants
    }

    /// Whether whoever has set a stack off has furniture like some other.
    pub(super) fn is_stocked(&self, stock: &Stock, scene: &Scene, wants: bool) -> bool {
        let furniture = self.furniture_for(&stock.picks, scene).into_iter();
        let kinds = furniture.filter_map(|id| self.ground.arrangement.item(id));
        let kinds: Vec<i32> = kinds.map(|item| item.definition.id).collect();
        let Some(who) = scene.event.who.filter(|_| !kinds.is_empty()) else {
            return !wants;
        };
        let Who::Visitor(visit) = who else {
            return false;
        };
        let pocket = self.visitor(visit).map(|visitor| &visitor.pocket);
        pocket.is_some_and(|pocket| {
            let holds = |kind| pocket.holds(kind).unwrap_or_default();
            pocket.furniture().is_some() && stock.quantifier.holds(kinds, holds) == wants
        })
    }
}
