//! What conditions about the time, and about where furniture is and how, are written down as.

use polaris_game::furniture::wired::{
    BoxKind, Check, CheckKind, Comparison, DateRange, Days, Extent, FurniSource, Hours, Lift,
    LiftWay, Picks, PlaceCheck, PlaceCheckKind, Quantifier, Radius, Setup, Span, Ticked, Timing,
    TimingKind, UserSource, Wealth, Zone, typed,
};
use serde::{Deserialize, Serialize};

use super::link::{common, those_there};
use super::variable::fields_of;
use super::{Source, Text, numbers};
use crate::wired::zone;

/// The form of the text of a day in which no day of the week, or no month, means none. Before it that meant any.
const NONE_IS_NONE: i32 = 2;

/// The text of a condition that waits for a time between two moments.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RangeText {
    start_date: i32,
    end_date: i32,
}

/// The text of one that waits for a time of the day.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct HoursText {
    hour_mode: i32,
    hour_from: i32,
    hour_to: i32,
    minute_mode: i32,
    minute_from: i32,
    minute_to: i32,
    second_mode: i32,
    second_from: i32,
    second_to: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    timezone: Option<String>,
}

/// The text of one that waits for a day.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DaysText {
    weekday_mask: i32,
    day_mode: i32,
    day_from: i32,
    day_to: i32,
    month_mask: i32,
    year_mode: i32,
    year_from: i32,
    year_to: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    timezone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mask_version: Option<i32>,
}

/// The text of one about how far away furniture is.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct NearText {
    comparison: i32,
    radius: Option<Typed>,
    furni_source: i32,
    quantifier: i32,
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
}

/// The text of one about furniture that is as high as other furniture.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LevelText {
    furni_source: i32,
    quantifier: i32,
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
}

/// The text of one about how high furniture is.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct HighText {
    comparison: i32,
    altitude: Option<Typed>,
    furni_source: i32,
    quantifier: i32,
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
}

/// The text of one about how much one sees of furniture.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SeenText {
    opacity: i32,
    comparison: i32,
    furni_source: i32,
    #[serde(deserialize_with = "those_there")]
    furni_ids: Vec<i32>,
}

/// The text of one about the state of what is around it.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct BesideText {
    state: Option<Typed>,
    #[serde(deserialize_with = "those_there")]
    furni: Vec<i32>,
}

/// The text of one about people on furniture that is in a state.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct UnderText {
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
    furni_source: i32,
    user_source: i32,
    quantifier: i32,
    required_state: Option<Typed>,
}

/// A text, for which a number does as well.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum Typed {
    Text(String),
    Number(serde_json::Number),
    Tick(bool),
}

impl From<String> for Typed {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

/// What was typed, or nothing.
fn text(typed: Option<Typed>) -> String {
    match typed {
        Some(Typed::Text(text)) => text,
        Some(Typed::Number(number)) => number.to_string(),
        Some(Typed::Tick(is_ticked)) => is_ticked.to_string(),
        None => String::new(),
    }
}

/// Whether what a box is written down as has fields that are something else in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Condition {
            what: CheckKind::Timing(_) | CheckKind::Place(_),
            ..
        }
    )
}

/// What such a text has in common with those of other boxes, which is nothing. Most of these boxes take one that cannot be
/// made out for one that nobody has set, and two cannot be made out themselves then.
pub(super) fn fields(kind: BoxKind, text: &str) -> serde_json::Result<Text> {
    let is_sound = match kind {
        BoxKind::Condition {
            what: CheckKind::Timing(TimingKind::Dates),
            ..
        } => fields_of::<RangeText>(text).map(drop),
        BoxKind::Condition {
            what: CheckKind::Place(PlaceCheckKind::Seen),
            ..
        } => fields_of::<SeenText>(text).map(drop),
        _ => Ok(()),
    };
    is_sound.map(|()| common(text).unwrap_or_default())
}

fn furni(source: i32) -> FurniSource {
    let source = FurniSource::of(source).filter(|&source| source != FurniSource::SecondPicks);
    source.unwrap_or_default()
}

fn any(quantifier: Quantifier) -> i32 {
    (quantifier == Quantifier::Any).into()
}

/// The numbers of an old text, if there are so many and all of them are numbers.
fn old_numbers<const COUNT: usize>(old: &str) -> Option<[i32; COUNT]> {
    let numbers = old.trim_end_matches('\t').split('\t');
    let numbers: Result<Vec<i32>, _> = numbers.map(str::parse).collect();
    numbers.ok()?.try_into().ok()
}

