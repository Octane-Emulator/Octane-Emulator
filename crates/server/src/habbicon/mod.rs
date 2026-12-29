//! Habbicons: small pictures that people collect, hold up over their heads, and send to each other.
//!
//! Each is in a collection. Whoever has all of one can claim the one that is the reward for it. What somebody has is never
//! kept in the hotel: it is read whenever it is asked for, and all that is decided about it is decided here.

pub mod packet;
pub mod records;
pub(crate) mod table;

use std::collections::BTreeSet;

use crate::purse::{Booked, Booking, Currency, Name};

/// The highest number of one that a client may hold up.
pub const HIGHEST: i32 = 1_000_000;
/// How the client's list of what is new numbers these.
pub const CATEGORY: i32 = 8;
/// How many can be said to have been seen at once.
pub const MOST_SEEN: i32 = 1000;

/// How somebody stands with one, as the client numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(i32)]
pub enum Standing {
    /// They do not have it, and can buy it.
    Missing = 0,
    /// It is theirs once they ask for it.
    Claimable = 1,
    /// They have it.
    Owned = 2,
    /// They have it, and it is one of those they like.
    Favourite = 3,
    /// It is not to be had.
    Unavailable = 4,
    /// It is for whoever has the rest of its collection.
    Reward = 5,
}

impl Standing {
    /// What the database says somebody has of one.
    #[must_use]
    pub const fn kept(number: i32) -> Self {
        match number {
            1 => Self::Claimable,
            3 => Self::Favourite,
            _ => Self::Owned,
        }
    }

    /// Whether they can use it.
    #[must_use]
    pub const fn is_owned(self) -> bool {
        matches!(self, Self::Owned | Self::Favourite)
    }

    /// Whether it counts for its collection.
    #[must_use]
    pub const fn is_collected(self) -> bool {
        matches!(self, Self::Claimable | Self::Owned | Self::Favourite)
    }
}

/// What something costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Price {
    /// In credits.
    pub credits: i32,
    /// Of another currency.
    pub points: i32,
    /// Which that is.
    pub currency: i32,
}

impl Price {
    /// Whether it costs nothing.
    #[must_use]
    pub const fn is_nothing(&self) -> bool {
        self.credits <= 0 && self.points <= 0
    }

    /// What is written in the books when somebody pays it, all of it under this name.
    #[must_use]
    pub fn bookings(&self, user: i32, name: &str) -> Vec<Booking> {
        [
            (Currency::CREDITS, self.credits),
            (Currency::new(self.currency), self.points),
        ]
        .into_iter()
        .filter(|(_, amount)| *amount > 0)
        .map(|(currency, amount)| Booking {
            name: Name::Only(format!("{name}:{}", currency.get())),
            what: "habbicon_purchase",
            note: name.to_owned(),
            ..Booking::grant(user, currency, amount.saturating_neg(), "habbicon.purchase")
        })
        .collect()
    }
}

/// One of them, as somebody sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// The collection it is in.
    pub collection: i32,
    /// How they stand with it.
    pub standing: Standing,
    /// What it costs.
    pub price: Price,
}

/// What is known of one before it is known what somebody can do with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// What does not change.
    pub icon: Icon,
    /// What they have of it, if they have anything.
    pub kept: Option<Standing>,
    /// Whether everybody has it.
    pub is_everybodys: bool,
    /// Whether it is to be had at all.
    pub is_available: bool,
    /// Whether they have not seen yet that they have it.
    pub is_unseen: bool,
}

impl Found {
    const fn standing(&self, is_reward: bool) -> Standing {
        match self.kept {
            Some(kept) => kept,
            None if self.is_everybodys => Standing::Owned,
            None if is_reward => Standing::Reward,
            None if !self.is_available => Standing::Unavailable,
            None if self.icon.price.credits == 0 && self.icon.price.points == 0 => {
                Standing::Claimable
            }
            None => Standing::Missing,
        }
    }
}

/// A collection, as somebody sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// The one that is the reward for it, or 0.
    pub reward: i32,
    /// What all that is missing of it costs together.
    pub price: Price,
    /// Whether they have all of it.
    pub is_complete: bool,
    /// How they stand with the reward.
    pub reward_standing: Standing,
    /// What is in it, without the reward.
    pub icons: Vec<Icon>,
}

