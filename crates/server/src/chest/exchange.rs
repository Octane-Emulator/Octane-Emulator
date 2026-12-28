//! What goes into which chests, and what comes out of them, when somebody deals by a contract.
//!
//! Nobody is turned away because a chest is full. What there is no room for goes through it to whoever the chest belongs to.

use std::sync::Arc;

use polaris_game::furniture::chest::{Chest, Keeps, Refusal};
use polaris_game::{ChestShare, ItemId};

use super::counter::Counter;

/// Something that is about to change hands. It is out of the chests already, and there is room for what goes in.
#[derive(Debug, Clone, PartialEq)]
pub struct Exchange {
    /// What goes into each chest.
    pub given: Vec<Given>,
    /// What comes out of them for whoever deals.
    pub got: Vec<ChestShare>,
}

/// What goes into one chest.
#[derive(Debug, Clone, PartialEq)]
pub struct Given {
    /// The chest.
    pub chest: Arc<Chest>,
    /// Whose it is, and what they are called.
    pub owner: (i32, Arc<str>),
    /// The furniture, if it is for that.
    pub items: Vec<ItemId>,
    /// The coins, if it is for those.
    pub coins: i32,
    /// How much of it its owner gets, as there is no room for it. That is the last of it.
    pub past: i32,
    /// How much of it there was no room for before anything came out, which is more than that if something did.
    pub over: i32,
}

impl Given {
    /// How much goes in.
    #[must_use]
    pub fn amount(&self) -> i32 {
        match self.chest.size.keeps {
            Keeps::Coins => self.coins,
            Keeps::Furniture => count(&self.items),
        }
    }

    /// How much stays in there.
    #[must_use]
    pub fn stays(&self) -> i32 {
        self.amount().saturating_sub(self.past)
    }

    fn last(&self, count: i32) -> &[ItemId] {
        let count = usize::try_from(count).unwrap_or(0);
        let first = self.items.len().saturating_sub(count);
        self.items.get(first..).unwrap_or_default()
    }

    /// The furniture that its owner gets.
    #[must_use]
    pub fn furniture_past(&self) -> &[ItemId] {
        self.last(self.past)
    }

    /// The furniture that there was no room for before anything came out.
    #[must_use]
    pub fn furniture_over(&self) -> &[ItemId] {
        self.last(self.over)
    }

    /// The coins that they get.
    #[must_use]
    pub fn coins_past(&self) -> i32 {
        match self.chest.size.keeps {
            Keeps::Coins => self.past,
            Keeps::Furniture => 0,
        }
    }
}

impl Exchange {
    /// What changes hands if whoever is at a counter means it. It is taken out of the chests here, and there is room kept in them
    /// for what goes in.
    ///
    /// # Errors
    ///
    /// Why nothing does. Then nothing has become of the chests.
    pub fn of(counter: &Counter) -> Result<Self, Refusal> {
        let chests = counter.usable();
        if chests.is_empty() {
            return Err(Refusal::Forbidden);
        }
        let furniture = counter.offers.iter().filter(|offer| offer.coins <= 0);
        let furniture = furniture.map(|offer| offer.item.id).collect();
        let mut given = spread(&chests, furniture, counter.coins()).ok_or(Refusal::Forbidden)?;
        // Somebody may have taken it out since they agreed.
        let got = counter.due().take_from(&chests);
        let got = got.ok_or(Refusal::FundsGone)?;
        for one in &mut given {
            let amount = one.amount();
            // There is more room in it now if something has come out.
            one.past = one.past.min(one.chest.past(amount));
            one.chest.expect(amount.saturating_sub(one.past));
        }
        Ok(Self { given, got })
    }

    /// Nothing comes of it: what was in the chests is in there again.
    pub fn undo(&self) {
        for given in &self.given {
            given.chest.expect(given.stays().saturating_neg());
        }
        for share in &self.got {
            share.put_back();
        }
    }
}

fn count<T>(of: &[T]) -> i32 {
    i32::try_from(of.len()).unwrap_or(i32::MAX)
}

/// What the owner of a chest is called.
fn owner_name(chest: &Chest) -> Arc<str> {
    chest.stands().map_or_else(|| "".into(), |spot| spot.name)
}

