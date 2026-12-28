//! Rooms as things to have: who may have how many, what a new one may be like, and what is told of it.

pub mod packet;

pub(crate) mod table;

use crate::account::{Account, Rank};
use crate::navigator::{Category, Directory, trim};

/// Whoever holds this may use any floor plan, and not only those on offer.
const USES_ANY_PLAN: &str = "acc_navigator_staff";
/// What the names of the floor plans on offer begin with.
const ON_OFFER: &str = "model_";

/// How long the name of a room is, at the least and at the most.
const NAME_LENGTH: std::ops::RangeInclusive<usize> = 3..=25;
/// How long what is said of it is at the most.
const DESCRIPTION_LENGTH: usize = 128;
/// How many people a room may be for.
const MAX_USERS: std::ops::RangeInclusive<i32> = 1..=250;
/// Who may trade in a room, as the client numbers it.
const TRADE_MODES: std::ops::RangeInclusive<i32> = 0..=2;

/// What the hotel's settings say of how many rooms somebody may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EstateCare {
    /// How many rooms of their own.
    pub rooms: i32,
    /// The same for those in the club.
    pub rooms_in_club: i32,
    /// How many favourites.
    pub favourites: i32,
}

impl EstateCare {
    /// How many rooms somebody may have. A rank gives more, and never less.
    #[must_use]
    pub fn rooms_for(&self, account: &Account, now: i64) -> i32 {
        let most = if account.is_in_club(now) {
            self.rooms_in_club
        } else {
            self.rooms
        };
        most.max(account.rank.most_rooms)
    }

    /// How many favourites somebody may have. A rank gives more, and never less.
    #[must_use]
    pub fn favourites_for(&self, rank: &Rank) -> i32 {
        self.favourites.max(rank.most_favourites)
    }
}

/// A floor plan of the hotel's, as far as it matters to whoever wants a room with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// What it is called.
    pub name: String,
    /// Whether it is only for those in the club.
    pub is_for_club: bool,
}

/// The room somebody wants, as they have it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wish {
    /// What it is to be called.
    pub name: String,
    /// What they say of it.
    pub description: String,
    /// The name of its floor plan.
    pub plan: String,
    /// What it is to be listed under.
    pub category: i32,
    /// How many people are to fit in.
    pub max_users: i32,
    /// Who is to be let trade in it.
    pub trade_mode: i32,
}

/// Why somebody does not get the room they want.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// Something about it that their client would not have let them ask. They are not told.
    Forged,
    /// The hotel does not want to read its name.
    Name,
    /// The hotel does not want to read what is said of it.
    Description,
}

/// What a wish comes to that can be granted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Granted {
    /// The category it is listed under.
    pub category: i32,
    /// Whether that is not the one they asked for, and they are to choose.
    pub has_to_choose: bool,
}

impl Wish {
    /// Whether somebody may have this room. `censor` takes out what the hotel does not want to read.
    ///
    /// # Errors
    ///
    /// The first [`Fault`] there is.
    pub fn check(
        &self,
        account: &Account,
        directory: &Directory,
        now: i64,
        censor: impl Fn(&str) -> String,
    ) -> Result<Granted, Fault> {
        let mut plans = directory.plans.iter();
        let plan = plans
            .find(|plan| plan.name == self.plan)
            .ok_or(Fault::Forged)?;
        if !may_use(plan, account, now) {
            return Err(Fault::Forged);
        }

        let rank = account.rank.id;
        let asked = find_category(directory, self.category, rank);
        let category = asked.or_else(|| {
            let categories = directory.categories.iter().filter(|c| c.min_rank <= rank);
            categories.min_by_key(|category| category.id)
        });
        let granted = Granted {
            category: category.ok_or(Fault::Forged)?.id,
            has_to_choose: asked.is_none(),
        };

        // Blanks around the name count towards its length, and not towards whether there is enough of it.
        let length = |text: &str| text.encode_utf16().count();
        let fits = MAX_USERS.contains(&self.max_users)
            && TRADE_MODES.contains(&self.trade_mode)
            && length(trim(&self.name)) >= *NAME_LENGTH.start()
            && length(&self.name) <= *NAME_LENGTH.end()
            && length(&self.description) <= DESCRIPTION_LENGTH;
        if !fits {
            return Err(Fault::Forged);
        }

        if censor(&self.name) != self.name {
            return Err(Fault::Name);
        }
        if censor(&self.description) != self.description {
            return Err(Fault::Description);
        }
        Ok(granted)
    }
}

