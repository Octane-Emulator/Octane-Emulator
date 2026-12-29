//! What boxes are set to that give people something of the hotel's, or that ask what they have.

use super::setup::Quantifier;
use super::source::{Picks, UserSource};
use super::variable::Order;

/// What an effect gives people, or takes from them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gift {
    /// What it is.
    pub what: Boon,
    /// Who gets it.
    pub users: UserSource,
}

/// Something of the hotel's that somebody can get, or lose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Boon {
    /// The badge by this code.
    Badge(String),
    /// They have the badge by this code no longer.
    BadgeLost(String),
    /// So many credits.
    Credits(i32),
    /// So many duckets.
    Duckets(i32),
    /// So many diamonds.
    Diamonds(i32),
    /// So much of the currency by this number.
    Points {
        /// The currency.
        of: i32,
        /// How much.
        amount: i32,
    },
    /// So much respect.
    Respect(i32),
    /// So much for their score in achievements.
    Score(i32),
    /// So many points for the best people of the hotel, whom clients show outside of rooms.
    Fame(i32),
    /// So much of what the rare thing at the front of the hotel is for.
    Rare(i32),
}

/// The sorts of such things.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoonKind {
    /// A badge.
    Badge,
    /// One badge less.
    BadgeLost,
    /// Credits.
    Credits,
    /// Duckets.
    Duckets,
    /// Diamonds.
    Diamonds,
    /// Any currency.
    Points,
    /// Respect.
    Respect,
    /// Score.
    Score,
    /// Points for the best people of the hotel.
    Fame,
    /// What the rare thing at the front of the hotel is for.
    Rare,
}

/// What somebody may have boxes give people.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Bounty {
    /// Nothing that is worth anything.
    #[default]
    Nothing,
    /// Whatever a box gives by itself.
    Gifts,
    /// That, and prizes out of the shop.
    Everything,
}

/// What is wrong with a form for a box that gives people something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GiftFault {
    /// It is to give nothing, or less.
    Amount,
    /// What was typed are no prizes.
    Prizes,
}

impl GiftFault {
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::Amount => "Amount is invalid",
            Self::Prizes => {
                "Invalid superwired configuration. Make sure to NOT use <b>;</b> in the product field!"
            }
        }
    }
}

/// How much boxes may give at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GiftLimits {
    /// Of money, and for the score.
    pub amount: i32,
    /// Of respect.
    pub respect: i32,
}

impl Default for GiftLimits {
    fn default() -> Self {
        Self {
            amount: 1_000,
            respect: 100,
        }
    }
}

impl GiftLimits {
    /// The most either of them can be.
    const MOST: i32 = 100_000;

    /// As near to these as they can be.
    #[must_use]
    pub fn of(amount: i32, respect: i32) -> Self {
        Self {
            amount: amount.clamp(1, Self::MOST),
            respect: respect.clamp(1, Self::MOST),
        }
    }
}

impl Boon {
    /// The highest number a currency can have on a form.
    const LAST_CURRENCY: i32 = 100;

    pub(super) const fn fresh(kind: BoonKind) -> Self {
        match kind {
            BoonKind::Badge => Self::Badge(String::new()),
            BoonKind::BadgeLost => Self::BadgeLost(String::new()),
            BoonKind::Points => Self::Points { of: 0, amount: 0 },
            _ => Self::much(kind, 0),
        }
    }

    /// So much of something that there can be more or less of. Of anything else it is nothing.
    #[must_use]
    pub const fn much(kind: BoonKind, amount: i32) -> Self {
        match kind {
            BoonKind::Badge | BoonKind::BadgeLost | BoonKind::Credits => Self::Credits(amount),
            BoonKind::Duckets => Self::Duckets(amount),
            BoonKind::Diamonds => Self::Diamonds(amount),
            BoonKind::Points => Self::Points { of: 0, amount },
            BoonKind::Respect => Self::Respect(amount),
            BoonKind::Score => Self::Score(amount),
            BoonKind::Fame => Self::Fame(amount),
            BoonKind::Rare => Self::Rare(amount),
        }
    }

    /// Which sort it is.
    #[must_use]
    pub const fn kind(&self) -> BoonKind {
        match self {
            Self::Badge(_) => BoonKind::Badge,
            Self::BadgeLost(_) => BoonKind::BadgeLost,
            Self::Credits(_) => BoonKind::Credits,
            Self::Duckets(_) => BoonKind::Duckets,
            Self::Diamonds(_) => BoonKind::Diamonds,
            Self::Points { .. } => BoonKind::Points,
            Self::Respect(_) => BoonKind::Respect,
            Self::Score(_) => BoonKind::Score,
            Self::Fame(_) => BoonKind::Fame,
            Self::Rare(_) => BoonKind::Rare,
        }
    }