impl HoursText {
    fn old([hour, minute, second]: [[i32; 3]; 3]) -> Self {
        let ([hour_mode, hour_from, hour_to], [minute_mode, minute_from, minute_to]) =
            (hour, minute);
        let [second_mode, second_from, second_to] = second;
        Self {
            hour_mode,
            hour_from,
            hour_to,
            minute_mode,
            minute_from,
            minute_to,
            second_mode,
            second_from,
            second_to,
            timezone: None,
        }
    }

    fn read(self) -> Hours {
        let sixtieths = |mode, from, to| Span::new(Extent::of(mode), from, to, Hours::SIXTIETHS);
        Hours {
            hour: Span::new(
                Extent::of(self.hour_mode),
                self.hour_from,
                self.hour_to,
                Hours::HOURS,
            ),
            minute: sixtieths(self.minute_mode, self.minute_from, self.minute_to),
            second: sixtieths(self.second_mode, self.second_from, self.second_to),
            zone: self.timezone.as_deref().and_then(zone),
        }
    }

    fn of(hours: &Hours) -> Self {
        let part = |span: Span| [span.extent.number(), span.from.into(), span.to.into()];
        Self {
            timezone: name_of(hours.zone.as_ref()),
            ..Self::old([hours.hour, hours.minute, hours.second].map(part))
        }
    }
}

fn name_of(zone: Option<&Zone>) -> Option<String> {
    zone.map(|zone| zone.name.clone())
}

impl DaysText {
    fn read(self) -> Days {
        let ticked = |number, all| {
            let ticked = Ticked::stored(number, all);
            if self.mask_version >= Some(NONE_IS_NONE) {
                ticked
            } else {
                ticked.or_all(all)
            }
        };
        Days {
            weekdays: ticked(self.weekday_mask, Ticked::WEEK),
            day: Span::new(
                Extent::of(self.day_mode),
                self.day_from,
                self.day_to,
                Days::DAYS,
            ),
            months: ticked(self.month_mask, Ticked::YEAR),
            year: Span::new(
                Extent::of(self.year_mode),
                self.year_from,
                self.year_to,
                Days::YEARS,
            ),
            zone: self.timezone.as_deref().and_then(zone),
        }
    }

    fn of(days: &Days) -> Self {
        Self {
            weekday_mask: days.weekdays.number(),
            day_mode: days.day.extent.number(),
            day_from: days.day.from.into(),
            day_to: days.day.to.into(),
            month_mask: days.months.number(),
            year_mode: days.year.extent.number(),
            year_from: days.year.from.into(),
            year_to: days.year.to.into(),
            timezone: name_of(days.zone.as_ref()),
            mask_version: Some(NONE_IS_NONE),
        }
    }
}

impl Source<'_> {
    pub(super) fn timing(&self, kind: TimingKind) -> Timing {
        match kind {
            TimingKind::Dates => {
                let old = || {
                    let [start_date, end_date] = old_numbers(self.old).unwrap_or_default();
                    RangeText {
                        start_date,
                        end_date,
                    }
                };
                let range = self.sound_fields().unwrap_or_else(old);
                Timing::Dates(DateRange::new(range.start_date, range.end_date))
            }
            TimingKind::Hours => {
                let old = || {
                    let numbers: [i32; 9] = old_numbers(self.old)?;
                    let (parts, _) = numbers.as_chunks::<3>();
                    Some(HoursText::old(parts.try_into().ok()?))
                };
                let hours = self.sound_fields::<HoursText>().or_else(old);
                Timing::Hours(hours.map(HoursText::read).unwrap_or_default())
            }
            TimingKind::Days => {
                let old = || {
                    let [
                        weekday_mask,
                        day_mode,
                        day_from,
                        day_to,
                        months,
                        year,
                        from,
                        to,
                    ] = old_numbers(self.old)?;
                    Some(DaysText {
                        weekday_mask,
                        day_mode,
                        day_from,
                        day_to,
                        month_mask: months,
                        year_mode: year,
                        year_from: from,
                        year_to: to,
                        ..DaysText::default()
                    })
                };
                let days = self.sound_fields::<DaysText>().or_else(old);
                Timing::Days(days.map(DaysText::read).unwrap_or_default())
            }
        }
    }

    pub(super) fn place_check(&self, kind: PlaceCheckKind) -> PlaceCheck {
        self.stored_place(kind)
            .unwrap_or_else(|| PlaceCheck::fresh(kind))
    }

    fn stored_place(&self, kind: PlaceCheckKind) -> Option<PlaceCheck> {
        let picks = |source: i32, ids: Vec<i32>| Picks {
            source: furni(source),
            items: self.present(ids),
        };
        let quantifier = |number: i32| super::quantifier(number == 1);
        Some(match kind {
            PlaceCheckKind::Near => {
                let near: NearText = self.sound_fields()?;
                PlaceCheck::Near {
                    picks: picks(near.furni_source, near.item_ids),
                    comparison: Comparison::of(near.comparison),
                    radius: Radius::typed(&text(near.radius)),
                    quantifier: quantifier(near.quantifier),
                }
            }
            PlaceCheckKind::Level => {
                let level: LevelText = self.sound_fields()?;
                PlaceCheck::Level {
                    picks: picks(level.furni_source, level.item_ids),
                    quantifier: quantifier(level.quantifier),
                }
            }
            PlaceCheckKind::High => {
                let high: HighText = self.sound_fields()?;
                PlaceCheck::High {
                    picks: picks(high.furni_source, high.item_ids),
                    comparison: Comparison::of(high.comparison),
                    hundredths: hundredths(typed(&text(high.altitude))),
                    quantifier: quantifier(high.quantifier),
                }
            }
            PlaceCheckKind::Seen => {
                let seen: SeenText = self.sound_fields()?;
                PlaceCheck::Seen {
                    picks: picks(seen.furni_source, seen.furni_ids),
                    order: Wealth::order(seen.comparison),
                    opacity: u8::try_from(seen.opacity.clamp(0, 100)).unwrap_or_default(),
                }
            }
            PlaceCheckKind::Beside => {
                let beside: BesideText = self.sound_fields()?;
                PlaceCheck::Beside {
                    items: self.present(beside.furni),
                    state: PlaceCheck::state(&text(beside.state)),
                }
            }
            PlaceCheckKind::Under => {
                let under: UnderText = self.sound_fields()?;
                let mut picks = picks(under.furni_source, under.item_ids);
                if picks.source == FurniSource::Trigger && !picks.items.is_empty() {
                    picks.source = FurniSource::Picked;
                }
                PlaceCheck::Under {
                    picks,
                    users: UserSource::of(under.user_source).unwrap_or_default(),
                    quantifier: quantifier(under.quantifier),
                    state: PlaceCheck::state(&text(under.required_state)),
                }
            }
        })
    }
}

