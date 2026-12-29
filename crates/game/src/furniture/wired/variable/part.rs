//! Variables that are worked out of another.
//!
//! Nothing has one of these by itself. Extras that lie with a box that makes a variable say which there are:
//! how far somebody gets [with their points](super::Levels) or [to some goal](crate::furniture::wired::Pursuit), or what a
//! time [says](super::Calendar). Whatever
//! has the variable has them with it. Everything knows one as if a box made it whose number has that of the
//! box in it, and which part it is.

use jiff::tz::TimeZone;

use super::{Calendar, Captions, Held, Holder, Levels, Naming, Standing};
use crate::furniture::wired::gauge::Gauge;
use crate::furniture::wired::pursuit::Pursuit;
use crate::furniture::wired::setup::{Extra, Setup};
use crate::furniture::wired::shared::{Lent, Offers, Ticks};
use crate::furniture::wired::table::Layout;
use crate::furniture::{Arrangement, FloorItem, ItemId};

/// How many numbers there are for the parts of one variable: of levels, and of times.
const LEVELS_EACH: i32 = 16;
const TIMES_EACH: i32 = 32;

/// The highest number a box can have whose variable has parts that are times.
const LAST_WITH_TIMES: i32 = 6_249_999;

/// What makes a part out of a variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sort {
    Levels,
    Times,
}

/// A part by its number: the variable it is of, and which it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PartId {
    /// The box that makes the variable.
    pub(crate) of: ItemId,
    sort: Sort,
    number: u8,
}

impl PartId {
    /// Where the numbers begin of the parts of what something has. What goes with an occasion has none.
    const fn first(sort: Sort, holder: Holder) -> Option<i32> {
        Some(match (sort, holder) {
            (Sort::Levels, Holder::User) => 700_000_000,
            (Sort::Levels, Holder::Furni) => 800_000_000,
            (Sort::Levels, Holder::Room) => 900_000_000,
            (Sort::Times, Holder::User) => 1_500_000_000,
            (Sort::Times, Holder::Furni) => 1_700_000_000,
            (Sort::Times, Holder::Room) => 1_900_000_000,
            (_, Holder::Context) => return None,
        })
    }

    /// The part something has that goes by a number, if that can be one.
    pub(crate) fn of(id: ItemId, holder: Holder) -> Option<Self> {
        let sought = |sort, each| {
            let place = id.get().checked_sub(Self::first(sort, holder)?)?;
            let of = place.div_euclid(each);
            // Those of levels are counted from one.
            let first = i32::from(sort == Sort::Levels);
            let number = u8::try_from(place.rem_euclid(each) - first).ok()?;
            let is_one = of > 0 && (sort == Sort::Levels || of <= LAST_WITH_TIMES);
            is_one.then_some(Self {
                of: ItemId::new(of),
                sort,
                number,
            })
        };
        sought(Sort::Times, TIMES_EACH).or_else(|| sought(Sort::Levels, LEVELS_EACH))
    }

    /// The number it goes by, if there is one for it.
    fn id(self, holder: Holder) -> Option<ItemId> {
        let (each, first) = match self.sort {
            Sort::Levels => (LEVELS_EACH, 1),
            Sort::Times => (TIMES_EACH, 0),
        };
        if self.sort == Sort::Times && self.of.get() > LAST_WITH_TIMES {
            return None;
        }
        let place = self.of.get().checked_mul(each)?;
        let id = place.checked_add(Self::first(self.sort, holder)?)?;
        Some(ItemId::new(id.checked_add(first + i32::from(self.number))?))
    }
}

