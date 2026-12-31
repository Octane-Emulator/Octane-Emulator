//! What somebody has to give, and whether they do.

use super::{Clause, Good, MOST_CLAUSES, MOST_COINS, MOST_PIECES, MOST_PRICES, Wares};
use crate::furniture::chest::{Sort, Term};

/// What people give and get, as it was when they began to deal. What becomes of the contract meanwhile does not matter.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bargain {
    /// What they give: any of these will do.
    pub prices: Vec<Vec<Term>>,
    /// What they get.
    pub returns: Vec<Term>,
}

/// Something that somebody gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// Whether it hangs on walls.
    pub is_wall: bool,
    /// The number of the article.
    pub article: i32,
    /// Which poster it is, if it is one.
    pub poster: String,
    /// How many coins it is worth. If it is worth any it counts as those, and not as furniture.
    pub coins: i32,
}

/// How often somebody can have a bargain at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Repeats {
    /// Once.
    #[default]
    Once,
    /// So many times, and no less.
    Fixed,
    /// As often as they give enough for it.
    Any,
}

/// The same with a number: how many times, or how many at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Times {
    repeats: Repeats,
    number: i32,
}

/// How many times somebody can have something at once at most.
const MOST_TIMES: i32 = 500;

impl Repeats {
    /// The one with this number.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            1 => Self::Fixed,
            2 => Self::Any,
            _ => Self::Once,
        }
    }

    /// Its number.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Once => 0,
            Self::Fixed => 1,
            Self::Any => 2,
        }
    }
}

impl Default for Times {
    fn default() -> Self {
        Self::new(Repeats::Once, 1)
    }
}

impl Times {
    /// So many times.
    #[must_use]
    pub fn new(repeats: Repeats, number: i32) -> Self {
        let number = match repeats {
            Repeats::Once => 1,
            Repeats::Fixed | Repeats::Any => Self::number_of(number),
        };
        Self { repeats, number }
    }

    /// The nearest number of times there can be.
    #[must_use]
    pub fn number_of(number: i32) -> i32 {
        number.clamp(1, MOST_TIMES)
    }

    /// Whether it is just once, so many times, or as often as somebody likes.
    #[must_use]
    pub const fn repeats(self) -> Repeats {
        self.repeats
    }

    /// How many times at most.
    #[must_use]
    pub const fn most(self) -> i32 {
        self.number
    }

    /// How many times it is for whoever gets something and gives nothing.
    #[must_use]
    pub const fn for_nothing(self) -> i32 {
        match self.repeats {
            Repeats::Fixed => self.number,
            Repeats::Once | Repeats::Any => 1,
        }
    }
}

impl Bargain {
    /// What contracts say comes to this. There is an end to how much one can ask for.
    #[must_use]
    pub fn of(prices: &[Vec<Clause>], returns: &[Clause], wares: &Wares) -> Self {
        let side = |clauses: &[Clause]| -> Vec<Term> {
            let clauses = clauses.iter().filter(|clause| clause.amount > 0);
            let terms = clauses.take(MOST_CLAUSES).map(|clause| match &clause.what {
                Good::Money(_) => Term::Coins(clause.amount.min(MOST_COINS)),
                Good::Furniture {
                    is_wall,
                    article,
                    poster,
                } => {
                    let sort = Sort {
                        is_wall: *is_wall,
                        article: *article,
                        sprite: wares.sprite(*article),
                        poster: poster.clone(),
                    };
                    Term::Furniture(sort, clause.amount.min(MOST_PIECES))
                }
            });
            terms.collect()
        };
        let prices = prices.iter().take(MOST_PRICES).map(|price| side(price));
        let mut prices: Vec<Vec<Term>> = prices.collect();
        // Nobody can choose to give nothing where there is something to give.
        prices.retain(|price| !price.is_empty());
        Self {
            prices,
            returns: side(returns),
        }
    }

    /// Whether nobody has to give anything.
    #[must_use]
    pub const fn is_free(&self) -> bool {
        self.prices.is_empty()
    }

    /// So many of it at once.
    #[must_use]
    pub fn times(&self, times: i32) -> Self {
        let times = times.max(1);
        let all = |terms: &[Term]| -> Vec<Term> {
            let terms = terms.iter().map(|term| match term {
                Term::Coins(amount) => Term::Coins(amount.saturating_mul(times)),
                Term::Furniture(sort, amount) => {
                    Term::Furniture(sort.clone(), amount.saturating_mul(times))
                }
            });
            terms.collect()
        };
        Self {
            prices: self.prices.iter().map(|price| all(price)).collect(),
            returns: all(&self.returns),
        }
    }