    /// The number of the currency nearest to one.
    #[must_use]
    pub fn currency(number: i32) -> i32 {
        number.clamp(0, Self::LAST_CURRENCY)
    }

    /// The same with no more of it than there may be, and no less than nothing.
    #[must_use]
    pub fn within(self, limits: GiftLimits) -> Self {
        let much = |amount: i32| amount.clamp(0, limits.amount);
        match self {
            Self::Credits(amount) => Self::Credits(much(amount)),
            Self::Duckets(amount) => Self::Duckets(much(amount)),
            Self::Diamonds(amount) => Self::Diamonds(much(amount)),
            Self::Points { of, amount } => Self::Points {
                of: Self::currency(of),
                amount: much(amount),
            },
            Self::Respect(amount) => Self::Respect(amount.clamp(0, limits.respect)),
            Self::Score(amount) => Self::Score(much(amount)),
            Self::Fame(amount) => Self::Fame(much(amount)),
            Self::Rare(amount) => Self::Rare(much(amount)),
            other @ (Self::Badge(_) | Self::BadgeLost(_)) => other,
        }
    }
}

impl Gift {
    pub(super) const fn fresh(kind: BoonKind) -> Self {
        Self {
            what: Boon::fresh(kind),
            users: UserSource::Trigger,
        }
    }
}

/// A box with prizes, of which whoever sets it off gets one.
///
/// Some of its numbers can be any that somebody has sent, and mean nothing if they are none of those there are. They are
/// kept that way.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Raffle {
    /// What can be won, in this order.
    pub prizes: Vec<Prize>,
    /// Who takes part.
    pub users: UserSource,
    /// How often anybody may win something, by the client's number.
    pub spacing: i32,
    /// After how many of the days, hours or minutes that says they may again.
    pub every: i32,
    /// Whether everybody gets each prize once, one after the other, and not one of them by chance.
    pub is_each_once: bool,
    /// How many times something can be won, or no more than nothing if there is no end to it.
    pub limit: i32,
    /// How many times something has been, if there is.
    pub won: i32,
}

/// How often anybody may win something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spacing {
    /// Once.
    Once,
    /// Once in so many days.
    Days,
    /// Once in so many hours.
    Hours,
    /// Once in so many minutes.
    Minutes,
}

/// Something that can be won.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Prize {
    /// Which of those of the box it is. It is remembered by that who has had it.
    pub number: i32,
    /// Whether it is a badge.
    pub is_badge: bool,
    /// The code of the badge, or something like `credits#10`.
    pub what: String,
    /// How likely it is to be drawn, in hundredths.
    pub odds: u8,
}

impl Spacing {
    /// The one the client knows by a number. Any other is none.
    #[must_use]
    pub const fn of(number: i32) -> Option<Self> {
        Some(match number {
            0 => Self::Once,
            1 => Self::Days,
            2 => Self::Hours,
            3 => Self::Minutes,
            _ => return None,
        })
    }
}

impl Prize {
    /// The nearest there can be to such odds.
    #[must_use]
    pub fn odds(number: i32) -> u8 {
        u8::try_from(number.clamp(0, 100)).unwrap_or_default()
    }

    /// The line of a form it stands on.
    pub(super) fn line(&self) -> String {
        let sort = i32::from(!self.is_badge);
        format!("{sort},{},{}", self.what, self.odds)
    }

    /// What stands on a line of a form.
    fn typed(number: i32, line: &str) -> Option<Self> {
        let mut parts = line.split(',');
        let (sort, what, odds) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() || what.contains(':') {
            return None;
        }
        Some(Self {
            number,
            is_badge: sort == "0",
            what: what.to_owned(),
            odds: Self::odds(odds.trim().parse().ok()?),
        })
    }
}

impl Raffle {
    /// The prizes that somebody has typed, with a `;` between them, or `None` if there is anything else.
    pub(super) fn typed(text: &str) -> Option<Vec<Prize>> {
        // What is empty at the end does not count.
        let text = text.trim_end_matches(';');
        let lines = (1..).zip(text.split(';'));
        lines
            .map(|(number, line)| Prize::typed(number, line))
            .collect()
    }

    /// Whether this gives the same as another did, so that who has had something from that has had it from this.
    #[must_use]
    pub fn goes_on(&self, before: &Self) -> bool {
        let same = |(one, other): (&Prize, &Prize)| {
            (one.is_badge, &one.what, one.odds) == (other.is_badge, &other.what, other.odds)
        };
        self.limit == before.limit
            && self.prizes.len() == before.prizes.len()
            && self.prizes.iter().zip(&before.prizes).all(same)
    }
}

