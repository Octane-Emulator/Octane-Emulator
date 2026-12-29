//! What conditions are written down as that ask something about people, or that remember whom they have let by.

use std::fmt;

use polaris_game::furniture::wired::{Action, Comparison};
use polaris_game::furniture::wired::{
    BoxKind, Check, CheckKind, Company, Condition, LevelCheck, Likeness, Once, Order, PersonCheck,
    PersonKind, Quality, Quantifier, Range, Setup, Sorts, Trigger, UserSource,
};
use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::finding::WAVING;
use super::link::those_there;
use super::{Source, Text, quantifier};

/// How levels are compared since there are three ways to. Those before had six.
const LEVEL_FORMAT: i32 = 2;

/// The longest text there is for those who have been let by. More does not fit where it is kept.
const MOST_WRITTEN: usize = 9_000;

/// The text of a condition about a gender or about rights. It was made out of the one for badges, and has a place for one.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct PlainText {
    badge: String,
    user_source: i32,
    quantifier: Option<i32>,
}

/// The text of one about a rank.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RankText {
    rank: i32,
    comparison: i32,
    user_source: i32,
    quantifier: i32,
}

/// The text of one about a group.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct MemberText {
    user_source: i32,
    group_type: i32,
    selected_group_id: i32,
    quantifier: i32,
}

/// The text of one about what people say of themselves.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct MottoText {
    text: String,
    user_source: i32,
    quantifier: Option<i32>,
}

/// The text of one about a tag.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct TaggedText {
    tag: String,
    user_source: i32,
    quantifier: Option<i32>,
}

/// The text of one about a level.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LevelText {
    level: i32,
    comparison: i32,
    user_source: i32,
    quantifier: i32,
    variable_token: String,
    variable_item_id: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<i32>,
}

/// The text of one about how far away people are.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RangeText {
    comparison: i32,
    radius: String,
    user_source: i32,
    quantifier: i32,
}

/// The text of one that looks for people among others.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LikenessText {
    entity_type: i32,
    avatar_mode: i32,
    match_user_source: i32,
    compare_user_source: i32,
    quantifier: i32,
    username: String,
}

/// The text of one that lets everybody by once in a while.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct RestText {
    seconds: i32,
}

/// The text of one that lets everybody by once.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct FirstText {
    #[serde(deserialize_with = "those_there")]
    users: Vec<i32>,
}

/// The text of one that does so once a day.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct DailyText {
    days: Option<Days>,
}

/// Which day each of some people was let by, in the order they were.
#[derive(Debug, Default)]
struct Days(Vec<(i32, i32)>);

impl Serialize for Days {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut days = serializer.serialize_map(Some(self.0.len()))?;
        for (user, day) in &self.0 {
            days.serialize_entry(user, day)?;
        }
        days.end()
    }
}

impl<'de> Deserialize<'de> for Days {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct InOrder;

        impl<'de> Visitor<'de> for InOrder {
            type Value = Days;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("days by the numbers of people")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Days, A::Error> {
                let mut days = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    days.push(entry);
                }
                Ok(Days(days))
            }
        }

        deserializer.deserialize_map(InOrder)
    }
}

/// Whether what a box is written down as has fields that go by other names in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Condition {
            what: CheckKind::Person(kind),
            ..
        } if !matches!(kind, PersonKind::Does)
    )
}

fn users(source: i32) -> UserSource {
    UserSource::of(source).unwrap_or_default()
}

/// Whether something has to be so of all or of any, where that has not always been written down. It was any before.
fn otherwise_any(number: Option<i32>) -> Quantifier {
    quantifier(number.unwrap_or(1) == 1)
}