    /// How many times what is offered is exactly the price of it, up to so many times: the fewest there are, or zero.
    #[must_use]
    pub fn exactly(&self, most: i32, offered: &[Offered]) -> i32 {
        let is_so = |times: &i32| {
            let many = self.times(*times);
            let mut tally = Tally::of(&many);
            for one in offered {
                tally.add(one);
            }
            tally.is_exact()
        };
        // The coins and the pieces that are asked for say how often it can be, so that is all there is to look at.
        let coins = coins(offered.iter().map(|one| one.coins));
        let pieces = offered.iter().filter(|one| one.coins <= 0).count();
        let pieces = i64::try_from(pieces).unwrap_or(i64::MAX);
        let mut fitting: Vec<i32> = self
            .prices
            .iter()
            .filter_map(|price| {
                let asked = (coins_in(price), pieces_in(price));
                let (held, once) = if asked.0 > 0 {
                    (coins, asked.0)
                } else {
                    (pieces, asked.1)
                };
                let times = held.checked_div(once)?;
                i32::try_from(times).ok()
            })
            .filter(|times| (1..=most).contains(times))
            .collect();
        fitting.sort_unstable();
        fitting.into_iter().find(is_so).unwrap_or_default()
    }

    /// How many times there is enough for it among what is offered, up to so many times, whatever else there is.
    #[must_use]
    pub fn covered(&self, most: i32, offered: &[Offered]) -> i32 {
        let coins = coins(offered.iter().map(|one| one.coins));
        let is_enough = |times: i32| {
            self.prices.iter().any(|price| {
                if coins_in(price).saturating_mul(times.into()) > coins {
                    return false;
                }
                let mut left: Vec<&Offered> = offered.iter().collect();
                let furniture = price.iter().filter_map(|term| match term {
                    Term::Furniture(sort, amount) => Some((sort, amount)),
                    Term::Coins(_) => None,
                });
                let mut furniture: Vec<(&Sort, &i32)> = furniture.collect();
                // Any poster would do for one of them, and take the one that another has to be.
                furniture.sort_by_key(|(sort, _)| sort.poster.is_empty());
                furniture.into_iter().all(|(sort, amount)| {
                    let mut wanted = amount.saturating_mul(times);
                    left.retain(|one| {
                        let is_taken = wanted > 0 && one.is_like(sort);
                        wanted = wanted.saturating_sub(is_taken.into());
                        !is_taken
                    });
                    wanted <= 0
                })
            })
        };
        // If there is enough for so many times, there is for fewer.
        let (mut least, mut most) = (0, most.max(0));
        while least < most {
            let middle = least.saturating_add(most.saturating_sub(least).saturating_add(1) >> 1);
            if is_enough(middle) {
                least = middle;
            } else {
                most = middle.saturating_sub(1);
            }
        }
        least
    }
}

impl Offered {
    fn is_like(&self, sort: &Sort) -> bool {
        (self.is_wall, self.article) == (sort.is_wall, sort.article)
            && (!sort.is_wall || sort.poster.is_empty() || self.poster == sort.poster)
    }
}

/// What has been offered for a bargain so far, counted as it comes.
///
/// Whatever is offered has to be asked for: nobody can give more than one of the prices says.
#[derive(Debug, Clone)]
pub struct Tally<'a> {
    prices: Vec<Counted<'a>>,
    coins: i64,
}

/// How much of one price is there.
#[derive(Debug, Clone)]
struct Counted<'a> {
    /// The coins it asks for.
    coins: i64,
    /// What it asks for besides those, and how much of that is missing. Which posters it has to be comes before any poster.
    missing: Vec<(&'a Sort, i32)>,
    /// Whether something was offered that it does not ask for.
    is_out: bool,
}

impl Counted<'_> {
    /// The first of what is missing that this would do for.
    fn place(&self, one: &Offered) -> Option<usize> {
        self.missing
            .iter()
            .position(|(sort, amount)| *amount > 0 && one.is_like(sort))
    }
}

impl<'a> Tally<'a> {
    /// Nothing has been offered yet for this.
    #[must_use]
    pub fn of(bargain: &'a Bargain) -> Self {
        let prices = bargain.prices.iter().map(|price| {
            let missing = price.iter().filter_map(|term| match term {
                Term::Furniture(sort, amount) => Some((sort, *amount)),
                Term::Coins(_) => None,
            });
            let mut missing: Vec<(&Sort, i32)> = missing.collect();
            missing.sort_by_key(|(sort, _)| sort.poster.is_empty());
            Counted {
                coins: coins_in(price),
                missing,
                is_out: false,
            }
        });
        Self {
            prices: prices.collect(),
            coins: 0,
        }
    }

    /// Whether this can be offered as well.
    #[must_use]
    pub fn takes(&self, one: &Offered) -> bool {
        let coins = self.coins.saturating_add(one.coins.max(0).into());
        self.prices.iter().any(|price| {
            let has_place = one.coins > 0 || price.place(one).is_some();
            !price.is_out && has_place && coins <= price.coins
        })
    }

    /// Something is offered.
    pub fn add(&mut self, one: &Offered) {
        if one.coins > 0 {
            self.coins = self.coins.saturating_add(one.coins.into());
            return;
        }
        for price in &mut self.prices {
            let place = price.place(one);
            match place.and_then(|place| price.missing.get_mut(place)) {
                Some((_, missing)) => *missing = missing.saturating_sub(1),
                None => price.is_out = true,
            }
        }
    }