/// A part of a variable, and what makes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Part<'a> {
    made_by: MadeBy<'a>,
    number: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MadeBy<'a> {
    Levels(&'a Levels),
    Goal(&'a Pursuit),
    Times(Calendar),
}

impl Part<'_> {
    /// What it is called after the variable.
    fn name(self) -> String {
        match self.made_by {
            MadeBy::Levels(_) => Levels::name(self.number).to_owned(),
            MadeBy::Goal(goal) => goal.part(self.number).to_owned(),
            MadeBy::Times(calendar) => calendar.name(self.number),
        }
    }

    /// Whether it is only there or not, and no number.
    pub(crate) fn is_a_sign(self) -> bool {
        matches!(self.made_by, MadeBy::Levels(_)) && Levels::is_a_sign(self.number)
    }

    /// Whether it can be set, which sets the variable.
    pub(crate) fn can_be_set(self) -> bool {
        match self.made_by {
            MadeBy::Levels(_) => Levels::can_be_set(self.number),
            MadeBy::Goal(_) => false,
            MadeBy::Times(calendar) => calendar.can_be_set(self.number),
        }
    }

    /// What it is for something that has the variable, if there is anything to say.
    pub(crate) fn value(self, held: &Held, zone: &TimeZone) -> Option<i32> {
        match self.made_by {
            MadeBy::Levels(levels) => levels.value(self.number, held.number?),
            MadeBy::Goal(goal) => Some(goal.value(self.number, held.number?)),
            MadeBy::Times(calendar) => calendar.value(self.number, held, zone),
        }
    }

    /// What the variable is once this is set to something, if it can be.
    pub(crate) fn whole(self, number: i32, to: i32, zone: &TimeZone) -> Option<i32> {
        match self.made_by {
            MadeBy::Levels(levels) => Levels::can_be_set(self.number).then(|| levels.limited(to)),
            MadeBy::Goal(_) => None,
            MadeBy::Times(calendar) => calendar.moved(self.number, number, to, zone),
        }
    }
}

/// The extras that lie with a box that makes a variable and say more about that.
#[derive(Debug, Default)]
pub(crate) struct Trimmings<'a> {
    /// What its numbers are called.
    pub(crate) naming: Naming<'a>,
    /// All that say so, be it of the variable itself or of a column if it is a table.
    pub(super) captions: Vec<&'a Captions>,
    levels: Option<&'a Levels>,
    /// The goal of its counter, if the box that says so lies below any that has levels: there are only the parts of one.
    goal: Option<&'a Pursuit>,
    calendar: Option<Calendar>,
    /// What shows it in the room it is of, if it is another's and that counts here.
    pub(crate) gauges: &'a [(ItemId, Gauge)],
}

/// The extras on a square that say more about each of the variables made there.
#[derive(Debug)]
pub(super) struct Extras<'a> {
    all: Vec<&'a Extra>,
    goal: Option<&'a Pursuit>,
}

impl<'a> Extras<'a> {
    /// Those on the square of a box.
    pub(super) fn beside(
        lies: &FloorItem,
        arrangement: &Arrangement,
        setup: impl Fn(ItemId) -> Option<&'a Setup>,
    ) -> Self {
        let beside = setups_beside(lies, arrangement, setup);
        Self {
            goal: goal_among(&beside),
            all: extras_among(&beside),
        }
    }
}

impl<'a> Trimmings<'a> {
    /// Those on the square of a box, `setup` being what any box in the room is set to.
    pub(crate) fn beside(
        lies: &FloorItem,
        arrangement: &Arrangement,
        offers: &'a Offers,
        setup: impl Fn(ItemId) -> Option<&'a Setup>,
    ) -> Self {
        let extras = Extras::beside(lies, arrangement, &setup);
        Self::of(setup(lies.item.id), &extras, offers)
    }

    /// Those there are of the variable of a box, `extras` being what is on its square. One that has a variable of another
    /// room be one of this has what is lent with that as well, after what is here.
    pub(super) fn of(setup: Option<&Setup>, extras: &Extras<'a>, offers: &'a Offers) -> Self {
        let Extras { all: extras, goal } = extras;
        let lent = match setup {
            Some(Setup::Reference(reference)) => offers.lent(reference),
            _ => None,
        };
        let ticks = Ticks::of(extras.iter().copied(), |extra| match extra {
            Extra::Import(ticks) => Some(*ticks),
            _ => None,
        });
        let mut captions = captions_among(extras);
        if let Some(lent) = lent.filter(|_| ticks.names) {
            captions.extend(&lent.captions);
        }
        let own = Self::among(extras);
        let gauges = lent.filter(|_| ticks.drawings);
        let lent = lent.filter(|_| ticks.parts);
        Self {
            gauges: gauges.map_or(&[], |lent| &lent.gauges),
            naming: Naming::of(captions.iter().copied()),
            captions,
            goal: *goal,
            levels: own
                .levels
                .or_else(|| lent.and_then(|lent| lent.levels.as_ref())),
            calendar: own.calendar.or_else(|| lent.and_then(|lent| lent.calendar)),
        }
    }