/// Shares out what somebody gives among chests, which are somebody's each: as much into each as there is room for, and what is
/// left over into the first. Coins all go into one, if there is one with room for them. `None` if there is no chest for it.
fn spread(chests: &[(Arc<Chest>, i32)], furniture: Vec<ItemId>, coins: i32) -> Option<Vec<Given>> {
    let those_for = |keeps| {
        let chests = chests
            .iter()
            .filter(move |(chest, _)| chest.size.keeps == keeps);
        let given = chests.map(|(chest, owner)| Given {
            chest: Arc::clone(chest),
            owner: (*owner, owner_name(chest)),
            items: Vec::new(),
            coins: 0,
            past: 0,
            over: 0,
        });
        given.collect::<Vec<Given>>()
    };
    let mut all = Vec::new();
    if !furniture.is_empty() {
        let mut given = those_for(Keeps::Furniture);
        let mut left = furniture.into_iter();
        for one in &mut given {
            let room = usize::try_from(one.chest.space()).unwrap_or(0);
            one.items = left.by_ref().take(room).collect();
        }
        let first = given.first_mut()?;
        let left: Vec<ItemId> = left.collect();
        first.past = count(&left);
        first.over = first.past;
        first.items.extend(left);
        all.extend(given);
    }
    if coins > 0 {
        let mut given = those_for(Keeps::Coins);
        let has_room = |one: &Given| one.chest.space() >= coins;
        let place = given.iter().position(has_room);
        if let Some(one) = place.and_then(|place| given.get_mut(place)) {
            one.coins = coins;
        } else {
            let mut left = coins;
            for one in &mut given {
                one.coins = one.chest.space().min(left);
                left = left.saturating_sub(one.coins);
            }
            let first = given.first_mut()?;
            first.past = left;
            first.over = left;
            first.coins = first.coins.saturating_add(left);
        }
        all.extend(given);
    }
    all.retain(|given| given.amount() > 0);
    Some(all)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::sync::Arc;
    use std::time::Instant;

    use polaris_game::furniture::chest::{Chest, Inside, Keeps, Seeds, Size, Spot};
    use polaris_game::furniture::wired::contract::{Layout, Proposal, Times};
    use polaris_game::{ItemId, VisitId};

    use super::{Exchange, Given, spread};
    use crate::chest::counter::{Counter, Offer};
    use crate::sample;

    fn chest(id: i32, keeps: Keeps, most: i32) -> (Arc<Chest>, i32) {
        let size = Size {
            keeps,
            is_starter: false,
        };
        let mut inside = Inside::default();
        inside.care.keeps_at_most = Some(most);
        let chest = Chest::new(ItemId::new(id), size, true, Seeds::default(), inside);
        (Arc::new(chest), 10 + id)
    }

    fn shares(given: &[Given]) -> Vec<(i32, i32, i32)> {
        let shares = given
            .iter()
            .map(|one| (one.chest.id.get(), one.amount(), one.past));
        shares.collect()
    }

    fn pieces(count: i32) -> Vec<ItemId> {
        (1..=count).map(ItemId::new).collect()
    }

    #[test]
    fn furniture_goes_wherever_there_is_room_and_the_rest_into_the_first() {
        let chests = [
            chest(1, Keeps::Furniture, 2),
            chest(2, Keeps::Coins, 50),
            chest(3, Keeps::Furniture, 1),
        ];
        assert_eq!(
            shares(&spread(&chests, pieces(3), 0).unwrap()),
            [(1, 2, 0), (3, 1, 0)]
        );
        let given = spread(&chests, pieces(5), 0).unwrap();
        assert_eq!(shares(&given), [(1, 4, 2), (3, 1, 0)]);
        let past = given.first().map(Given::furniture_past);
        assert_eq!(past, Some(&[ItemId::new(4), ItemId::new(5)][..]));
    }

    #[test]
    fn coins_go_into_one_chest_if_there_is_one_with_room() {
        let chests = [
            chest(1, Keeps::Coins, 10),
            chest(2, Keeps::Coins, 15),
            chest(3, Keeps::Coins, 40),
        ];
        assert_eq!(
            shares(&spread(&chests, Vec::new(), 40).unwrap()),
            [(3, 40, 0)]
        );
        assert_eq!(
            shares(&spread(&chests, Vec::new(), 60).unwrap()),
            [(1, 10, 0), (2, 15, 0), (3, 35, 0)]
        );
        let given = spread(&chests[..2], Vec::new(), 50).unwrap();
        assert_eq!(shares(&given), [(1, 35, 25), (2, 15, 0)]);
        assert_eq!(given.first().map(Given::coins_past), Some(25));
    }

    #[test]
    fn what_is_on_its_way_from_others_takes_up_room() {
        let (chest, _) = chest(1, Keeps::Furniture, 3);
        chest.inside_mut().care.answers_wired = true;
        chest.inside_mut().stands = Some(Spot {
            room: 1,
            owner: 8,
            name: "Zoe".into(),
        });
        chest.expect(2);
        let donation = Proposal {
            contract: ItemId::new(60),
            chests: vec![Arc::clone(&chest)],
            bargain: None,
            times: Times::default(),
            text: String::new(),
            layout: Layout::Generic,
            seconds: None,
        };
        let who = (7, "Ada".to_owned());
        let place = (1, VisitId::new(1));
        let mut counter = Counter::dealing(who, place, Box::new(donation), Instant::now());
        let article = sample::article(1);
        for id in [5, 6] {
            counter.put(Offer::new(sample::item(id, 7), &article, 0));
        }
        let exchange = Exchange::of(&counter).unwrap();
        assert_eq!(shares(&exchange.given), [(1, 2, 1)]);
        assert_eq!(chest.space(), 0);
        exchange.undo();
        assert_eq!(chest.space(), 1);
    }

    #[test]
    fn there_has_to_be_a_chest_for_whatever_it_is() {
        let coins = [chest(1, Keeps::Coins, 10)];
        assert_eq!(spread(&coins, pieces(1), 0), None);
        let furniture = [chest(1, Keeps::Furniture, 10)];
        assert_eq!(spread(&furniture, Vec::new(), 5), None);
        assert_eq!(spread(&furniture, Vec::new(), 0), Some(Vec::new()));
    }
}