/// What a condition asks of what people have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wealth {
    /// Whether they have a badge.
    Badge {
        /// Its code.
        code: String,
        /// Whether they have to wear it.
        is_worn: bool,
    },
    /// How much they have of something.
    Fund {
        /// Of what.
        of: Fund,
        /// How that has to compare.
        order: Order,
        /// With how much.
        amount: i32,
        /// The team on its form, which makes no difference.
        team: u8,
    },
}

/// Something people have so much of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fund {
    /// Credits.
    Credits,
    /// Duckets.
    Duckets,
    /// Diamonds.
    Diamonds,
    /// Furniture that is in no room.
    Things,
}

impl Wealth {
    /// How long the code of a badge may be, in the client's units.
    const LONGEST_CODE: usize = 64;

    /// The most somebody can be asked to have.
    const MOST: i32 = 1_000_000;

    pub(super) const fn fund(of: Fund) -> Self {
        Self::Fund {
            of,
            order: Order::AtLeast,
            amount: 0,
            team: 1,
        }
    }

    pub(super) const fn badge(is_worn: bool) -> Self {
        Self::Badge {
            code: String::new(),
            is_worn,
        }
    }

    /// The code of a badge as it is compared, out of what somebody has typed.
    #[must_use]
    pub fn code(typed: &str) -> String {
        // The reference implementation cuts off all control characters with the spaces.
        let typed = typed.trim_matches(|c: char| c <= ' ');
        let typed = typed.replace(['\t', '\r', '\n'], " ");
        super::letters::cut(&typed, Self::LONGEST_CODE)
    }

    /// The nearest amount somebody can be asked to have.
    #[must_use]
    pub fn amount(number: i32) -> i32 {
        number.clamp(0, Self::MOST)
    }

    /// The team by a number, or the first.
    #[must_use]
    pub fn team(number: i32) -> u8 {
        u8::try_from(number)
            .ok()
            .filter(|team| (1..=4).contains(team))
            .unwrap_or(1)
    }

    /// How an amount has to compare, by the client's number. Where it is none there has to be as much at least.
    #[must_use]
    pub const fn order(number: i32) -> Order {
        match number {
            0..=4 => Order::sent(number),
            _ => Order::AtLeast,
        }
    }
}

/// Whether whoever has set something off has furniture like some other.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Stock {
    /// The other.
    pub picks: Picks,
    /// Whether they have to have some of each sort there is among it.
    pub quantifier: Quantifier,
}

#[cfg(test)]
mod tests {
    use super::{Boon, GiftLimits, Prize, Raffle, Wealth};

    fn prize(number: i32, is_badge: bool, what: &str, odds: u8) -> Prize {
        Prize {
            number,
            is_badge,
            what: what.to_owned(),
            odds,
        }
    }

    #[test]
    fn prizes_are_typed_one_after_the_other() {
        let typed = Raffle::typed("0,ADM,50;1,credits#10, 120 ;;");
        let prizes = [
            prize(1, true, "ADM", 50),
            prize(2, false, "credits#10", 100),
        ];
        assert_eq!(typed.as_deref(), Some(&prizes[..]));
        for wrong in ["", "0,ADM", "0,A,B,5", "0,A:B,5", "0,ADM,x", "0,A,5;;0,B,5"] {
            assert_eq!(Raffle::typed(wrong), None, "{wrong}");
        }
        assert_eq!(
            prizes.each_ref().map(Prize::line),
            ["0,ADM,50", "1,credits#10,100"]
        );
    }

    #[test]
    fn a_box_goes_on_while_its_prizes_and_its_limit_are_the_same() {
        let raffle = |number, limit, what: &str| Raffle {
            prizes: vec![prize(number, true, what, 50)],
            limit,
            ..Raffle::default()
        };
        let before = raffle(1, 5, "ADM");
        assert!(
            raffle(7, 5, "ADM").goes_on(&before),
            "numbers do not matter"
        );
        assert!(!raffle(1, 6, "ADM").goes_on(&before));
        assert!(!raffle(1, 5, "MOD").goes_on(&before));
        assert!(!Raffle::default().goes_on(&before));
    }

    #[test]
    fn nobody_is_given_more_than_there_may_be() {
        let limits = GiftLimits::of(500, 0);
        assert_eq!(Boon::Credits(900).within(limits), Boon::Credits(500));
        assert_eq!(Boon::Respect(900).within(limits), Boon::Respect(1));
        assert_eq!(Boon::Score(-3).within(limits), Boon::Score(0));
        let points = Boon::Points { of: 500, amount: 1 };
        assert_eq!(points.within(limits), Boon::Points { of: 100, amount: 1 });
    }

    #[test]
    fn the_code_of_a_badge_is_one_line() {
        assert_eq!(Wealth::code(" A\tB\n"), "A B");
        assert_eq!(Wealth::code(&"x".repeat(70)).len(), 64);
    }
}
