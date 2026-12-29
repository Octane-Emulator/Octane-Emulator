//! What extras are written down as that have something written into messages, take what is said apart, or say
//! more about a variable.

use polaris_game::furniture::wired::{
    Address, Calendar, Captions, Catcher, Extra, ExtraKind, Holder, Insert, Ladder, Levels,
    Occasion, OneCell, Picks, Rise, Subject, Variable, Written,
};
use serde::{Deserialize, Serialize};

use super::variable::{furni_source, made, token, users};
use super::{Source, name, numbers};

/// How the text says that something is all there is, or in words.
const ONE: i32 = 1;
const OTHER: i32 = 2;

const fn choice(is_other: bool) -> i32 {
    if is_other { OTHER } else { ONE }
}

/// The text of an extra that writes names or numbers.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct InsertText {
    placeholder_name: String,
    placeholder_type: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    delimiter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    user_source: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    furni_source: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    item_ids: Option<Vec<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target_type: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variable_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variable_item_id: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    display_type: Option<i32>,
    /// Where the number is, if the variable is a table.
    #[serde(skip_serializing_if = "Option::is_none")]
    array_address: Option<Address>,
}

/// The text of one that has what is said be a variable.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct CatcherText {
    variable_token: Option<String>,
    variable_item_id: i32,
    capturer_name: String,
    display_type: i32,
}

/// The text of one that has names for numbers.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct CaptionsText {
    mappings_text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    field_id: Option<i32>,
}

/// The text of one that makes levels of points.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LevelsText {
    mode: i32,
    step_size: i32,
    max_level: i32,
    first_level_xp: i32,
    increase_factor: i32,
    interpolation_text: String,
    /// The variables there are, by number.
    subvariables: Option<Vec<i32>>,
}

impl Default for LevelsText {
    fn default() -> Self {
        let usual = Self::of(&Levels::default());
        Self {
            subvariables: None,
            ..usual
        }
    }
}

/// The text of one that takes times apart.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct CalendarText {
    time_unit: i32,
    subvariable_mask: i32,
    mode: i32,
}

impl Default for CalendarText {
    fn default() -> Self {
        Self::of(Calendar::default())
    }
}

impl Source<'_> {
    /// What an extra writes, of whichever kind.
    pub(super) fn insert(&self, kind: ExtraKind) -> Insert {
        let is_number = kind == ExtraKind::InsertNumber;
        let text = self.own_fields().unwrap_or_else(|| {
            let mut parts = self.old.split('\t').map(ToOwned::to_owned);
            InsertText {
                variable_token: if is_number { parts.next() } else { None },
                placeholder_name: parts.next().unwrap_or_default(),
                delimiter: parts.next(),
                array_address: parts
                    .next()
                    .filter(|cell| !cell.trim().is_empty())
                    .map(|cell| {
                        let cell = serde_json::from_str::<OneCell>(&cell);
                        cell.map(|cell| cell.address).unwrap_or_default()
                    }),
                ..InsertText::default()
            }
        });
        let picks = Picks {
            source: furni_source(text.furni_source.unwrap_or_default()),
            items: self.present(text.item_ids.unwrap_or_default()),
        };
        let users = users(text.user_source.unwrap_or_default());
        let what = match kind {
            ExtraKind::InsertPeople => Written::People(users),
            ExtraKind::InsertFurni => Written::Furni(picks),
            _ => {
                let variable = token(
                    text.variable_token.as_deref(),
                    text.variable_item_id.unwrap_or_default(),
                );
                let holder = Holder::of(text.target_type.unwrap_or_default());
                // One that is there by itself is only told in words if it has any.
                let has_words = match &variable {
                    Some(Variable::BuiltIn(name)) => holder.has_names(name),
                    _ => true,
                };
                Written::Number {
                    what: Subject {
                        variable,
                        holder,
                        furni: picks,
                        users,
                        cell: text.array_address,
                    },
                    in_words: text.display_type == Some(OTHER) && has_words,
                }
            }
        };
        let usual = if is_number {
            Insert::USUALLY_BETWEEN
        } else {
            ""
        };
        Insert {
            name: Insert::stored_name(&text.placeholder_name),
            what,
            is_every: text.placeholder_type == OTHER,
            between: Insert::stored_between(text.delimiter.as_deref().unwrap_or(usual)),
        }
    }

    pub(super) fn catcher(&self) -> Catcher {
        let text = self.own_fields().unwrap_or_else(|| {
            let mut parts = self.old.split('\t');
            CatcherText {
                variable_token: parts.next().map(ToOwned::to_owned),
                capturer_name: parts.next().unwrap_or_default().to_owned(),
                ..CatcherText::default()
            }
        });
        let variable = token(text.variable_token.as_deref(), text.variable_item_id);
        Catcher {
            name: Catcher::name(&text.capturer_name),
            variable: match variable {
                Some(Variable::Made(id)) => Some(id),
                _ => None,
            },
            in_words: text.display_type == OTHER,
        }
    }

    pub(super) fn captions(&self) -> Captions {
        let text = self.own_fields().unwrap_or_else(|| CaptionsText {
            mappings_text: self.old.to_owned(),
            field_id: None,
        });
        Captions::new(&text.mappings_text, text.field_id.unwrap_or_default())
    }

    pub(super) fn levels(&self) -> Levels {
        let Some(text) = self.own_fields::<LevelsText>() else {
            return Levels::listed(self.old);
        };
        let parts = text.subvariables.map_or(Levels::USUAL_PARTS, |parts| {
            let bit = |part: i32| 1_u8.checked_shl(u32::try_from(part).ok()?);
            parts
                .into_iter()
                .filter_map(bit)
                .fold(0, |all, bit| all | bit)
        });
        let ladder = Ladder {
            rise: Rise::of(text.mode),
            step: text.step_size,
            most: text.max_level,
            first: text.first_level_xp,
            growth: text.increase_factor,
            list: text.interpolation_text,
        };
        Levels::new(ladder, parts)
    }

    pub(super) fn calendar(&self) -> Calendar {
        let text = self.own_fields().unwrap_or_else(|| {
            let usual = CalendarText::default();
            CalendarText {
                time_unit: self.old.parse().unwrap_or(usual.time_unit),
                ..usual
            }
        });
        let occasion = Occasion::of(text.mode);
        Calendar::new(occasion, text.subvariable_mask, text.time_unit)
    }
}

