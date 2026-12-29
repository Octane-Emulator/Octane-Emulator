//! Habbicons: small pictures that people own, show over their heads and send to their friends.
//!
//! They come in collections. Whoever has all of one can claim another habbicon for that, its reward. What somebody can do
//! with each is its [`State`], which an [`Album`] works out from what the database has of it. What they want done is a
//! [`Deed`], and the album says what comes of it before anything is written down.

pub mod packet;
pub mod records;
pub(crate) mod table;

use crate::purse::{Booked, Booking, Currency, Name};

/// How many of the habbicons somebody has used last are kept in mind.
pub(crate) const MOST_RECENT: usize = 10;

/// How somebody stands with a habbicon, as the client numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum State {
    /// They do not have it, and may buy it.
    NotOwned = 0,
    /// It is theirs for the asking.
    Claimable = 1,
    /// They have it.
    Owned = 2,
    /// They have it and like it.
    Favourite = 3,
    /// Nobody can get it.
    Unavailable = 4,
    /// It is what there is for the rest of its collection.
    Reward = 5,
}

impl State {
    /// What is written down of somebody and a habbicon they have, or can claim.
    #[must_use]
    pub const fn kept(number: i32) -> Option<Self> {
        match number {
            1 => Some(Self::Claimable),
            2 => Some(Self::Owned),
            3 => Some(Self::Favourite),
            _ => None,
        }
    }

    /// The client's number for it.
    #[must_use]
    pub const fn get(self) -> i32 {
        self as i32
    }

    /// Whether they have it.
    #[must_use]
    pub const fn is_owned(self) -> bool {
        matches!(self, Self::Owned | Self::Favourite)
    }

    /// Whether it counts for the collection it is in, which it does as soon as they can claim it.
    #[must_use]
    pub const fn is_collected(self) -> bool {
        self.is_owned() || matches!(self, Self::Claimable)
    }
}

/// What something costs: credits, and something else.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Price {
    /// How many credits.
    pub credits: i32,
    /// How much of the other currency.
    pub points: i32,
    /// Which that is.
    pub currency: i32,
}

impl Price {
    /// Whether it costs nothing.
    #[must_use]
    pub const fn is_nothing(self) -> bool {
        self.credits <= 0 && self.points <= 0
    }

    /// What somebody pays, all in the books under this name.
    #[must_use]
    pub fn bookings(self, user: i32, name: &str) -> Vec<Booking> {
        let parts = [
            (Currency::CREDITS, self.credits),
            (Currency::new(self.currency), self.points),
        ];
        let parts = parts.into_iter().filter(|(_, amount)| *amount != 0);
        let part = |(currency, amount): (Currency, i32)| Booking {
            name: Name::Only(format!("{name}:{}", currency.get())),
            what: "habbicon_purchase",
            note: name.to_owned(),
            ..Booking::grant(user, currency, amount.saturating_neg(), "habbicon.purchase")
        };
        parts.map(part).collect()
    }
}

/// A habbicon as it is stored, with what is written down of somebody and it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoredHabbicon {
    /// Its number.
    pub id: i32,
    /// The collection it is in.
    pub collection: i32,
    /// What it is called.
    pub name: String,
    /// What it costs.
    pub price: Price,
    /// Whether anybody can get it.
    pub is_available: bool,
    /// Whether everybody has it.
    pub is_everybodys: bool,
    /// How they stand with it, and whether they have not looked at it since.
    pub had: Option<(State, bool)>,
}

/// A collection as it is stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoredCollection {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// The habbicon there is for the rest of it, or 0.
    pub reward: i32,
    /// What all that is missing of it costs together.
    pub price: Price,
}

/// A habbicon, as somebody stands with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Habbicon {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// The collection it is in.
    pub collection: i32,
    /// How they stand with it.
    pub state: State,
    /// What it costs.
    pub price: Price,
}