/// All of them, as somebody sees them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Album {
    /// The collections.
    pub collections: Vec<Collection>,
    /// Each one, in the order the database has them.
    pub icons: Vec<Icon>,
    /// Those they used last, the latest first.
    pub recent: Vec<i32>,
    /// Those they have not seen yet.
    pub unseen: Vec<i32>,
}

/// Why somebody does not get what they want, as the client numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Refusal {
    /// It cannot be done.
    Impossible = 1,
    /// They do not have the credits.
    TooFewCredits = 2,
    /// They do not have enough of another currency.
    TooFewPoints = 3,
    /// They have it, or do not have what they would need to have.
    Already = 4,
    /// Something went wrong.
    Failed = 5,
}

/// What somebody wants to do with one, or with a collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    /// Buy it.
    Buy,
    /// Buy all that is missing of the collection.
    BuyCollection,
    /// Have what is theirs for the asking.
    Claim,
    /// Say that they like it.
    Like,
    /// Say that they do not any more.
    Unlike,
}

impl Deed {
    /// Whether the client waits to hear that they have got something.
    #[must_use]
    pub const fn is_getting(self) -> bool {
        matches!(self, Self::Buy | Self::BuyCollection | Self::Claim)
    }

    const fn costs(self) -> bool {
        matches!(self, Self::Buy | Self::BuyCollection)
    }

    /// Whether somebody whose account is locked may not do it.
    #[must_use]
    pub const fn is_locked_away(self) -> bool {
        self.costs()
    }
}

/// What is to be done for somebody to have what they want.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// What they pay.
    pub price: Price,
    /// Which ones change, and to what.
    pub icons: Vec<i32>,
    /// How they stand with those from then on.
    pub standing: Standing,
    /// Whether these are new to them.
    pub are_new: bool,
}

impl Plan {
    fn give(price: Price, icons: Vec<i32>) -> Self {
        Self {
            price,
            icons,
            standing: Standing::Owned,
            are_new: true,
        }
    }
}

/// Something that has changed about what somebody has.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Change {
    /// All of it now.
    pub album: Album,
    /// What is otherwise than before.
    pub changed: Vec<(i32, Standing)>,
    /// What they have paid.
    pub paid: Vec<(Currency, i32, Booked)>,
}

impl Album {
    /// Puts together what somebody sees.
    #[must_use]
    pub fn assemble(
        found: Vec<Found>,
        mut collections: Vec<Collection>,
        mut recent: Vec<i32>,
    ) -> Self {
        let unseen = found.iter().filter(|found| found.is_unseen);
        let unseen = unseen.map(|found| found.icon.id).collect();
        let rewards = collections.iter().map(|one| (one.id, one.reward));
        let rewards: BTreeSet<(i32, i32)> = rewards.collect();
        let icons = found.into_iter().map(|found| {
            let is_reward = rewards.contains(&(found.icon.collection, found.icon.id));
            Icon {
                standing: found.standing(is_reward),
                ..found.icon
            }
        });
        let mut icons: Vec<Icon> = icons.collect();
        for collection in &mut collections {
            let (id, reward) = (collection.id, collection.reward);
            let members = icons
                .iter()
                .filter(|icon| icon.collection == id && icon.id != reward);
            collection.icons = members.cloned().collect();
            collection.is_complete = !collection.icons.is_empty()
                && collection
                    .icons
                    .iter()
                    .all(|icon| icon.standing.is_collected());
            let reward = icons.iter_mut().find(|icon| icon.id == reward);
            collection.reward_standing = reward.map_or(Standing::Unavailable, |reward| {
                if collection.is_complete
                    && reward.collection == id
                    && reward.standing == Standing::Reward
                {
                    reward.standing = Standing::Claimable;
                }
                reward.standing
            });
        }
        let known: BTreeSet<i32> = icons.iter().map(|icon| icon.id).collect();
        recent.retain(|id| known.contains(id));
        Self {
            collections,
            icons,
            recent,
            unseen,
        }
    }

    /// The one with this number.
    #[must_use]
    pub fn icon(&self, id: i32) -> Option<&Icon> {
        self.icons.iter().find(|icon| icon.id == id)
    }

