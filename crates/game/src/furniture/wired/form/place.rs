//! The forms of conditions about the time, and about where furniture is and how.

use super::Reading;
use crate::furniture::wired::hours::{DateRange, Days, Hours, Span, Ticked, Timing, TimingKind};
use crate::furniture::wired::place::{PlaceCheck, PlaceCheckKind, Radius};
use crate::furniture::wired::selector::Comparison;
use crate::furniture::wired::setup::Lift;
use crate::furniture::wired::source::{FurniSource, Picks};
use crate::furniture::wired::variable::Order;
use crate::furniture::wired::{LiftWay, Wealth};

impl Reading<'_> {
    pub(super) fn timing(&self, kind: TimingKind) -> Timing {
        let number = |index: usize, otherwise: i32| self.number(index).unwrap_or(otherwise);
        let zone = self.form.zone.clone();
        match kind {
            TimingKind::Dates => Timing::Dates(DateRange::new(number(0, 0), number(1, 0))),
            TimingKind::Hours => {
                let sixtieths = |tick: usize, from: usize| {
                    let (from, to) = (number(from, 0), number(from + 1, 59));
                    Span::chosen(self.is_ticked(tick), from, to, Hours::SIXTIETHS)
                };
                Timing::Hours(Hours {
                    second: sixtieths(0, 3),
                    minute: sixtieths(1, 5),
                    hour: Span::chosen(
                        self.is_ticked(2),
                        number(7, 0),
                        number(8, 23),
                        Hours::HOURS,
                    ),
                    zone,
                })
            }
            TimingKind::Days => {
                let ticked = |index: usize, all: Ticked| {
                    let ticked = self.number(index);
                    ticked.map_or(all, |ticked| Ticked::sent(ticked, all))
                };
                // A year that ends before it begins ends with it.
                let year = number(6, 0).clamp(*Days::YEARS.start(), *Days::YEARS.end());
                let until = number(7, year).max(year);
                Timing::Days(Days {
                    weekdays: ticked(2, Ticked::WEEK),
                    day: Span::chosen(self.is_ticked(0), number(3, 1), number(4, 31), Days::DAYS),
                    months: ticked(5, Ticked::YEAR),
                    year: Span::chosen(self.is_ticked(1), year, until, Days::YEARS),
                    zone,
                })
            }
        }
    }

    /// The furniture of a condition that says by one of its numbers where that comes from.
    fn furni_by_number(&self, index: usize) -> Picks {
        let source = self.number(index).and_then(FurniSource::of);
        let source = source.filter(|&source| source != FurniSource::SecondPicks);
        self.furni_from(source.unwrap_or_default())
    }

    /// Furniture that is remembered whatever the box is about. It is about what was picked unless something else was said.
    pub(super) fn furni_remembered(&self) -> Picks {
        let source = match self.furni_sources.first() {
            None => FurniSource::Picked,
            Some(_) => self.only_source(),
        };
        Picks {
            source,
            items: self.present(&self.picks),
        }
    }

    pub(super) fn place_check(&self, kind: PlaceCheckKind) -> PlaceCheck {
        let quantifier = self.quantifier();
        let compared = |index: usize| self.number(index).map(Comparison::of).unwrap_or_default();
        match kind {
            PlaceCheckKind::Near => PlaceCheck::Near {
                picks: self.furni_by_number(1),
                comparison: compared(0),
                radius: Radius::typed(&self.form.text),
                quantifier,
            },
            PlaceCheckKind::Level => PlaceCheck::Level {
                picks: self.furni_by_number(0),
                quantifier,
            },
            PlaceCheckKind::High => PlaceCheck::High {
                picks: self.furni(),
                comparison: compared(1),
                hundredths: Lift::new(LiftWay::To, self.number(0).unwrap_or_default()).hundredths,
                quantifier,
            },
            PlaceCheckKind::Seen => PlaceCheck::Seen {
                picks: self.furni_remembered(),
                order: self.number(1).map_or(Order::Same, Wealth::order),
                opacity: super::super::look::hundredths_of_whole(self.number(0).unwrap_or(100)),
            },
            PlaceCheckKind::Beside => PlaceCheck::Beside {
                items: self.present(&self.picks),
                state: PlaceCheck::state(&self.form.text),
            },
            PlaceCheckKind::Under => PlaceCheck::Under {
                picks: self.furni(),
                users: self.users(),
                quantifier,
                state: PlaceCheck::state(&self.form.text),
            },
        }
    }
}