/// A collection, as somebody stands with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// Whether they have all of it.
    pub is_complete: bool,
    /// The habbicon there is for that, or 0.
    pub reward: i32,
    /// How they stand with that.
    pub reward_state: State,
    /// What all that is missing of it costs together.
    pub price: Price,
    /// What is in it, without the reward.
    pub members: Vec<Habbicon>,
}

/// All habbicons there are, as somebody stands with them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Album {
    /// The collections, by their numbers.
    pub collections: Vec<Collection>,
    /// Every habbicon, by its collection and then its own number.
    pub habbicons: Vec<Habbicon>,
    /// Those they have used last, the last one first.
    pub recent: Vec<i32>,
    /// Those they have not looked at since they got them.
    pub unseen: Vec<i32>,
}

/// Something somebody wants done about habbicons. The number is that of one, or of a collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    /// Buy one.
    Buy(i32),
    /// Buy all that is missing of a collection.
    BuyAll(i32),
    /// Have one that is there for the asking.
    Claim(i32),
    /// Like one better than others.
    Favour(i32),
    /// No longer do so.
    Unfavour(i32),
}

impl Deed {
    /// Whether whoever wants it waits for an answer from the shop.
    #[must_use]
    pub const fn is_answered(self) -> bool {
        matches!(self, Self::Buy(_) | Self::BuyAll(_) | Self::Claim(_))
    }

    /// Whether it costs something.
    #[must_use]
    pub const fn costs(self) -> bool {
        matches!(self, Self::Buy(_) | Self::BuyAll(_))
    }
}

/// Why nothing comes of it, as the client numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Refusal {
    /// There is no such habbicon, or it cannot be had like that.
    Impossible = 1,
    /// They do not have the credits.
    TooFewCredits = 2,
    /// They do not have enough of the other currency.
    TooFewPoints = 3,
    /// It is so already.
    Already = 4,
    /// Something went wrong.
    Failure = 5,
}

/// What has to be written down for a deed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// What is paid.
    pub price: Price,
    /// How they stand with these from now on, and whether that is new.
    pub kept: Vec<(i32, State, bool)>,
}

/// What has come of a deed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// How they stand with all of them now.
    pub album: Album,
    /// Those they stand otherwise with than before.
    pub changed: Vec<(i32, State)>,
    /// What they have paid of each currency, and what the books say of it.
    pub paid: Vec<(Currency, i32, Booked)>,
}

impl Album {
    /// Works out how somebody stands with all of these, which come in the order they are shown in.
    #[must_use]
    pub fn new(
        stored: Vec<StoredHabbicon>,
        collections: Vec<StoredCollection>,
        recent: Vec<i32>,
    ) -> Self {
        let mut unseen = Vec::new();
        let mut habbicons: Vec<Habbicon> = stored
            .into_iter()
            .map(|stored| {
                if stored.had.is_some_and(|(_, is_unseen)| is_unseen) {
                    unseen.push(stored.id);
                }
                let mut own = collections.iter().filter(|set| set.id == stored.collection);
                let is_reward = own.any(|set| set.reward == stored.id);
                Habbicon {
                    id: stored.id,
                    state: stored.state(is_reward),
                    name: stored.name,
                    collection: stored.collection,
                    price: stored.price,
                }
            })
            .collect();
        let shown = |set: StoredCollection| Self::look_through(set, &mut habbicons);
        let collections = collections.into_iter().map(shown).collect();
        let recent = recent.into_iter();
        let known = |id: &i32| habbicons.iter().any(|habbicon| habbicon.id == *id);
        Self {
            recent: recent.filter(known).collect(),
            collections,
            habbicons,
            unseen,
        }
    }