    /// Whether it is exactly one of the prices.
    #[must_use]
    pub fn is_exact(&self) -> bool {
        self.prices.iter().any(|price| {
            let is_all = price.missing.iter().all(|(_, missing)| *missing <= 0);
            !price.is_out && is_all && self.coins == price.coins
        })
    }
}

fn coins(coins: impl Iterator<Item = i32>) -> i64 {
    coins.map(|coins| i64::from(coins.max(0))).sum()
}

fn coins_in(price: &[Term]) -> i64 {
    coins(price.iter().map(|term| match term {
        Term::Coins(amount) => *amount,
        Term::Furniture(..) => 0,
    }))
}

fn pieces_in(price: &[Term]) -> i64 {
    coins(price.iter().map(|term| match term {
        Term::Furniture(_, amount) => *amount,
        Term::Coins(_) => 0,
    }))
}

#[cfg(test)]
mod tests {
    use super::{Bargain, Offered, Repeats, Tally, Times};
    use crate::furniture::chest::{Sort, Term};

    fn sort(article: i32, poster: &str) -> Sort {
        Sort {
            is_wall: !poster.is_empty() || article == 50,
            article,
            sprite: article,
            poster: poster.to_owned(),
        }
    }

    fn piece(article: i32, poster: &str) -> Offered {
        Offered {
            is_wall: article == 50,
            article,
            poster: poster.to_owned(),
            coins: 0,
        }
    }

    fn worth(coins: i32) -> Offered {
        Offered {
            coins,
            ..piece(9, "")
        }
    }

    /// Five coins and two chairs, or a certain poster and any other.
    fn bargain() -> Bargain {
        Bargain {
            prices: vec![
                vec![Term::Coins(5), Term::Furniture(sort(1, ""), 2)],
                vec![
                    Term::Furniture(sort(50, ""), 1),
                    Term::Furniture(sort(50, "7"), 1),
                ],
            ],
            returns: vec![Term::Coins(3)],
        }
    }

    #[test]
    fn nobody_gives_more_or_less_than_they_are_asked_for() {
        let bargain = bargain();
        let mut tally = Tally::of(&bargain);
        assert!(tally.takes(&worth(5)) && !tally.takes(&worth(6)));
        assert!(!tally.takes(&piece(2, "")));
        tally.add(&piece(1, ""));
        assert!(!tally.takes(&piece(50, "7")), "it is the other price now");
        tally.add(&piece(1, ""));
        assert!(!tally.takes(&piece(1, "")) && !tally.is_exact());
        tally.add(&worth(5));
        assert!(tally.is_exact());
    }

    #[test]
    fn a_poster_that_is_asked_for_does_not_go_for_any() {
        let offered = [piece(50, "7"), piece(50, "8")];
        assert_eq!(bargain().exactly(1, &offered), 1);
        let offered = [piece(50, "8"), piece(50, "9")];
        assert_eq!(bargain().exactly(1, &offered), 0);
    }

    #[test]
    fn it_is_counted_how_often_there_is_enough() {
        let mut offered = vec![worth(10), worth(5)];
        offered.extend(vec![piece(1, ""); 6]);
        let bargain = bargain();
        assert_eq!(bargain.exactly(500, &offered), 3);
        assert_eq!(bargain.exactly(2, &offered), 0);
        assert_eq!(bargain.covered(500, &offered), 3);
        offered.push(piece(2, ""));
        assert_eq!(bargain.exactly(500, &offered), 0);
        assert_eq!(bargain.covered(2, &offered), 2);
        assert_eq!(bargain.times(3).returns, [Term::Coins(9)]);
    }

    #[test]
    fn times_are_what_somebody_can_have_at_once() {
        assert_eq!(Times::new(Repeats::Once, 9).most(), 1);
        assert_eq!(Times::new(Repeats::Any, 900).most(), 500);
        assert_eq!(Times::new(Repeats::Any, 9).for_nothing(), 1);
        assert_eq!(Times::new(Repeats::Fixed, 9).for_nothing(), 9);
        assert_eq!([0, 1, 2, 3].map(|n| Repeats::of(n).number()), [0, 1, 2, 0]);
    }

    #[test]
    fn a_poster_that_has_to_be_that_one_is_not_used_up_as_any() {
        let price = vec![
            Term::Furniture(sort(50, ""), 1),
            Term::Furniture(sort(50, "5"), 1),
        ];
        let bargain = Bargain {
            prices: vec![price],
            returns: Vec::new(),
        };
        let poster = |poster: &str| Offered {
            is_wall: true,
            article: 50,
            poster: poster.to_owned(),
            coins: 0,
        };
        assert_eq!(bargain.covered(3, &[poster("5"), poster("7")]), 1);
        assert_eq!(bargain.exactly(3, &[poster("5"), poster("7")]), 1);
        assert_eq!(bargain.covered(3, &[poster("6"), poster("7")]), 0);
    }
}