    /// What the numbers in some column are called, if the variable is a table that is laid out like this.
    pub(crate) fn naming_in(&self, table: &Layout, column: i32) -> Naming<'a> {
        Naming::in_column(self.captions.iter().copied(), table, column)
    }

    /// What of those on the square of a box other rooms can have.
    pub(crate) fn lent(
        lies: &FloorItem,
        arrangement: &Arrangement,
        setup: impl Fn(ItemId) -> Option<&'a Setup>,
    ) -> Lent {
        let extras = extras_among(&setups_beside(lies, arrangement, &setup));
        let ticks = Ticks::of(extras.iter().copied(), |extra| match extra {
            Extra::Share(ticks) => Some(*ticks),
            _ => None,
        });
        let mut lent = Lent::default();
        if ticks.drawings {
            lent.gauges = lent_gauges(lies, arrangement, setup);
        }
        if ticks.names {
            lent.captions = captions_among(&extras).into_iter().cloned().collect();
        }
        if ticks.parts {
            let own = Self::among(&extras);
            (lent.levels, lent.calendar) = (own.levels.cloned(), own.calendar);
        }
        lent
    }

    /// What some extras work out, the lowest of each sort.
    fn among(extras: &[&'a Extra]) -> Self {
        let mut trimmings = Self::default();
        for extra in extras {
            match extra {
                Extra::Levels(own) => trimmings.levels = trimmings.levels.or(Some(own)),
                Extra::Calendar(own) => trimmings.calendar = trimmings.calendar.or(Some(*own)),
                _ => {}
            }
        }
        trimmings
    }

    /// The parts of levels there are of a variable, by their numbers. There are none of what has no number.
    fn of_levels(&self, has_number: bool) -> impl Iterator<Item = Part<'a>> {
        let goal = self.goal.filter(|_| has_number);
        let levels = self.levels.filter(|_| has_number && self.goal.is_none());
        let of_goal = goal.into_iter().flat_map(|goal| {
            goal.numbers().map(move |number| Part {
                made_by: MadeBy::Goal(goal),
                number,
            })
        });
        let of_levels = levels.into_iter().flat_map(|levels| {
            levels.numbers().map(move |number| Part {
                made_by: MadeBy::Levels(levels),
                number,
            })
        });
        of_goal.chain(of_levels)
    }

    /// The same of times. When something was got is known of what has no number as well.
    fn of_times(&self, has_number: bool) -> impl Iterator<Item = Part<'a>> {
        let calendar = self.calendar;
        let calendar = calendar.filter(|calendar| has_number || calendar.is_about_changes());
        calendar.into_iter().flat_map(|calendar| {
            calendar.numbers().map(move |number| Part {
                made_by: MadeBy::Times(calendar),
                number,
            })
        })
    }

    /// How far so many of a variable get somebody, if it counts points.
    pub(crate) fn standing(&self, points: i32) -> Option<Standing> {
        self.levels.map(|levels| levels.standing(points))
    }

    /// One of them, if there is one like that.
    pub(crate) fn part(&self, id: PartId, has_number: bool) -> Option<Part<'a>> {
        match id.sort {
            Sort::Levels => self
                .of_levels(has_number)
                .find(|part| part.number == id.number),
            Sort::Times => self
                .of_times(has_number)
                .find(|part| part.number == id.number),
        }
    }

    /// Those a variable has that count levels, in the order of their numbers.
    pub(crate) fn levels(
        &self,
        of: ItemId,
        holder: Holder,
        has_number: bool,
    ) -> Vec<(ItemId, Part<'a>)> {
        let parts = self.of_levels(has_number);
        let named = parts.filter_map(|part| Some((part.id(of, holder)?, part)));
        named.collect()
    }

    /// All that a variable has, with the name of each, in the order of those.
    pub(crate) fn parts(
        &self,
        of: ItemId,
        holder: Holder,
        has_number: bool,
        name: &str,
    ) -> Vec<(ItemId, Part<'a>, String)> {
        let parts = self.of_levels(has_number).chain(self.of_times(has_number));
        let named = parts.filter_map(|part| {
            let name = format!("{name}.{}", part.name());
            Some((part.id(of, holder)?, part, name))
        });
        let mut named: Vec<_> = named.collect();
        named.sort_by_cached_key(|(id, _, name)| (name.to_lowercase(), *id));
        named
    }
}