    /// Looks whether somebody has all of a collection, and can claim what there is for that.
    fn look_through(set: StoredCollection, habbicons: &mut [Habbicon]) -> Collection {
        let members: Vec<Habbicon> = habbicons
            .iter()
            .filter(|habbicon| habbicon.collection == set.id && habbicon.id != set.reward)
            .cloned()
            .collect();
        let is_complete =
            !members.is_empty() && members.iter().all(|member| member.state.is_collected());
        let mut all = habbicons.iter_mut();
        let reward = all.find(|habbicon| habbicon.id == set.reward);
        let reward_state = reward.map_or(State::Unavailable, |reward| {
            if is_complete && reward.collection == set.id && reward.state == State::Reward {
                reward.state = State::Claimable;
            }
            reward.state
        });
        Collection {
            id: set.id,
            name: set.name,
            is_complete,
            reward: set.reward,
            reward_state,
            price: set.price,
            members,
        }
    }

    /// The habbicon of this number.
    #[must_use]
    pub fn get(&self, id: i32) -> Option<&Habbicon> {
        self.habbicons.iter().find(|habbicon| habbicon.id == id)
    }

    /// What has to be written down for a deed of somebody's.
    ///
    /// # Errors
    ///
    /// Why nothing comes of it.
    pub fn plan(&self, deed: Deed) -> Result<Plan, Refusal> {
        let known = |id| self.get(id).ok_or(Refusal::Impossible);
        let only = |id, state, is_new| Plan {
            price: Price::default(),
            kept: vec![(id, state, is_new)],
        };
        match deed {
            Deed::Buy(id) => {
                let wanted = known(id)?;
                if wanted.state.is_collected() {
                    return Err(Refusal::Already);
                }
                if wanted.state != State::NotOwned || wanted.price.is_nothing() {
                    return Err(Refusal::Impossible);
                }
                Ok(Plan {
                    price: wanted.price,
                    ..only(id, State::Owned, true)
                })
            }
            Deed::BuyAll(id) => self.plan_all(id),
            Deed::Claim(id) => match known(id)?.state {
                State::Claimable => Ok(only(id, State::Owned, true)),
                _ => Err(Refusal::Already),
            },
            Deed::Favour(id) | Deed::Unfavour(id) => {
                if !known(id)?.state.is_owned() {
                    return Err(Refusal::Already);
                }
                let state = if matches!(deed, Deed::Favour(_)) {
                    State::Favourite
                } else {
                    State::Owned
                };
                Ok(only(id, state, false))
            }
        }
    }

    fn plan_all(&self, id: i32) -> Result<Plan, Refusal> {
        let mut collections = self.collections.iter();
        let set = collections
            .find(|set| set.id == id)
            .ok_or(Refusal::Impossible)?;
        let members = set.members.iter();
        let missing: Vec<&Habbicon> = members
            .filter(|member| !member.state.is_collected())
            .collect();
        if missing.is_empty() {
            return Err(Refusal::Already);
        }
        let are_sold = missing.iter().all(|one| one.state == State::NotOwned);
        if set.price.is_nothing() || !are_sold {
            return Err(Refusal::Impossible);
        }
        let kept = missing.into_iter().map(|one| (one.id, State::Owned, true));
        Ok(Plan {
            price: set.price,
            kept: kept.collect(),
        })
    }

    /// Those somebody stands otherwise with than they did before.
    #[must_use]
    pub fn changed_since(&self, before: &Self) -> Vec<(i32, State)> {
        let is_other = |now: &&Habbicon| {
            let then = before.get(now.id);
            then.is_some_and(|then| then.state != now.state)
        };
        let changed = self.habbicons.iter().filter(is_other);
        changed.map(|now| (now.id, now.state)).collect()
    }
}