/// A height that is written down, in hundredths.
fn hundredths(height: f64) -> u16 {
    // It is one to the hundredth already, so this has no more digits than those.
    let digits = format!("{:.2}", height.min(80.0)).replace('.', "");
    let hundredths = digits.parse().unwrap_or_default();
    Lift::new(LiftWay::To, hundredths).hundredths
}

/// The text of such a condition, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let Setup::Condition(condition) = setup else {
        return None;
    };
    match &condition.check {
        Check::Timing(timing) => Some(write_timing(timing)),
        Check::Place(check) => Some(write_place(check)),
        _ => None,
    }
}

fn write_timing(timing: &Timing) -> serde_json::Result<String> {
    match timing {
        Timing::Dates(range) => serde_json::to_string(&RangeText {
            start_date: range.from(),
            end_date: range.until(),
        }),
        Timing::Hours(hours) => serde_json::to_string(&HoursText::of(hours)),
        Timing::Days(days) => serde_json::to_string(&DaysText::of(days)),
    }
}

fn write_place(check: &PlaceCheck) -> serde_json::Result<String> {
    match check {
        PlaceCheck::Near {
            picks,
            comparison,
            radius,
            quantifier,
        } => serde_json::to_string(&NearText {
            comparison: comparison.number(),
            radius: Some(radius.text().into()),
            furni_source: picks.source.number(),
            quantifier: any(*quantifier),
            item_ids: numbers(&picks.items),
        }),
        PlaceCheck::Level { picks, quantifier } => serde_json::to_string(&LevelText {
            furni_source: picks.source.number(),
            quantifier: any(*quantifier),
            item_ids: numbers(&picks.items),
        }),
        PlaceCheck::High {
            picks,
            comparison,
            hundredths,
            quantifier,
        } => serde_json::to_string(&HighText {
            comparison: comparison.number(),
            altitude: Some((f64::from(*hundredths) / 100.0).to_string().into()),
            furni_source: picks.source.number(),
            quantifier: any(*quantifier),
            item_ids: numbers(&picks.items),
        }),
        PlaceCheck::Seen {
            picks,
            order,
            opacity,
        } => serde_json::to_string(&SeenText {
            opacity: (*opacity).into(),
            comparison: order.on_the_wire(),
            furni_source: picks.source.number(),
            furni_ids: numbers(&picks.items),
        }),
        PlaceCheck::Beside { items, state } => serde_json::to_string(&BesideText {
            state: Some(state.clone().into()),
            furni: numbers(items),
        }),
        PlaceCheck::Under {
            picks,
            users,
            quantifier,
            state,
        } => serde_json::to_string(&UnderText {
            item_ids: numbers(&picks.items),
            furni_source: picks.source.number(),
            user_source: users.number(),
            quantifier: any(*quantifier),
            required_state: Some(state.clone().into()),
        }),
    }
}