/// The text of such an extra, or nothing if it is another.
pub(super) fn write(extra: &Extra) -> Option<serde_json::Result<String>> {
    Some(match extra {
        Extra::Insert(insert) => serde_json::to_string(&InsertText::of(insert)),
        Extra::Catch(catcher) => serde_json::to_string(&CatcherText::of(catcher)),
        Extra::Captions(captions) => serde_json::to_string(&CaptionsText {
            mappings_text: captions.text().to_owned(),
            field_id: Some(captions.column()).filter(|&column| column != 0),
        }),
        Extra::Levels(levels) => serde_json::to_string(&LevelsText::of(levels)),
        Extra::Calendar(calendar) => serde_json::to_string(&CalendarText::of(*calendar)),
        _ => return None,
    })
}

impl InsertText {
    fn of(insert: &Insert) -> Self {
        let text = Self {
            placeholder_name: insert.name.clone(),
            placeholder_type: choice(insert.is_every),
            delimiter: Some(insert.between.clone()),
            ..Self::default()
        };
        match &insert.what {
            Written::People(users) => Self {
                user_source: Some(users.number()),
                ..text
            },
            Written::Furni(picks) => Self {
                furni_source: Some(picks.source.number()),
                item_ids: Some(numbers(&picks.items)),
                ..text
            },
            Written::Number { what, in_words } => Self {
                user_source: Some(what.users.number()),
                furni_source: Some(what.furni.source.number()),
                item_ids: Some(numbers(&what.furni.items)),
                target_type: Some(what.holder.number()),
                variable_token: Some(name(what.variable.as_ref())),
                variable_item_id: Some(made(what.variable.as_ref())),
                display_type: Some(choice(*in_words)),
                array_address: what.cell.clone(),
                ..text
            },
        }
    }
}

impl CatcherText {
    fn of(catcher: &Catcher) -> Self {
        let variable = catcher.variable.map(Variable::Made);
        Self {
            variable_token: Some(name(variable.as_ref())),
            variable_item_id: made(variable.as_ref()),
            capturer_name: catcher.name.clone(),
            display_type: choice(catcher.in_words),
        }
    }
}

impl LevelsText {
    fn of(levels: &Levels) -> Self {
        let ladder = levels.ladder();
        let parts = (0..8).filter(|part| levels.parts() & (1 << part) != 0);
        Self {
            mode: ladder.rise.number(),
            step_size: ladder.step,
            max_level: ladder.most,
            first_level_xp: ladder.first,
            increase_factor: ladder.growth,
            interpolation_text: ladder.list.clone(),
            subvariables: Some(parts.collect()),
        }
    }
}

impl CalendarText {
    fn of(calendar: Calendar) -> Self {
        Self {
            time_unit: calendar.unit(),
            subvariable_mask: calendar.parts(),
            mode: calendar.occasion().number(),
        }
    }
}