    /// How somebody comes to have what they want.
    ///
    /// # Errors
    ///
    /// [`Refusal`] when they do not.
    pub fn plan(&self, deed: Deed, id: i32) -> Result<Plan, Refusal> {
        if deed == Deed::BuyCollection {
            return self.whole(id);
        }
        let icon = self.icon(id).ok_or(Refusal::Impossible)?;
        let standing = icon.standing;
        match deed {
            Deed::Buy if standing.is_collected() => Err(Refusal::Already),
            Deed::Buy if standing != Standing::Missing || icon.price.is_nothing() => {
                Err(Refusal::Impossible)
            }
            Deed::Buy | Deed::BuyCollection => Ok(Plan::give(icon.price, vec![id])),
            Deed::Claim if standing == Standing::Claimable => {
                Ok(Plan::give(Price::default(), vec![id]))
            }
            Deed::Like | Deed::Unlike if standing.is_owned() => Ok(Plan {
                price: Price::default(),
                icons: vec![id],
                standing: if deed == Deed::Like {
                    Standing::Favourite
                } else {
                    Standing::Owned
                },
                are_new: false,
            }),
            Deed::Claim | Deed::Like | Deed::Unlike => Err(Refusal::Already),
        }
    }

    fn whole(&self, id: i32) -> Result<Plan, Refusal> {
        let collection = self.collections.iter().find(|one| one.id == id);
        let collection = collection.ok_or(Refusal::Impossible)?;
        let missing: Vec<&Icon> = collection
            .icons
            .iter()
            .filter(|icon| !icon.standing.is_collected())
            .collect();
        if missing.is_empty() {
            return Err(Refusal::Already);
        }
        let can_be_had = |icon: &&Icon| icon.standing == Standing::Missing;
        if collection.price.is_nothing() || !missing.iter().all(can_be_had) {
            return Err(Refusal::Impossible);
        }
        let missing = missing.into_iter().map(|icon| icon.id).collect();
        Ok(Plan::give(collection.price, missing))
    }

    /// How somebody is given one that they have won, or, if it `is_sold`, that they have bought in the shop.
    ///
    /// # Errors
    ///
    /// [`Refusal`] when they do not get it.
    pub fn gift(&self, id: i32, is_sold: bool) -> Result<Plan, Refusal> {
        let icon = self.icon(id).ok_or(Refusal::Impossible)?;
        if icon.standing.is_collected() {
            return Err(Refusal::Already);
        }
        if is_sold && icon.standing != Standing::Missing {
            return Err(Refusal::Impossible);
        }
        Ok(Plan::give(Price::default(), vec![id]))
    }

    /// What is otherwise than it was.
    #[must_use]
    pub fn since(&self, before: &Self) -> Vec<(i32, Standing)> {
        let old = |id| before.icon(id).map(|icon| icon.standing);
        self.icons
            .iter()
            .filter(|icon| old(icon.id) != Some(icon.standing))
            .map(|icon| (icon.id, icon.standing))
            .collect()
    }

    /// The rewards somebody can claim now and could not before.
    #[must_use]
    pub fn newly_earned(&self, before: &Self) -> Vec<i32> {
        let was_out_of_reach = |id| {
            let icon = before.icon(id);
            icon.is_some_and(|icon| icon.standing == Standing::Reward)
        };
        self.since(before)
            .into_iter()
            .filter(|&(id, standing)| standing == Standing::Claimable && was_out_of_reach(id))
            .map(|(id, _)| id)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Album, Collection, Deed, Found, Icon, Name, Price, Refusal, Standing};

    const PRICE: Price = Price {
        credits: 5,
        points: 0,
        currency: 0,
    };

    fn found(id: i32, kept: Option<Standing>) -> Found {
        Found {
            icon: Icon {
                id,
                name: format!("icon-{id}"),
                collection: 1,
                standing: Standing::Missing,
                price: PRICE,
            },
            kept,
            is_everybodys: false,
            is_available: true,
            is_unseen: false,
        }
    }

    /// Three of a collection, the last of which is for those who have the others.
    fn album(kept: [Option<Standing>; 3]) -> Album {
        let of = |(id, kept)| found(id, kept);
        let collection = Collection {
            id: 1,
            name: "one".to_owned(),
            reward: 3,
            price: PRICE,
            is_complete: false,
            reward_standing: Standing::Unavailable,
            icons: Vec::new(),
        };
        Album::assemble(
            [1, 2, 3].into_iter().zip(kept).map(of).collect(),
            vec![collection],
            vec![2, 9],
        )
    }

