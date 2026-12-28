//! What boxes are written down as that send something through Links, or have something come out of them.

use polaris_game::ItemId;
use polaris_game::furniture::Nature;
use polaris_game::furniture::wired::{
    BoxKind, Deed, EffectKind, Extra, ExtraKind, Frame, FurniSource, Holder, Intake, Letter, Picks,
    Row, Setup, Speaker, Subject, Taken, Trigger, TriggerKind, Variable, Worth,
};
use serde::{Deserialize, Deserializer, Serialize};

use super::variable::{made, users};
use super::{Source, Text, name, numbers};

/// How the text says that something is a variable, and not written into messages.
const VARIABLE: i32 = 1;

/// The text of an effect that sends a message.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LetterText {
    delay: i32,
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
    endpoint_source: i32,
    source: i32,
    message: String,
}

/// The text of one that sends a frame.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct FrameText {
    delay: i32,
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
    endpoint_source: i32,
    rows: Vec<Option<RowText>>,
    #[serde(deserialize_with = "those_there")]
    secondary_ids: Vec<i32>,
}

/// A row of that.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RowText {
    key: Option<String>,
    mode: i32,
    literal: i32,
    target: i32,
    text: Option<String>,
    variable_id: Option<String>,
    furni_source: i32,
    user_source: i32,
}

/// The text of a trigger that waits for messages.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LinksText {
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
}

/// The text of one that waits for frames.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct IntakeText {
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
    rows: Vec<Option<TakenText>>,
}

/// What it takes out of one.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct TakenText {
    key: Option<String>,
    kind: i32,
    placeholder: Option<String>,
    variable_id: i32,
}

/// The text of an extra that has others send through more Links.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SpeakerText {
    #[serde(default, deserialize_with = "those_there")]
    item_ids: Vec<i32>,
    #[serde(default)]
    message: bool,
    #[serde(default)]
    dataframe: bool,
}

/// One that cannot be read is as if nobody had set it. In one that can be, what is left out is not so.
impl Default for SpeakerText {
    fn default() -> Self {
        Self {
            item_ids: Vec::new(),
            message: true,
            dataframe: true,
        }
    }
}

/// A list of numbers without the gaps there are in it.
pub(super) fn those_there<'de, D: Deserializer<'de>>(source: D) -> Result<Vec<i32>, D::Error> {
    let numbers = Vec::<Option<i32>>::deserialize(source)?;
    Ok(numbers.into_iter().flatten().collect())
}

/// Whether what a box is written down as has fields that are something else in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Trigger(TriggerKind::Message | TriggerKind::Frame)
            | BoxKind::Effect(EffectKind::Message | EffectKind::Frame)
            | BoxKind::Extra(ExtraKind::Speaker)
    )
}

/// What such a text has in common with those of other boxes, which is how long an effect waits.
pub(super) fn common(text: &str) -> serde_json::Result<Text> {
    #[derive(Deserialize)]
    struct Common {
        delay: Option<i32>,
    }
    let common: Common = serde_json::from_str(text)?;
    Ok(Text {
        delay: common.delay,
        ..Text::default()
    })
}

impl Source<'_> {
    /// Those of some furniture that are Links and still there.
    fn links(&self, ids: Vec<i32>) -> Vec<ItemId> {
        let mut links = self.present(ids);
        links.retain(|&id| {
            let link = self.arrangement.floor_item(id);
            link.is_some_and(|link| link.item.definition.kind.nature == Nature::Link)
        });
        links
    }

    fn links_to_send_through(&self, ids: Vec<i32>, source: i32) -> Picks {
        Picks {
            source: match FurniSource::of(source) {
                Some(FurniSource::Selector) => FurniSource::Selector,
                _ => FurniSource::Picked,
            },
            items: self.links(ids),
        }
    }

    pub(super) fn letter(&self) -> Letter {
        let text: LetterText = self.own_fields().unwrap_or_default();
        Letter {
            links: self.links_to_send_through(text.item_ids, text.endpoint_source),
            text: Letter::stored(&text.message),
            is_typed: text.source == 1,
        }
    }

    pub(super) fn frame(&self) -> Frame {
        let text: FrameText = self.own_fields().unwrap_or_default();
        Frame {
            links: self.links_to_send_through(text.item_ids, text.endpoint_source),
            rows: Frame::stored(
                text.rows
                    .into_iter()
                    .flatten()
                    .filter_map(RowText::into_row),
            ),
            furni: self.present(text.secondary_ids),
        }
    }

    pub(super) fn letter_box(&self) -> Vec<ItemId> {
        let text: LinksText = self.own_fields().unwrap_or_default();
        self.links(text.item_ids)
    }

    pub(super) fn intake(&self) -> Intake {
        let text: IntakeText = self.own_fields().unwrap_or_default();
        let rows = text.rows.into_iter().flatten().filter_map(|row| {
            let variable = (row.variable_id > 0).then(|| ItemId::new(row.variable_id));
            Some(Taken {
                key: row.key?,
                is_variable: row.kind == VARIABLE,
                place: row.placeholder.unwrap_or_default(),
                variable,
            })
        });
        Intake {
            links: self.links(text.item_ids),
            rows: Intake::stored(rows),
        }
    }

    pub(super) fn speaker(&self) -> Speaker {
        let text: Option<SpeakerText> = self.own_fields();
        text.map_or_else(Speaker::default, |text| Speaker {
            links: self.links(text.item_ids),
            messages: text.message,
            frames: text.dataframe,
        })
    }
}