impl StoredHabbicon {
    fn state(&self, is_reward: bool) -> State {
        if let Some((state, _)) = self.had {
            state
        } else if self.is_everybodys {
            State::Owned
        } else if is_reward {
            State::Reward
        } else if !self.is_available {
            State::Unavailable
        } else if self.price.credits == 0 && self.price.points == 0 {
            State::Claimable
        } else {
            State::NotOwned
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Album, Deed, Name, Plan, Price, Refusal, State, StoredCollection, StoredHabbicon};

    const PRICE: Price = Price {
        credits: 5,
        points: 0,
        currency: 0,
    };

    fn stored(id: i32, had: Option<State>) -> StoredHabbicon {
        StoredHabbicon {
            id,
            collection: 1,
            name: format!("icon-{id}"),
            price: PRICE,
            is_available: true,
            is_everybodys: false,
            had: had.map(|state| (state, false)),
        }
    }

    /// Three habbicons, the last of which is for those who have the others.
    fn album(had: [Option<State>; 3]) -> Album {
        let of = |(id, had)| stored(id, had);
        let collection = StoredCollection {
            id: 1,
            name: "one".to_owned(),
            reward: 3,
            price: PRICE,
        };
        Album::new(
            [1, 2, 3].into_iter().zip(had).map(of).collect(),
            vec![collection],
            vec![2, 9],
        )
    }

    #[test]
    fn whoever_has_all_of_a_collection_can_claim_what_there_is_for_it() {
        let states = |had| {
            let album = album(had);
            let set = album.collections.first();
            let of_set = set.map(|set| (set.is_complete, set.reward_state));
            let of_itself = album.get(3).map(|reward| reward.state);
            assert_eq!(of_set.map(|(_, state)| state), of_itself);
            of_set
        };
        let owned = Some(State::Owned);
        assert_eq!(states([owned, None, None]), Some((false, State::Reward)));
        assert_eq!(states([owned, owned, None]), Some((true, State::Claimable)));
        let claimable = Some(State::Claimable);
        assert_eq!(
            states([owned, claimable, owned]),
            Some((true, State::Owned))
        );
    }

    #[test]
    fn a_habbicon_nobody_has_written_anything_of_is_how_the_hotel_has_it() {
        let state = |change: fn(&mut StoredHabbicon)| {
            let mut one = stored(7, None);
            change(&mut one);
            let album = Album::new(vec![one], Vec::new(), Vec::new());
            album.get(7).map(|one| one.state)
        };
        assert_eq!(state(|_| ()), Some(State::NotOwned));
        assert_eq!(
            state(|one| one.is_available = false),
            Some(State::Unavailable)
        );
        assert_eq!(
            state(|one| one.price = Price::default()),
            Some(State::Claimable)
        );
        let everybodys = |one: &mut StoredHabbicon| {
            (one.is_everybodys, one.is_available) = (true, false);
        };
        assert_eq!(state(everybodys), Some(State::Owned));
    }

    #[test]
    fn nothing_is_had_twice_and_nothing_that_is_not_there() {
        let half = album([Some(State::Owned), None, None]);
        let why = |deed| half.plan(deed).err();
        assert_eq!(why(Deed::Buy(1)), Some(Refusal::Already));
        assert_eq!(why(Deed::Buy(3)), Some(Refusal::Impossible));
        assert_eq!(why(Deed::Buy(9)), Some(Refusal::Impossible));
        assert_eq!(why(Deed::BuyAll(9)), Some(Refusal::Impossible));
        assert_eq!(why(Deed::Claim(3)), Some(Refusal::Already));
        assert_eq!(why(Deed::Favour(2)), Some(Refusal::Already));
        assert_eq!(half.recent, [2]);
        let all = album([Some(State::Owned), Some(State::Favourite), None]);
        assert_eq!(all.plan(Deed::BuyAll(1)), Err(Refusal::Already));
        assert!(all.plan(Deed::Claim(3)).is_ok());
    }

    #[test]
    fn a_collection_is_bought_for_its_own_price_and_only_what_is_missing() {
        let half = album([Some(State::Favourite), None, None]);
        let Plan { price, kept } = half.plan(Deed::BuyAll(1)).unwrap_or_default();
        assert_eq!((price, kept), (PRICE, vec![(2, State::Owned, true)]));
        let paid = price.bookings(7, "it");
        let paid: Vec<_> = paid.iter().map(|part| (&part.name, part.amount)).collect();
        assert_eq!(paid, [(&Name::Only("it:-1".to_owned()), -5)]);
    }
}