    #[test]
    fn whoever_has_all_of_a_collection_can_claim_what_there_is_for_it() {
        let standings = |kept| {
            let album = album(kept);
            let set = album.collections.first();
            let of_set = set.map(|set| (set.is_complete, set.reward_standing));
            let of_itself = album.icon(3).map(|reward| reward.standing);
            assert_eq!(of_set.map(|(_, standing)| standing), of_itself);
            of_set
        };
        let owned = Some(Standing::Owned);
        assert_eq!(
            standings([owned, None, None]),
            Some((false, Standing::Reward))
        );
        assert_eq!(
            standings([owned, owned, None]),
            Some((true, Standing::Claimable))
        );
        let claimable = Some(Standing::Claimable);
        assert_eq!(
            standings([owned, claimable, owned]),
            Some((true, Standing::Owned))
        );
    }

    #[test]
    fn a_habbicon_nobody_has_written_anything_of_is_how_the_hotel_has_it() {
        let standing = |change: fn(&mut Found)| {
            let mut one = found(7, None);
            change(&mut one);
            let album = Album::assemble(vec![one], Vec::new(), Vec::new());
            album.icon(7).map(|one| one.standing)
        };
        assert_eq!(standing(|_| ()), Some(Standing::Missing));
        assert_eq!(
            standing(|one| one.is_available = false),
            Some(Standing::Unavailable)
        );
        assert_eq!(
            standing(|one| one.icon.price = Price::default()),
            Some(Standing::Claimable)
        );
        let everybodys = |one: &mut Found| {
            (one.is_everybodys, one.is_available) = (true, false);
        };
        assert_eq!(standing(everybodys), Some(Standing::Owned));
    }

    #[test]
    fn nothing_is_had_twice_and_nothing_that_is_not_there() {
        let half = album([Some(Standing::Owned), None, None]);
        let why = |deed, id| half.plan(deed, id).err();
        assert_eq!(why(Deed::Buy, 1), Some(Refusal::Already));
        assert_eq!(why(Deed::Buy, 3), Some(Refusal::Impossible));
        assert_eq!(why(Deed::Buy, 9), Some(Refusal::Impossible));
        assert_eq!(why(Deed::BuyCollection, 9), Some(Refusal::Impossible));
        assert_eq!(why(Deed::Claim, 3), Some(Refusal::Already));
        assert_eq!(why(Deed::Like, 2), Some(Refusal::Already));
        assert_eq!(half.recent, [2]);
        let all = album([Some(Standing::Owned), Some(Standing::Favourite), None]);
        assert_eq!(all.plan(Deed::BuyCollection, 1), Err(Refusal::Already));
        assert!(all.plan(Deed::Claim, 3).is_ok());
    }

    #[test]
    fn the_shop_sells_what_is_missing_and_a_prize_may_be_any_they_do_not_have() {
        let half = album([Some(Standing::Owned), None, None]);
        let why = |id, is_sold| half.gift(id, is_sold).err();
        assert_eq!(
            [1, 2, 3, 9].map(|id| why(id, true)),
            [
                Some(Refusal::Already),
                None,
                Some(Refusal::Impossible),
                Some(Refusal::Impossible),
            ]
        );
        assert_eq!(
            [1, 2, 3, 9].map(|id| why(id, false)),
            [
                Some(Refusal::Already),
                None,
                None,
                Some(Refusal::Impossible),
            ]
        );
    }

    #[test]
    fn a_collection_is_bought_for_its_own_price_and_only_what_is_missing() {
        let half = album([Some(Standing::Favourite), None, None]);
        let plan = half.plan(Deed::BuyCollection, 1).ok();
        let bought = plan.map(|plan| (plan.price, plan.icons, plan.standing, plan.are_new));
        assert_eq!(bought, Some((PRICE, vec![2], Standing::Owned, true)));
        let paid = PRICE.bookings(7, "it");
        let paid: Vec<_> = paid.iter().map(|part| (&part.name, part.amount)).collect();
        assert_eq!(paid, [(&Name::Only("it:-1".to_owned()), -5)]);
    }
}