impl Source<'_> {
    /// Somebody does something.
    pub(super) fn acting(&self) -> Trigger {
        Trigger::Acts(self.action(WAVING))
    }

    /// What people do. Texts that are not in fields say nothing of it.
    pub(super) fn action(&self, usual: i32) -> Action {
        match &self.text {
            Some(text) => super::finding::action(text, usual),
            None => Action::of(usual, None, None),
        }
    }

    pub(super) fn person(&self, kind: PersonKind) -> PersonCheck {
        let old = || self.old.to_owned();
        let (what, source, quantifier) = match kind {
            PersonKind::Gender(_) | PersonKind::Entitled => {
                let text: PlainText = self.own_fields().unwrap_or_default();
                let what = match kind {
                    PersonKind::Gender(gender) => Quality::Gender(gender),
                    _ => Quality::Entitled,
                };
                (what, text.user_source, otherwise_any(text.quantifier))
            }
            PersonKind::Ranked => {
                let text = self.fields_or(RankText {
                    comparison: -1,
                    ..RankText::default()
                });
                let what = Quality::Ranked {
                    order: Quality::order(text.comparison),
                    rank: Quality::rank(text.rank),
                };
                (what, text.user_source, quantifier(text.quantifier == 1))
            }
            PersonKind::Member => {
                // An old one is where the people come from, and nothing else.
                let text = self.own_fields().unwrap_or_else(|| MemberText {
                    user_source: self.old.trim().parse().unwrap_or_default(),
                    ..MemberText::default()
                });
                let what = Quality::Member {
                    is_other: text.group_type == 1,
                    group: text.selected_group_id.max(0),
                };
                (what, text.user_source, quantifier(text.quantifier == 1))
            }
            PersonKind::Motto => {
                let text = self.own_fields().unwrap_or_else(|| MottoText {
                    text: old(),
                    ..MottoText::default()
                });
                let what = Quality::Motto(Quality::motto(&text.text));
                (what, text.user_source, otherwise_any(text.quantifier))
            }
            PersonKind::Tagged => {
                let text = self.own_fields().unwrap_or_else(|| TaggedText {
                    tag: old(),
                    ..TaggedText::default()
                });
                let what = Quality::Tagged(Quality::tag(&text.tag));
                (what, text.user_source, otherwise_any(text.quantifier))
            }
            PersonKind::Level => return self.level(),
            PersonKind::Does => (
                Quality::Does(self.action(WAVING)),
                self.users().number(),
                self.quantifier(),
            ),
            PersonKind::Near => {
                let text = self.fields_or(RangeText {
                    comparison: 1,
                    ..RangeText::default()
                });
                let what = Quality::Near(Range {
                    comparison: Comparison::of(text.comparison),
                    hundredths: Range::typed(&text.radius),
                });
                (what, text.user_source, quantifier(text.quantifier == 1))
            }
            PersonKind::Among => return self.likeness(),
            PersonKind::Dressed => return self.dressed(),
            PersonKind::Rested | PersonKind::First | PersonKind::Daily => {
                return PersonCheck::Once(self.once(kind));
            }
        };
        PersonCheck::Is {
            what,
            users: users(source),
            quantifier,
        }
    }

    fn level(&self) -> PersonCheck {
        let text = self.fields_or(LevelText {
            comparison: 1,
            format: Some(LEVEL_FORMAT),
            ..LevelText::default()
        });
        let (level, order) = if text.format == Some(LEVEL_FORMAT) {
            // One below the first and one above the last only come from "at least" and "at most", see below.
            let order = LevelCheck::order(text.comparison);
            let level = match (order, text.level) {
                (Order::Above, 0) => 0,
                (Order::Below, beyond) if beyond > i32::from(LevelCheck::TOP) => {
                    LevelCheck::TOP + 1
                }
                (_, level) => LevelCheck::level(level),
            };
            (level, order)
        } else {
            let level = LevelCheck::level(text.level);
            match text.comparison {
                0 => (level, Order::Above),
                2 => (level, Order::Same),
                3 => (level + 1, Order::Below),
                4 => (level, Order::Below),
                5 => (level, Order::Other),
                _ => (level.saturating_sub(1), Order::Above),
            }
        };
        PersonCheck::Is {
            what: Quality::Level(LevelCheck {
                level,
                order,
                variable: text.variable_token.trim_matches(|c| c <= ' ').to_owned(),
            }),
            users: users(text.user_source),
            quantifier: quantifier(text.quantifier == 1),
        }
    }

    fn likeness(&self) -> PersonCheck {
        let text: LikenessText = self.own_fields().unwrap_or_default();
        PersonCheck::Among(Likeness {
            users: users(text.match_user_source),
            quantifier: quantifier(text.quantifier == 1),
            sorts: Sorts::of(text.entity_type),
            among: Company::of(text.compare_user_source),
            is_certain: text.avatar_mode == 1,
            name: Likeness::name(&text.username),
        })
    }

    fn once(&self, kind: PersonKind) -> Once {
        match kind {
            PersonKind::First => {
                let text: FirstText = self.own_fields().unwrap_or_default();
                let mut users = Vec::with_capacity(text.users.len());
                for user in text.users {
                    if user > 0 && !users.contains(&user) {
                        users.push(user);
                    }
                }
                Once::First(users)
            }
            PersonKind::Daily => {
                // The order of the days is only in the text itself.
                let text: serde_json::Result<DailyText> = serde_json::from_str(self.all);
                let days = text.ok().and_then(|text| text.days);
                Once::Daily(days.unwrap_or_default().0)
            }
            _ => {
                let text: RestText = self.own_fields().unwrap_or_default();
                Once::Rested(Once::seconds(text.seconds))
            }
        }
    }
}