fn may_use(plan: &Plan, account: &Account, now: i64) -> bool {
    account.rank.holds(USES_ANY_PLAN)
        || (plan.name.starts_with(ON_OFFER) && (!plan.is_for_club || account.is_in_club(now)))
}

/// The category of this number, if somebody of this rank may put a room under it.
pub(super) fn find_category(directory: &Directory, category: i32, rank: i32) -> Option<&Category> {
    let mut categories = directory.categories.iter();
    categories.find(|c| c.id == category && c.min_rank <= rank)
}

/// Whether somebody of this rank may list a room like this.
#[must_use]
pub fn may_classify(directory: &Directory, rank: i32, category: i32, trade_mode: i32) -> bool {
    TRADE_MODES.contains(&trade_mode) && find_category(directory, category, rank).is_some()
}

/// A room to be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRoom {
    /// Whose it is.
    pub owner: i32,
    /// What they are called.
    pub owner_name: String,
    /// What it is like. Its category is the one it is listed under.
    pub wish: Wish,
}

/// What became of a wish for a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Founding {
    /// It is there.
    Founded {
        /// Which room it is.
        room: i32,
        /// What it is called.
        name: String,
        /// Whether its owner has to choose what it is listed under.
        has_to_choose: bool,
    },
    /// They have this many already, which is as many as they may.
    TooMany(i32),
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::{EstateCare, Fault, Granted, Plan, Wish, may_classify};
    use crate::account::{Account, Grant};
    use crate::navigator::{Category, Directory};
    use crate::sample;

    const NOW: i64 = 1_000;

    fn directory() -> Directory {
        let category = |id, min_rank| Category {
            id,
            min_rank,
            caption: String::new(),
            saved_as: String::new(),
            max_users: 0,
            order: 0,
        };
        let plan = |name: &str, is_for_club| Plan {
            name: name.to_owned(),
            is_for_club,
        };
        Directory {
            categories: vec![category(1, 7), category(3, 1), category(4, 1)],
            plans: vec![
                plan("model_a", false),
                plan("model_club", true),
                plan("lobby", false),
            ],
            ..Directory::default()
        }
    }

    fn wish() -> Wish {
        Wish {
            name: "A room".to_owned(),
            description: String::new(),
            plan: "model_a".to_owned(),
            category: 4,
            max_users: 25,
            trade_mode: 0,
        }
    }

    fn check(wish: &Wish, account: &Account) -> Result<Granted, Fault> {
        wish.check(account, &directory(), NOW, |text| {
            text.replace("bad", "bobba")
        })
    }

    const fn granted(category: i32, has_to_choose: bool) -> Granted {
        Granted {
            category,
            has_to_choose,
        }
    }

    #[test]
    fn a_room_without_a_category_of_theirs_gets_the_first_that_is() {
        let account = sample::account(1);
        assert_eq!(check(&wish(), &account), Ok(granted(4, false)));
        for category in [1, 2, -1] {
            let wish = Wish { category, ..wish() };
            assert_eq!(check(&wish, &account), Ok(granted(3, true)), "{category}");
        }
        let nowhere = Directory {
            categories: Vec::new(),
            ..directory()
        };
        let granted = wish().check(&account, &nowhere, NOW, str::to_owned);
        assert_eq!(granted, Err(Fault::Forged));
    }

    #[test]
    fn a_plan_has_to_be_on_offer() {
        let with = |plan: &str| Wish {
            plan: plan.to_owned(),
            ..wish()
        };
        let mut account = sample::account(1);
        account.club.until = NOW;
        for plan in ["model_club", "lobby", "model_b", "MODEL_A", ""] {
            assert_eq!(check(&with(plan), &account), Err(Fault::Forged), "{plan}");
        }
        account.club.until = NOW + 1;
        assert_eq!(check(&with("model_club"), &account), Ok(granted(4, false)));
        assert_eq!(check(&with("lobby"), &account), Err(Fault::Forged));

        let mut staff = sample::account(2);
        let permission = "acc_navigator_staff".to_owned();
        staff.rank.permissions.insert(permission, Grant::Held);
        staff.club.until = 0;
        assert_eq!(check(&with("lobby"), &staff), Ok(granted(4, false)));
        assert_eq!(check(&with("model_club"), &staff), Ok(granted(4, false)));
    }

    #[test]
    fn a_room_is_no_larger_than_the_client_makes_it() {
        let account = sample::account(1);
        let is_fine = |wish: Wish| check(&wish, &account).is_ok();
        for (max_users, fits) in [(0, false), (1, true), (250, true), (251, false)] {
            assert_eq!(
                is_fine(Wish {
                    max_users,
                    ..wish()
                }),
                fits,
                "{max_users}"
            );
        }
        for (trade_mode, fits) in [(-1, false), (2, true), (3, false)] {
            assert_eq!(
                is_fine(Wish {
                    trade_mode,
                    ..wish()
                }),
                fits,
                "{trade_mode}"
            );
        }
        let named = |name: &str| Wish {
            name: name.to_owned(),
            ..wish()
        };
        let longest = "x".repeat(25);
        let too_long = "x".repeat(26);
        // A sign outside the first plane counts as two.
        for (name, fits) in [
            ("ab ", false),
            ("abc", true),
            (" 😀x", true),
            (&longest, true),
            (&too_long, false),
            ("abc                        ", false),
        ] {
            assert_eq!(is_fine(named(name)), fits, "{name:?}");
        }
        let described = |length| Wish {
            description: "x".repeat(length),
            ..wish()
        };
        assert!(is_fine(described(128)));
        assert!(!is_fine(described(129)));
    }

    #[test]
    fn what_the_hotel_does_not_want_to_read_is_said_of_the_name_first() {
        let account = sample::account(1);
        let mut wish = wish();
        wish.description = "bad".to_owned();
        assert_eq!(check(&wish, &account), Err(Fault::Description));
        wish.name = "a bad room".to_owned();
        assert_eq!(check(&wish, &account), Err(Fault::Name));
        wish.max_users = 0;
        assert_eq!(check(&wish, &account), Err(Fault::Forged));
    }

    #[test]
    fn a_rank_gives_more_and_never_less() {
        let care = EstateCare {
            rooms: 50,
            rooms_in_club: 75,
            favourites: 30,
        };
        let mut account = sample::account(1);
        account.club.until = NOW;
        assert_eq!(care.rooms_for(&account, NOW), 50);
        account.club.until = NOW + 1;
        assert_eq!(care.rooms_for(&account, NOW), 75);
        (account.rank.most_rooms, account.rank.most_favourites) = (60, 40);
        assert_eq!(care.rooms_for(&account, NOW), 75);
        account.club.until = NOW;
        assert_eq!(care.rooms_for(&account, NOW), 60);
        assert_eq!(care.favourites_for(&account.rank), 40);
    }

    #[test]
    fn a_room_is_put_under_what_its_owner_sees() {
        let may = |category, trade_mode| may_classify(&directory(), 1, category, trade_mode);
        assert!(may(3, 0) && may(4, 2));
        assert!(!may(1, 0) && !may(2, 0) && !may(3, 3) && !may(3, -1));
    }
}