/// What the boxes on the square of another are set to, from the floor up.
pub(crate) fn setups_beside<'a>(
    lies: &FloorItem,
    arrangement: &Arrangement,
    setup: impl Fn(ItemId) -> Option<&'a Setup>,
) -> Vec<(ItemId, &'a Setup)> {
    let mut beside: Vec<_> = arrangement.at(lies.position).collect();
    beside.sort_by(|one, other| one.z.total_cmp(&other.z));
    let beside = beside.into_iter();
    let setups = beside.filter_map(|item| Some((item.item.id, setup(item.item.id)?)));
    setups.collect()
}

/// The goal of the counters among what lies on a square, unless levels lie below the box that says it.
fn goal_among<'a>(beside: &[(ItemId, &'a Setup)]) -> Option<&'a Pursuit> {
    let mut makers = beside.iter().filter_map(|(_, setup)| match setup {
        Setup::Pursuit(goal) => Some(Some(goal)),
        Setup::Extra(Extra::Levels(_)) => Some(None),
        _ => None,
    });
    makers.next().flatten()
}

/// The extras among it.
fn extras_among<'a>(beside: &[(ItemId, &'a Setup)]) -> Vec<&'a Extra> {
    let extras = beside.iter().filter_map(|(_, setup)| match setup {
        Setup::Extra(extra) => Some(extra),
        _ => None,
    });
    extras.collect()
}

/// The gauges on the square of a box that show what people have of its variable, each with its own box. They do so for
/// other rooms if it is the first there that people have.
fn lent_gauges<'a>(
    lies: &FloorItem,
    arrangement: &Arrangement,
    setup: impl Fn(ItemId) -> Option<&'a Setup>,
) -> Vec<(ItemId, Gauge)> {
    let beside = setups_beside(lies, arrangement, setup);
    let is_for_people =
        |setup: &Setup| matches!(setup, Setup::Maker(made) if made.of == Holder::User);
    let first = beside.iter().find(|(_, setup)| is_for_people(setup));
    if first.is_none_or(|&(id, _)| id != lies.item.id) {
        return Vec::new();
    }
    let gauges = beside.iter().filter_map(|(id, setup)| match setup {
        Setup::Extra(Extra::Gauge(gauge)) if gauge.of == Holder::User => {
            Some((*id, (**gauge).clone()))
        }
        _ => None,
    });
    gauges.collect()
}

/// Those among some extras that say what numbers are called.
fn captions_among<'a>(extras: &[&'a Extra]) -> Vec<&'a Captions> {
    let captions = extras.iter().filter_map(|extra| match extra {
        Extra::Captions(captions) => Some(captions),
        _ => None,
    });
    captions.collect()
}

impl Part<'_> {
    /// The number it goes by as a part of a variable, if there is one for it.
    fn id(self, of: ItemId, holder: Holder) -> Option<ItemId> {
        let sort = match self.made_by {
            MadeBy::Levels(_) | MadeBy::Goal(_) => Sort::Levels,
            MadeBy::Times(_) => Sort::Times,
        };
        let id = PartId {
            of,
            sort,
            number: self.number,
        };
        id.id(holder)
    }
}

#[cfg(test)]
mod tests {
    use super::{Holder, ItemId, PartId, Sort};

    #[test]
    fn a_part_is_found_again_by_its_number() {
        let part = |sort, number| PartId {
            of: ItemId::new(130),
            sort,
            number,
        };
        let points = ItemId::new(700_002_082);
        assert_eq!(part(Sort::Levels, 1).id(Holder::User), Some(points));
        assert_eq!(
            PartId::of(points, Holder::User),
            Some(part(Sort::Levels, 1))
        );
        assert_eq!(PartId::of(points, Holder::Furni), None);
        let hours = ItemId::new(1_900_004_183);
        assert_eq!(part(Sort::Times, 23).id(Holder::Room), Some(hours));
        assert_eq!(PartId::of(hours, Holder::Room), Some(part(Sort::Times, 23)));
        assert_eq!(PartId::of(ItemId::new(130), Holder::User), None);
        assert_eq!(part(Sort::Levels, 0).id(Holder::Context), None);
    }
}