fn any(quantifier: Quantifier) -> i32 {
    (quantifier == Quantifier::Any).into()
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let check = match setup {
        Setup::Trigger(Trigger::Acts(action)) => {
            return Some(serde_json::to_string(&Text::of_action(*action)));
        }
        Setup::Condition(Condition {
            check: Check::Person(check),
            ..
        }) => check,
        _ => return None,
    };
    Some(match &**check {
        PersonCheck::Is {
            what,
            users,
            quantifier,
        } => write_quality(what, users.number(), any(*quantifier)),
        PersonCheck::Among(likeness) => serde_json::to_string(&LikenessText {
            entity_type: likeness.sorts.number(),
            avatar_mode: likeness.is_certain.into(),
            match_user_source: likeness.users.number(),
            compare_user_source: likeness.among.number(),
            quantifier: any(likeness.quantifier),
            username: likeness.name.clone(),
        }),
        PersonCheck::Dressed { outfit, quantifier } => {
            super::style::write_outfit(outfit, any(*quantifier), 0)
        }
        PersonCheck::Once(once) => write_once(once),
    })
}

fn write_quality(what: &Quality, user_source: i32, quantifier: i32) -> serde_json::Result<String> {
    match what {
        Quality::Gender(_) | Quality::Entitled => serde_json::to_string(&PlainText {
            badge: String::new(),
            user_source,
            quantifier: Some(quantifier),
        }),
        Quality::Ranked { order, rank } => serde_json::to_string(&RankText {
            rank: (*rank).into(),
            comparison: order.on_the_wire(),
            user_source,
            quantifier,
        }),
        Quality::Member { is_other, group } => serde_json::to_string(&MemberText {
            user_source,
            group_type: (*is_other).into(),
            selected_group_id: *group,
            quantifier,
        }),
        Quality::Motto(text) => serde_json::to_string(&MottoText {
            text: text.clone(),
            user_source,
            quantifier: Some(quantifier),
        }),
        Quality::Tagged(tag) => serde_json::to_string(&TaggedText {
            tag: tag.clone(),
            user_source,
            quantifier: Some(quantifier),
        }),
        Quality::Level(check) => {
            // Only one of the six ways there were is none of the three there are.
            let is_old = check.order == Order::Other;
            serde_json::to_string(&LevelText {
                level: check.level.into(),
                comparison: if is_old {
                    check.order.number()
                } else {
                    check.order.on_the_wire()
                },
                user_source,
                quantifier,
                variable_token: check.variable.clone(),
                variable_item_id: check.variable.parse().unwrap_or_default(),
                format: (!is_old).then_some(LEVEL_FORMAT),
            })
        }
        Quality::Does(action) => serde_json::to_string(&Text {
            user_source: Some(user_source),
            quantifier: Some(quantifier),
            ..Text::of_action(*action)
        }),
        Quality::Near(range) => serde_json::to_string(&RangeText {
            comparison: range.comparison.number(),
            radius: range.text(),
            user_source,
            quantifier,
        }),
    }
}

/// Those who have been let by, as many of the last of them as there is room for.
fn write_once(once: &Once) -> serde_json::Result<String> {
    match once {
        Once::Rested(seconds) => serde_json::to_string(&RestText {
            seconds: i32::try_from(*seconds).unwrap_or(i32::MAX),
        }),
        Once::First(users) => fit(users, |users| {
            let users = users.to_vec();
            serde_json::to_string(&FirstText { users })
        }),
        Once::Daily(days) => fit(days, |days| {
            let days = Some(Days(days.to_vec()));
            serde_json::to_string(&DailyText { days })
        }),
    }
}

/// A list as it is written down, without so many of the first as it takes for it to be short enough. As many go at once
/// as are likely to be too many, and then again.
fn fit<T>(
    all: &[T],
    write: impl Fn(&[T]) -> serde_json::Result<String>,
) -> serde_json::Result<String> {
    let mut left = all;
    loop {
        let text = write(left)?;
        let over = text.len().saturating_sub(MOST_WRITTEN);
        if over == 0 || left.is_empty() {
            return Ok(text);
        }
        let share = (left.len() * over)
            .checked_div(text.len())
            .unwrap_or_default();
        left = left.get(share + 1..).unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::{MOST_WRITTEN, write_once};
    use polaris_game::furniture::wired::Once;

    #[test]
    fn those_who_came_first_are_left_out_where_there_is_no_room() {
        let users: Vec<i32> = (100_000..103_000).collect();
        let text = write_once(&Once::First(users)).unwrap_or_default();
        assert!(text.len() <= MOST_WRITTEN && text.len() > MOST_WRITTEN - 100);
        assert!(text.ends_with("102998,102999]}"), "{text}");
    }
}