impl RowText {
    fn into_row(self) -> Option<Row> {
        let text = self.text.unwrap_or_default();
        let holder = Holder::sent(self.target);
        let source = match FurniSource::of(self.furni_source) {
            Some(FurniSource::Picked) | None => FurniSource::Trigger,
            Some(source) => source,
        };
        Some(Row {
            key: self.key?,
            worth: Worth::of(self.mode.clamp(0, 3), &text)?,
            number: self.literal,
            what: Subject {
                variable: Variable::stored(&self.variable_id.unwrap_or_default()),
                holder,
                furni: Picks {
                    source,
                    items: Vec::new(),
                },
                users: users(self.user_source),
                cell: None,
            },
        })
    }

    fn of(row: &Row) -> Self {
        Self {
            key: Some(row.key.clone()),
            mode: row.worth.number(),
            literal: row.number,
            target: row.what.holder.on_the_wire(),
            text: Some(row.worth.text().to_owned()),
            variable_id: Some(name(row.what.variable.as_ref())),
            furni_source: row.what.furni.source.number(),
            user_source: row.what.users.number(),
        }
    }
}

impl TakenText {
    fn of(row: &Taken) -> Self {
        Self {
            key: Some(row.key.clone()),
            kind: row.is_variable.into(),
            placeholder: Some(row.place.clone()),
            variable_id: made(row.variable.map(Variable::Made).as_ref()),
        }
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    Some(match setup {
        Setup::Trigger(Trigger::Message(links)) => serde_json::to_string(&LinksText {
            item_ids: numbers(links),
        }),
        Setup::Trigger(Trigger::Frame(intake)) => serde_json::to_string(&IntakeText {
            item_ids: numbers(&intake.links),
            rows: intake.rows.iter().map(TakenText::of).map(Some).collect(),
        }),
        Setup::Effect(effect) => match &effect.deed {
            Deed::Message(letter) => serde_json::to_string(&LetterText {
                delay: effect.delay.number(),
                item_ids: numbers(&letter.links.items),
                endpoint_source: letter.links.source.number(),
                source: letter.is_typed.into(),
                message: letter.text.clone(),
            }),
            Deed::Frame(frame) => serde_json::to_string(&FrameText {
                delay: effect.delay.number(),
                item_ids: numbers(&frame.links.items),
                endpoint_source: frame.links.source.number(),
                rows: frame.rows.iter().map(RowText::of).map(Some).collect(),
                secondary_ids: numbers(&frame.furni),
            }),
            _ => return None,
        },
        Setup::Extra(Extra::Speaker(speaker)) => serde_json::to_string(&SpeakerText {
            item_ids: numbers(&speaker.links),
            message: speaker.messages,
            dataframe: speaker.frames,
        }),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{FrameText, SpeakerText};

    #[test]
    fn gaps_in_a_list_are_left_out() {
        let text = r#"{"itemIds":[null,5,null,6],"secondaryIds":[null]}"#;
        let frame: serde_json::Result<FrameText> = serde_json::from_str(text);
        let lists = frame.map(|frame| (frame.item_ids, frame.secondary_ids));
        assert_eq!(lists.ok(), Some((vec![5, 6], Vec::new())));
    }

    #[test]
    fn a_speaker_speaks_for_what_its_text_says_and_for_all_without_one() {
        let ticks = |speaker: SpeakerText| (speaker.message, speaker.dataframe);
        let half: serde_json::Result<SpeakerText> = serde_json::from_str(r#"{"message":true}"#);
        assert_eq!(half.map(ticks).ok(), Some((true, false)));
        assert_eq!(ticks(SpeakerText::default()), (true, true));
    }
}
