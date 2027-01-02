//! What boxes are set to, as the database has it.
//!
//! It is the text the reference implementation writes, so a hotel keeps its rooms the way they are and
//! can go back. Every box has a few of the fields of one `Text`. Older hotels have other texts still,
//! with only separators between numbers, which are read but never written.
//!
//! Whatever is wrong in one text is wrong with that box alone: what cannot be made out is as it is on
//! a box that nobody has set.

mod alias;
mod approach;
mod bot;
mod chest;
mod contract;
mod directive;
mod film;
mod finding;
mod game;
mod gauge;
mod gift;
mod happening;
mod label;
mod leaderboard;
mod link;
mod log;
mod look;
mod media;
mod menu;
mod official;
mod person;
mod place;
mod progress;
mod pushing;
mod shared;
mod signal;
mod style;
mod supply;
mod table;
mod treat;
mod variable;
mod window;
mod wording;

pub(crate) use leaderboard::keys;

use octane_game::furniture::Arrangement;
use octane_game::furniture::wired::{
    Aspects, Beat, Bidding, BoxKind, Check, CheckKind, Condition, Course, Curve, Deed, Delay,
    Detour, Directive, DirectiveKind, Effect, EffectKind, Extra, ExtraKind, Flock, Freeze,
    FurniSource, Heading, Holder, Keyword, Lift, LiftWay, Looks, Matching, MediaKind, Message,
    Patrol, Physics, Picks, PlayKind, Push, Quantifier, Reach, Resume, Rule, SelectorKind, Setup,
    Shape, Snapshot, SupplyKind, Tally, Throw, Treat, TreatKind, Trigger, TriggerKind, TuningKind,
    Turn, UserSource, Variable, Watch,
};
use octane_game::{Direction, ItemId};
use serde::{Deserialize, Serialize};

/// The longest a delay may be that is in the database already, in half seconds.
const LONGEST_DELAY: i32 = 3_600;

/// The same for an effect that gives a variable, or does something with tables.
const LONGEST_GIVING: i32 = 120;

/// The longest delay that very old texts have for some of the effects.
const LONGEST_OLD_DELAY: i32 = 20;

/// The form of the text of a throw that is written. Those before it had some of it in another order.
const THROW_VERSION: i32 = 3;

/// How much of the state of some furniture is compared, in characters.
const STATE_LENGTH: usize = 512;

/// What the directions are called, beginning with north and going round to the right.
const DIRECTIONS: [&str; 8] = [
    "NORTH",
    "NORTH_EAST",
    "EAST",
    "SOUTH_EAST",
    "SOUTH",
    "SOUTH_WEST",
    "WEST",
    "NORTH_WEST",
];

/// All the fields there are. Each box has its own few.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Text {
    #[serde(skip_serializing_if = "Option::is_none")]
    delay: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    item_ids: Option<Vec<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    furni_source: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    user_source: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quantifier: Option<i32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    hide_message: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    owner_only: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    match_mode: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trigger_mode: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    each_step: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    snapshots: Option<Vec<Watched>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    repeat_time: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    execute_time: Option<i32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    toggle_type: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fast_teleport: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    visibility_selection: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bubble_style: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bubble_width_override: Option<i32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    all: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    position: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    direction: Option<Facing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    altitude: Option<Height>,
    #[serde(skip_serializing_if = "Option::is_none")]
    settings: Option<Vec<Was>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cycles: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lower_limit: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    upper_limit: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    primary_item_ids: Option<Vec<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    secondary_item_ids: Option<Vec<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    compare_furni_source: Option<i32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pick_amount: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    skip_executions: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    evaluation_mode: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    compare_value: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_executions: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    time_window_ms: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_ms: Option<i32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    rotation: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    spacing: Option<i32>,
    #[serde(rename = "start_direction", skip_serializing_if = "Option::is_none")]
    start_direction: Option<String>,
    #[serde(rename = "blocked_action", skip_serializing_if = "Option::is_none")]
    blocked_action: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    items: Option<Vec<Was>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    block_on_user_collision: Option<bool>,

    #[serde(skip_serializing_if = "Option::is_none")]
    operator: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    horizontal_direction: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    horizontal_distance: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    vertical_direction: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    vertical_distance: Option<i32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    carry_mode: Option<i32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    keep_altitude: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    move_through_furni: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    move_through_users: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    block_by_furni: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    move_through_furni_source: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    block_by_furni_source: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    move_through_users_source: Option<i32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    target_is_user: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    offset_x: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    offset_y: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target_furni_source: Option<i32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    curve_type: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    intensity: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    strength: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    strength_mode: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variable_target: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variable_user_source: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variable_furni_source: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variable_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variable_furni_ids: Option<Vec<i32>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<Vec<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    time_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    distance_token: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    filter_existing: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    invert: Option<bool>,

    #[serde(skip_serializing_if = "Option::is_none")]
    root_x: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    root_y: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    width: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    height: Option<i32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    source_type: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    match_state: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    picked_furni_ids: Option<Vec<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target_offset_x: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target_offset_y: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tile_offsets: Option<Vec<Vec<i32>>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    comparison: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    selection_type: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    entity_type: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    team_type: Option<i32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    action_ids: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    selected_action: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sign_filter_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sign_id: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dance_filter_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dance_id: Option<i32>,

    #[serde(rename = "namesText", skip_serializing_if = "Option::is_none")]
    names: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hand_item_id: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    group_type: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    selected_group_id: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    intersect: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pick_count: Option<i32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    quantity: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_group: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount_from_variable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount_target: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount_variable_id: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    random_pick: Option<bool>,

    #[serde(skip_serializing_if = "Option::is_none")]
    channel: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    antenna_source: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    forward_item_ids: Option<Vec<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    furni_forward: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    user_forward: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    signal_per_furni: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    signal_per_user: Option<bool>,

    #[serde(skip_serializing_if = "Option::is_none")]
    movement_direction: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rotation_direction: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tile_count: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    effect_id: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cancel_on_teleport: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    walk_mode: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target_item_ids: Option<Vec<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    move_source: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target_source: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    direction_mask: Option<i32>,
}

/// Two boxes have a field of this name: whether it matters which way furniture faces, and which way it
/// is moved.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(untagged)]
enum Facing {
    Matters(bool),
    Way(i32),
}

/// Two boxes have a field of this name as well: whether it matters how high furniture is, and how high it
/// is put.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum Height {
    Matters(bool),
    Text(String),
}

/// Furniture whose state is watched, and the state it was in.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Watched {
    item_id: i32,
    state: Option<String>,
}

/// How some furniture was, or where it is going.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Was {
    item_id: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<String>,
    rotation: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    direction: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    x: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    y: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    z: Option<f64>,
    #[serde(rename = "wallPosition", skip_serializing_if = "Option::is_none")]
    wall: Option<String>,
}

/// What a box of some kind is set to that has this text, in a room with this furniture. It is nothing
/// if nobody has set it, or if the text cannot be read.
#[must_use]
pub fn read(kind: BoxKind, text: &str, arrangement: &Arrangement) -> Option<Setup> {
    let is_broken = |text| {
        game::is_broken(kind, text) || progress::is_broken(kind, text) || log::is_broken(kind, text)
    };
    if text.is_empty() || (!text.starts_with('{') && is_broken(text)) {
        return None;
    }
    let source = Source {
        // One that is broken is not one of the older kind either.
        old: if text.starts_with('{') { "" } else { text },
        all: text,
        text: text
            .starts_with('{')
            .then(|| {
                if shared::has_own_text(kind) {
                    Ok(Text::default())
                } else if progress::has_own_text(kind) {
                    progress::common(kind, text)
                } else if game::has_own_text(kind) {
                    game::fields(kind, text)
                } else if place::has_own_text(kind) {
                    place::fields(kind, text)
                } else if look::has_own_text(kind) {
                    look::fields(kind, text)
                } else if link::has_own_text(kind)
                    || bot::has_own_text(kind)
                    || gift::has_own_text(kind)
                    || log::has_own_text(kind)
                    || chest::has_own_text(kind)
                    || contract::has_own_text(kind)
                    || leaderboard::has_own_text(kind)
                    || supply::has_own_text(kind)
                    || media::has_own_text(kind)
                    || treat::has_own_text(kind)
                    || approach::has_own_text(kind)
                    || person::has_own_text(kind)
                    || style::has_own_text(kind)
                    || happening::has_own_text(kind)
                    || directive::has_own_text(kind)
                    || menu::has_own_text(kind)
                    || film::has_own_text(kind)
                    || window::has_own_text(kind)
                    || label::has_own_text(kind)
                {
                    link::common(text)
                } else {
                    serde_json::from_str(text)
                }
            })
            .transpose()
            .inspect_err(|error| tracing::warn!(%error, ?kind, "a wired box cannot be read"))
            .ok()?,
        arrangement,
    };
    Some(match kind {
        BoxKind::Trigger(kind) => Setup::Trigger(source.trigger(kind)),
        BoxKind::Effect(kind) => Setup::Effect(source.effect(kind)),
        BoxKind::Condition { what, is_negated } => Setup::Condition(Condition {
            is_negated,
            check: source.check(what, is_negated),
        }),
        BoxKind::Extra(kind) => Setup::Extra(source.extra(kind)),
        BoxKind::Selector(SelectorKind::FurniHaving) => {
            Setup::Selector(source.having(Holder::Furni))
        }
        BoxKind::Selector(SelectorKind::PeopleHaving) => {
            Setup::Selector(source.having(Holder::User))
        }
        BoxKind::Selector(kind) => Setup::Selector(source.selector(kind)),
        BoxKind::Maker(holder) => Setup::Maker(source.maker(holder)?),
        BoxKind::Reference => Setup::Reference(source.reference()),
        BoxKind::Echo => Setup::Echo(source.echo()),
        BoxKind::Pointer => Setup::Pointer(source.pointer()),
        BoxKind::Pursuit(aim) => Setup::Pursuit(source.pursuit(aim)),
    })
}

/// The text of what a box is set to.
#[must_use]
pub fn write(setup: &Setup) -> String {
    // There is nothing to set on these.
    if matches!(
        setup,
        Setup::Trigger(Trigger::Collides)
            | Setup::Condition(Condition {
                check: Check::MovesFit,
                ..
            })
    ) {
        return String::new();
    }
    if let Some(text) = variable::write(setup) {
        return text;
    }
    if let Some(text) = table::write(setup) {
        return text;
    }
    let own = link::write(setup).or_else(|| shared::write(setup));
    let own = own.or_else(|| alias::write(setup));
    let own = own.or_else(|| gauge::write(setup));
    let own = own.or_else(|| gift::write(setup));
    let own = own.or_else(|| log::write(setup));
    let own = own.or_else(|| chest::write(setup));
    let own = own.or_else(|| contract::write(setup));
    let own = own.or_else(|| game::write(setup));
    let own = own.or_else(|| leaderboard::write(setup));
    let own = own.or_else(|| supply::write(setup));
    let own = own.or_else(|| media::write(setup));
    let own = own.or_else(|| treat::write(setup));
    let own = own.or_else(|| approach::write(setup));
    let own = own.or_else(|| progress::write(setup));
    let own = own.or_else(|| place::write(setup));
    let own = own.or_else(|| look::write(setup));
    let own = own.or_else(|| person::write(setup));
    let own = own.or_else(|| style::write(setup));
    let own = own.or_else(|| happening::write(setup));
    let own = own.or_else(|| directive::write(setup));
    let own = own.or_else(|| menu::write(setup));
    let own = own.or_else(|| film::write(setup));
    let own = own.or_else(|| window::write(setup));
    let own = own.or_else(|| label::write(setup));
    if let Some(text) = own.or_else(|| bot::write(setup)) {
        return text.unwrap_or_default();
    }
    let text = match setup {
        Setup::Trigger(trigger) => Text::of_trigger(trigger),
        Setup::Effect(effect) => Text {
            delay: Some(effect.delay.number()),
            ..Text::of_deed(&effect.deed)
        },
        Setup::Condition(condition) => Text::of_check(&condition.check),
        Setup::Extra(extra) => Text::of_extra(extra),
        Setup::Selector(selector) => Text::of_selector(selector),
        Setup::Maker(_)
        | Setup::Reference(_)
        | Setup::Echo(_)
        | Setup::Pointer(_)
        | Setup::Pursuit(_) => {
            return String::new();
        }
    };
    serde_json::to_string(&text).unwrap_or_default()
}

/// The text of one box, of either kind.
struct Source<'a> {
    /// The fields of a text that has any.
    text: Option<Text>,
    /// All of one that has none.
    old: &'a str,
    /// All of it, whichever it is.
    all: &'a str,
    arrangement: &'a Arrangement,
}

impl Source<'_> {
    /// A field, if there are any.
    fn field<T: Clone>(&self, field: impl Fn(&Text) -> &Option<T>) -> Option<T> {
        self.text.as_ref().and_then(|text| field(text).clone())
    }

    fn is_ticked(&self, field: impl Fn(&Text) -> &Option<bool>) -> bool {
        self.field(field).unwrap_or_default()
    }

    fn state(&self, id: ItemId) -> Option<&str> {
        let floor = self.arrangement.floor_item(id).map(|item| &item.item);
        let item = floor.or_else(|| self.arrangement.wall_item(id).map(|item| &item.item))?;
        Some(&item.state)
    }

    /// The furniture with these numbers that is still there, each piece once.
    fn present(&self, ids: impl IntoIterator<Item = i32>) -> Vec<ItemId> {
        let mut items = Vec::new();
        for id in ids.into_iter().map(ItemId::new) {
            if self.state(id).is_some() && !items.contains(&id) {
                items.push(id);
            }
        }
        items
    }

    /// The furniture that is there with the numbers in an old text, whatever is between them.
    fn present_in(&self, old: &str) -> Vec<ItemId> {
        let ids = old.split([';', ':', '\t']);
        self.present(ids.filter_map(|id| id.parse().ok()))
    }

    /// The furniture a box is about, of what is there. Old texts have it as `ids`.
    fn picks(&self, ids: &str) -> Picks {
        let items = match self.field(|text| &text.item_ids) {
            Some(ids) => self.present(ids),
            None => self.present_in(ids),
        };
        let source = match self.furni_source() {
            FurniSource::Trigger if !items.is_empty() => FurniSource::Picked,
            source => source,
        };
        Picks { source, items }
    }

    /// The furniture an effect is about that goes by where that is said to come from, whatever was picked
    /// for it. There are no old texts for those.
    fn plain_picks(&self) -> Picks {
        Picks {
            source: self.furni_source(),
            items: self.present(self.field(|text| &text.item_ids).unwrap_or_default()),
        }
    }

    fn furni_source(&self) -> FurniSource {
        self.field(|text| &text.furni_source)
            .and_then(FurniSource::of)
            .filter(|&source| source != FurniSource::SecondPicks)
            .unwrap_or_default()
    }

    fn users(&self) -> UserSource {
        self.field(|text| &text.user_source)
            .and_then(UserSource::of)
            .unwrap_or_default()
    }

    fn quantifier(&self) -> Quantifier {
        quantifier(self.field(|text| &text.quantifier) == Some(1))
    }

    /// Where the furniture comes from that a trigger is about.
    fn trigger_source(&self) -> FurniSource {
        match self.furni_source() {
            source @ (FurniSource::Picked | FurniSource::Selector) => source,
            _ => FurniSource::Trigger,
        }
    }

    /// What old texts have as the third of the parts that make up a trigger.
    fn third_part(&self) -> &str {
        self.old.split(':').nth(2).unwrap_or_default()
    }

    fn trigger_picks(&self) -> Picks {
        if self.text.is_none() {
            return self.picks(self.third_part());
        }
        // One that says to be about what set it off is, whatever is picked for it.
        Picks {
            source: self.trigger_source(),
            ..self.picks("")
        }
    }

    fn watch(&self) -> Watch {
        let recorded = self
            .field_ref(|text| text.snapshots.as_deref())
            .unwrap_or_default();
        let states: Vec<(ItemId, String)> = if recorded.is_empty() {
            let items = self.picks(self.third_part()).items.into_iter();
            items
                .filter_map(|id| Some((id, self.state(id)?.to_owned())))
                .collect()
        } else {
            recorded
                .iter()
                .map(|item| (ItemId::new(item.item_id), item))
                .filter(|(id, _)| self.state(*id).is_some())
                .map(|(id, item)| (id, item.state.clone().unwrap_or_default()))
                .collect()
        };
        Watch {
            only_saved: self.field(|text| &text.trigger_mode) == Some(1),
            source: match self.trigger_source() {
                FurniSource::Trigger if !states.is_empty() => FurniSource::Picked,
                source => source,
            },
            states,
        }
    }

    fn field_ref<T: ?Sized>(&self, field: impl Fn(&Text) -> Option<&T>) -> Option<&T> {
        self.text.as_ref().and_then(field)
    }

    /// A time that goes by again and again.
    fn every(&self, beat: Beat) -> Trigger {
        let millis = self.field(|text| &text.repeat_time).or(self.old_number());
        let millis = millis.and_then(|millis| u32::try_from(millis).ok());
        let time = millis
            .filter(|&millis| millis >= beat.step())
            .unwrap_or(20 * beat.step());
        Trigger::Every(beat, time.min(beat.longest()))
    }

    /// A time that goes by once.
    fn at(&self, beat: Beat) -> Trigger {
        let stored = self.field(|text| &text.execute_time);
        let millis = stored.or(self.old_number().filter(|&millis| millis != 0));
        let least = if beat == Beat::Long { beat.step() } else { 1 };
        let time = millis
            .and_then(|millis| u32::try_from(millis).ok())
            .filter(|&millis| millis >= least)
            .unwrap_or(20 * beat.step());
        Trigger::At(beat, time.min(beat.longest()))
    }

    fn old_number(&self) -> Option<i32> {
        self.old.parse().ok()
    }

    fn keyword(&self) -> Keyword {
        let old = self.old.split_once('\t');
        let old = old.filter(|(_, key)| !key.is_empty() && !key.contains('\t'));
        Keyword {
            key: self
                .field(|text| &text.key)
                .or_else(|| old.map(|(_, key)| key.to_owned()))
                .unwrap_or_default(),
            matching: match self.field(|text| &text.match_mode) {
                Some(1) => Matching::Whole,
                Some(2) => Matching::Anything,
                _ => Matching::Contains,
            },
            by_owner: self.is_ticked(|text| &text.owner_only)
                || old.is_some_and(|(owner, _)| owner == "1"),
            is_hidden: self.is_ticked(|text| &text.hide_message),
        }
    }

    fn name(&self) -> String {
        self.field(|text| &text.username)
            .unwrap_or_else(|| self.old.to_owned())
    }

    fn trigger(&self, kind: TriggerKind) -> Trigger {
        match kind {
            TriggerKind::Says => Trigger::Says(self.keyword()),
            TriggerKind::WalksOn if self.is_ticked(|text| &text.each_step) => {
                Trigger::StepsOn(self.trigger_picks())
            }
            TriggerKind::WalksOn => Trigger::WalksOn(self.trigger_picks()),
            TriggerKind::WalksOff => Trigger::WalksOff(self.trigger_picks()),
            TriggerKind::Clicks => Trigger::Clicks(self.trigger_picks()),
            TriggerKind::Toggled => Trigger::Toggled(self.watch()),
            TriggerKind::Changed => Trigger::Changed(self.watch()),
            TriggerKind::Every => self.every(Beat::Normal),
            TriggerKind::EveryShort => self.every(Beat::Short),
            TriggerKind::EveryLong => self.every(Beat::Long),
            TriggerKind::At => self.at(Beat::Normal),
            TriggerKind::AtLong => self.at(Beat::Long),
            TriggerKind::Enters => Trigger::Enters(self.name()),
            TriggerKind::Leaves => Trigger::Leaves(self.name()),
            TriggerKind::Collides => Trigger::Collides,
            TriggerKind::BotArrives => self.arrival(),
            TriggerKind::BotMeets => self.meeting(),
            TriggerKind::Signalled => Trigger::Signalled(self.listening()),
            TriggerKind::Varied => Trigger::Varied(self.varied()),
            TriggerKind::Message => Trigger::Message(self.letter_box()),
            TriggerKind::Frame => Trigger::Frame(self.intake()),
            TriggerKind::Dealt | TriggerKind::Undealt => self.dealt(kind == TriggerKind::Undealt),
            TriggerKind::Began
            | TriggerKind::Over
            | TriggerKind::Won
            | TriggerKind::Lost
            | TriggerKind::Scored
            | TriggerKind::Ticked => self.game_trigger(kind),
            TriggerKind::Acts => self.acting(),
            TriggerKind::Happens(kind) => Trigger::Happens(self.happening(kind)),
        }
    }

    /// The two parts of an old text about an effect: how long it waits, and all the rest.
    fn old_effect(&self) -> (&str, &str) {
        self.old.split_once('\t').unwrap_or((self.old, ""))
    }

    fn delay(&self, kind: EffectKind) -> Delay {
        let (delay, rest) = self.old_effect();
        let (old, longest) = match kind {
            // There are no old texts for these.
            EffectKind::Shift
            | EffectKind::Raise
            | EffectKind::MoveTogether
            | EffectKind::StepTogether
            | EffectKind::Signal
            | EffectKind::SignalOtherwise
            | EffectKind::Push
            | EffectKind::PushFar
            | EffectKind::Freeze
            | EffectKind::Thaw
            | EffectKind::Give
            | EffectKind::Take
            | EffectKind::Change
            | EffectKind::Tabulate
            | EffectKind::Message
            | EffectKind::Pay(_)
            | EffectKind::Deal
            | EffectKind::Rescind
            | EffectKind::Supply(_)
            | EffectKind::Media(_)
            | EffectKind::Approach(_)
            | EffectKind::Treat(TreatKind::Dress | TreatKind::Open | TreatKind::SendOff)
            | EffectKind::Enrol(_)
            | EffectKind::Look(_)
            | EffectKind::Tune(_)
            | EffectKind::Film(_)
            | EffectKind::Window { .. }
            | EffectKind::Frame => ("", 0),
            EffectKind::Progress(kind) => (progress::old_delay(kind, self.old), LONGEST_DELAY),
            EffectKind::Cue(kind) => (bot::old_delay(kind, self.old), LONGEST_DELAY),
            EffectKind::Grant(_) | EffectKind::Raffle => {
                (gift::old_delay(kind, self.old), LONGEST_DELAY)
            }
            EffectKind::Play(kind) => (game::old_delay(kind, self.old), LONGEST_DELAY),
            EffectKind::Style(kind) => (style::old_delay(kind, self.old), LONGEST_DELAY),
            EffectKind::Direct(DirectiveKind::Audience) => return Delay::default(),
            EffectKind::Direct(kind) => (directive::old_delay(kind, self.old), LONGEST_DELAY),
            EffectKind::Note | EffectKind::NoteOtherwise => {
                (log::old_delay(self.old), LONGEST_DELAY)
            }
            // These were their delay and nothing else.
            EffectKind::ResetTimers | EffectKind::Dim => (self.old, LONGEST_DELAY),
            // These were nothing without something to say.
            EffectKind::Say | EffectKind::SayOtherwise | EffectKind::Treat(_)
                if rest.is_empty() =>
            {
                ("", 0)
            }
            EffectKind::Toggle | EffectKind::Teleport | EffectKind::WalkTo => {
                (delay, LONGEST_OLD_DELAY)
            }
            // These cannot be made out at all with more around it.
            EffectKind::Sit | EffectKind::LieDown | EffectKind::Hurry
                if delay.parse::<i32>().is_err() =>
            {
                ("", 0)
            }
            // These had it at the end.
            EffectKind::Restore => {
                let delay = self.old.split(':').nth(5);
                (delay.unwrap_or_default(), LONGEST_DELAY)
            }
            // This has it at the beginning, if there is anything else.
            EffectKind::Patrol if self.old.split('\t').count() < 4 => ("", LONGEST_DELAY),
            EffectKind::Move | EffectKind::Join => {
                let delay = self.old_way().map(|(_, delay, _)| delay);
                (delay.unwrap_or_default(), LONGEST_DELAY)
            }
            _ => (delay, LONGEST_DELAY),
        };
        let old = old.trim().parse::<i32>().ok();
        let old = old.map(|delay| delay.clamp(0, longest));
        let delay = self.field(|text| &text.delay).or(old).unwrap_or_default();
        let is_short = matches!(
            kind,
            EffectKind::Give | EffectKind::Tabulate | EffectKind::Supply(SupplyKind::Dissolve)
        );
        let longest = if is_short {
            LONGEST_GIVING
        } else {
            LONGEST_DELAY
        };
        let least = if can_be_fine(kind) { i32::MIN } else { 0 };
        Delay::of(delay.clamp(least, longest)).unwrap_or_default()
    }

    /// The furniture an effect is about.
    fn effect_picks(&self) -> Picks {
        let ids = self.old_effect().1;
        // What is not a list is something else.
        self.picks(if ids.contains(';') { ids } else { "" })
    }

    /// The four parts of an old text about furniture that is moved some way: two numbers, how long the
    /// effect waits, and the furniture.
    fn old_way(&self) -> Option<([Option<i32>; 2], &str, &str)> {
        let old = self.old.trim_end_matches('\t');
        let parts: Vec<&str> = old.split('\t').collect();
        match *parts {
            [first, second, delay, furniture] => {
                let numbers = [first, second].map(|number| number.parse().ok());
                Some((numbers, delay, furniture))
            }
            _ => None,
        }
    }

    /// The furniture an old text about furniture that is moved some way has at its end.
    fn way_picks(&self) -> Picks {
        let furniture = self.old_way().map_or("", |(_, _, furniture)| furniture);
        self.picks(&furniture.replace('\r', ";"))
    }

    /// The two numbers of an effect that moves furniture some way, one of the first and one of the second
    /// field if there are any fields.
    fn way(&self, second: impl Fn(&Text) -> &Option<i32>) -> [Option<i32>; 2] {
        if self.text.is_none() {
            return self.old_way().map_or([None; 2], |(numbers, _, _)| numbers);
        }
        let first = match self.field(|text| &text.direction) {
            Some(Facing::Way(way)) => way,
            _ => 0,
        };
        [first, self.field(second).unwrap_or_default()].map(Some)
    }

    /// `4\t3\t2\t1\t101:4:0` is how long the effect waits, which way furniture sets out, what it does when
    /// something is in the way, and how many pieces there are; and then each with where it is going and
    /// which way it faces, unless that is the way it does now.
    fn patrol(&self) -> Patrol {
        let old: Vec<&str> = self.old.split('\t').collect();
        let (_, old) = old.split_first().unwrap_or((&"", &[]));
        let (start, detour, courses) = match *old {
            [start, detour, _, ref courses @ ..] => {
                (start.parse().ok(), detour.parse().ok(), courses)
            }
            _ => (None, None, [].as_slice()),
        };
        let start = self
            .field(|text| &text.start_direction)
            .and_then(|name| direction_named(&name))
            .or(start.map(Direction::from_rotation));
        let start = start.unwrap_or(Direction::North);
        let detour = self.field(|text| &text.blocked_action).or(detour);

        let facing = |id: ItemId| self.arrangement.floor_item(id).map(|item| item.rotation);
        let old_course = |course: &&str| {
            let mut parts = course.split(':').map(|part| part.parse::<i32>().ok());
            let id = ItemId::new(parts.next()??);
            let way = Direction::from_rotation(parts.next()??);
            let was = parts.next().flatten().map(Direction::from_rotation);
            let facing = was.or_else(|| facing(id)).unwrap_or(Direction::North);
            Some(Course { id, way, facing })
        };
        let mut courses: Vec<Course> = match self.field(|text| &text.items) {
            Some(items) => items.iter().map(|item| course(item, start)).collect(),
            None => courses.iter().filter_map(old_course).collect(),
        };
        courses.retain(|course| self.state(course.id).is_some());
        Patrol {
            start,
            detour: detour.and_then(Detour::of).unwrap_or_default(),
            hits_people: self.is_ticked(|text| &text.block_on_user_collision),
            source: match self.furni_source() {
                FurniSource::Trigger if !courses.is_empty() => FurniSource::Picked,
                source => source,
            },
            courses,
        }
    }

    fn raise(&self) -> Deed {
        Deed::Raise {
            picks: self.plain_picks(),
            lift: self.lift(),
        }
    }

    fn bring(&self) -> Deed {
        Deed::Bring {
            picks: self.effect_picks(),
            users: self.users(),
        }
    }

    fn call(&self, is_negative: bool) -> Deed {
        Deed::Call {
            picks: self.effect_picks(),
            is_negative,
        }
    }

    fn toggled(&self) -> Deed {
        Deed::Toggle {
            picks: self.effect_picks(),
            backwards: self.field(|text| &text.toggle_type) == Some(1),
        }
    }

    fn effect(&self, kind: EffectKind) -> Effect {
        let deed = match kind {
            EffectKind::Toggle => self.toggled(),
            EffectKind::Shuffle => Deed::Shuffle(self.effect_picks()),
            EffectKind::Give => self.give(),
            EffectKind::Take => self.take(),
            EffectKind::Change => self.change(),
            EffectKind::Tabulate => Deed::Tabulate(Box::new(self.upkeep())),
            EffectKind::ResetTimers => Deed::ResetTimers,
            EffectKind::Message => Deed::Message(self.letter()),
            EffectKind::Frame => Deed::Frame(self.frame()),
            EffectKind::Cue(kind) => Deed::Cue(Box::new(self.cue(kind))),
            EffectKind::Grant(kind) => Deed::Grant(self.gift(kind)),
            EffectKind::Raffle => Deed::Raffle(Box::new(self.raffle())),
            EffectKind::Pay(keeps) => Deed::Pay(Box::new(self.payout(keeps))),
            EffectKind::Deal => Deed::Deal(Box::new(self.dealing())),
            EffectKind::Rescind => Deed::Rescind(self.rescission()),
            EffectKind::Play(kind) => Deed::Play(self.game_play(kind)),
            EffectKind::Supply(kind) => Deed::Supply(Box::new(self.supply(kind))),
            EffectKind::Media(kind) => Deed::Media(Box::new(self.media(kind))),
            EffectKind::Treat(kind) => Deed::Treat(Box::new(self.treat(kind))),
            EffectKind::Approach(kind) => Deed::Approach(Box::new(self.approach(kind))),
            EffectKind::Progress(kind) => Deed::Progress(Box::new(self.progress(kind))),
            EffectKind::Enrol(kind) => Deed::Enrol(self.enrolling(kind)),
            EffectKind::Look(kind) => Deed::Look(Box::new(self.look(kind))),
            EffectKind::Tune(kind) => Deed::Tune(self.tuning(kind)),
            EffectKind::Style(kind) => Deed::Style(Box::new(self.style(kind))),
            EffectKind::Direct(kind) => Deed::Direct(Box::new(self.directive(kind))),
            EffectKind::Film(kind) => Deed::Film(Box::new(self.film(kind))),
            EffectKind::Window { opens } => Deed::Window(self.window_deed(opens)),
            EffectKind::Dim => Deed::Dim,
            EffectKind::Say | EffectKind::SayOtherwise => Deed::Say {
                message: self.message(),
                is_negative: kind == EffectKind::SayOtherwise,
            },
            EffectKind::Note => Deed::Note(self.note(false)),
            EffectKind::NoteOtherwise => Deed::Note(self.note(true)),
            EffectKind::Teleport => Deed::Teleport {
                picks: self.effect_picks(),
                users: self.users(),
                is_fast: self.is_ticked(|text| &text.fast_teleport),
            },
            EffectKind::Kick => self.kick(),
            EffectKind::Call => self.call(false),
            EffectKind::CallOtherwise => self.call(true),
            EffectKind::Restore => Deed::Restore(self.restored()),
            EffectKind::Move => {
                let [heading, turn] = self.way(|text| &text.rotation);
                Deed::Move {
                    picks: self.way_picks(),
                    heading: Heading(heading.unwrap_or_default()),
                    turn: Turn(turn.unwrap_or_default()),
                }
            }
            EffectKind::Chase => Deed::Chase(self.effect_picks()),
            EffectKind::Flee => Deed::Flee(self.effect_picks()),
            EffectKind::Patrol => Deed::Patrol(self.patrol()),
            EffectKind::Join => {
                let [side, gap] = self.way(|text| &text.spacing);
                Deed::Join {
                    picks: self.way_picks(),
                    side: side.unwrap_or_default(),
                    gap: Deed::gap(gap.unwrap_or(1)),
                }
            }
            EffectKind::Shift => self.shift(),
            EffectKind::Raise => self.raise(),
            EffectKind::MoveTogether => Deed::MoveTogether(self.flock()),
            EffectKind::StepTogether => self.step_together(),
            EffectKind::Signal | EffectKind::SignalOtherwise => Deed::Signal {
                signal: self.signal(),
                is_negative: kind == EffectKind::SignalOtherwise,
            },
            EffectKind::WalkTo => Deed::WalkTo {
                picks: self.effect_picks(),
                users: self.users(),
                is_at_once: self.is_ticked(|text| &text.fast_teleport),
            },
            EffectKind::Sit => self.bid(Bidding::Sit),
            EffectKind::LieDown => self.bid(Bidding::LieDown),
            EffectKind::Hurry => self.bid(Bidding::Hurry),
            EffectKind::Push => Deed::Push {
                users: self.users(),
                push: self.push(),
            },
            EffectKind::PushFar => self.push_far(),
            EffectKind::Freeze => Deed::Freeze {
                users: self.users(),
                freeze: self.freeze(),
            },
            EffectKind::Thaw => Deed::Thaw(self.users()),
            EffectKind::Bring => self.bring(),
            EffectKind::PutOn => self.put_on(),
            EffectKind::Gather => self.gather(),
        };
        Effect {
            delay: self.delay(kind),
            deed,
        }
    }

    fn put_on(&self) -> Deed {
        Deed::PutOn {
            picks: self.effect_picks(),
            users: self.users(),
            resume: self.resume(),
        }
    }

    fn kick(&self) -> Deed {
        Deed::Kick {
            users: self.users(),
            message: self.words(),
        }
    }

    fn step_together(&self) -> Deed {
        Deed::StepTogether {
            picks: self.picks(""),
            way: match self.field(|text| &text.direction) {
                Some(Facing::Way(way)) => Direction::from_rotation(way),
                _ => Direction::North,
            },
        }
    }

    fn push_far(&self) -> Deed {
        Deed::PushFar {
            users: self.users(),
            push: self.push(),
            squares: Push::squares(self.field(|text| &text.tile_count).unwrap_or_default()),
        }
    }

    /// What people read.
    fn words(&self) -> String {
        let old = || self.old_effect().1.to_owned();
        self.field(|text| &text.message).unwrap_or_else(old)
    }

    fn message(&self) -> Message {
        // Of an old text nothing counts beyond the words.
        let old = || {
            let rest = self.old_effect().1;
            rest.split('\t').next().unwrap_or_default().to_owned()
        };
        Message {
            text: self.field(|text| &text.message).unwrap_or_else(old),
            users: self.users(),
            to_everybody: self.field(|text| &text.visibility_selection) == Some(1),
            bubble: self
                .field(|text| &text.bubble_style)
                .unwrap_or(Message::USUAL_BUBBLE),
            width: self
                .field(|text| &text.bubble_width_override)
                .and_then(Message::width_of),
        }
    }

    /// Moving furniture some squares, where each way has a number and a distance.
    fn shift(&self) -> Deed {
        let offset = |way: Option<i32>, distance: Option<i32>| {
            let distance = Deed::offset(distance.unwrap_or_default()).max(0);
            match way.unwrap_or_default() {
                0 => -distance,
                _ => distance,
            }
        };
        Deed::Shift {
            picks: self.plain_picks(),
            columns: offset(
                self.field(|text| &text.horizontal_direction),
                self.field(|text| &text.horizontal_distance),
            ),
            rows: offset(
                self.field(|text| &text.vertical_direction),
                self.field(|text| &text.vertical_distance),
            ),
        }
    }

    fn flock(&self) -> Flock {
        let otherwise = Flock::default();
        let source = |source: Option<i32>, otherwise: FurniSource| {
            source.map_or(otherwise, |source| {
                FurniSource::of(source).unwrap_or_default()
            })
        };
        let offset = |squares: Option<i32>| Flock::offset(squares.unwrap_or_default());
        Flock {
            picks: Picks {
                source: source(
                    self.field(|text| &text.furni_source),
                    otherwise.picks.source,
                ),
                items: self.present(self.field(|text| &text.item_ids).unwrap_or_default()),
            },
            to_people: self
                .field(|text| &text.target_is_user)
                .unwrap_or(otherwise.to_people),
            users: self.users(),
            beside: source(
                self.field(|text| &text.target_furni_source),
                otherwise.beside,
            ),
            columns: offset(self.field(|text| &text.offset_x)),
            rows: offset(self.field(|text| &text.offset_y)),
        }
    }

    fn lift(&self) -> Lift {
        if self.text.is_none() {
            return Lift::default();
        }
        let typed = match self.field(|text| &text.altitude) {
            Some(Height::Text(typed)) => Lift::typed(&typed),
            _ => None,
        };
        let way = self.field(|text| &text.operator).unwrap_or_default();
        Lift::new(LiftWay::of(way), typed.unwrap_or_default())
    }

    fn check(&self, kind: CheckKind, is_negated: bool) -> Check {
        // `1:12;34`: whether it is about all of them, and the furniture.
        let old = self.old.split_once(':');
        let old = old.filter(|(_, ids)| !ids.contains(':'));
        let old_picks = || self.picks(old.map_or("", |(_, ids)| ids));
        let is_for_all = self.is_ticked(|text| &text.all);
        match kind {
            CheckKind::Matches => Check::Matches(self.snapshot()),
            CheckKind::Stands => Check::Stands {
                picks: self.picks(self.old),
                users: self.users(),
                quantifier: self.quantifier(),
            },
            CheckKind::Occupied => Check::Occupied {
                picks: old_picks(),
                quantifier: quantifier(!is_for_all),
            },
            CheckKind::Covered => Check::Covered {
                picks: old_picks(),
                quantifier: quantifier(
                    !(is_for_all || old.is_some_and(|(is_for_all, _)| is_for_all == "1")),
                ),
            },
            CheckKind::MovesFit => Check::MovesFit,
            CheckKind::Before | CheckKind::After => {
                let cycles = self.field(|text| &text.cycles).or(self.old_number());
                let cycles = u32::try_from(cycles.unwrap_or_default()).unwrap_or_default();
                if kind == CheckKind::Before {
                    Check::Before(cycles)
                } else {
                    Check::After(cycles)
                }
            }
            CheckKind::Crowd => self.crowd(is_negated),
            CheckKind::Alike => self.alike(),
            CheckKind::Count => self.count(),
            CheckKind::Has => self.has(),
            CheckKind::Compares => self.compares(),
            CheckKind::Aged => self.aged(),
            CheckKind::Survey => Check::Survey(Box::new(self.survey())),
            CheckKind::Badge { is_worn } => self.has_badge(is_worn),
            CheckKind::Fund(of) => self.has_fund(of),
            CheckKind::Stock => self.has_stock(),
            CheckKind::Stored { is_by_sort } => self.stored(is_by_sort),
            CheckKind::Game(kind) => Check::Game(self.game_check(kind)),
            CheckKind::Timing(kind) => Check::Timing(self.timing(kind)),
            CheckKind::Place(kind) => Check::Place(self.place_check(kind)),
            CheckKind::Person(kind) => Check::Person(Box::new(self.person(kind))),
            CheckKind::Filmed => self.filmed(),
            CheckKind::Windows => Check::Windows(self.window_check()),
            CheckKind::Frozen | CheckKind::Wearing | CheckKind::Holding | CheckKind::Facing => {
                self.people(kind)
            }
        }
    }

    fn crowd(&self, is_negated: bool) -> Check {
        let limits = if self.text.is_some() {
            let limit = |limit: Option<i32>| limit.unwrap_or_default();
            Some((
                limit(self.field(|text| &text.lower_limit)),
                limit(self.field(|text| &text.upper_limit)),
            ))
        } else {
            let mut parts = self.old.split(':').map(|part| part.parse().ok());
            parts.next().flatten().zip(parts.next().flatten())
        };
        match (
            limits,
            Setup::fresh(BoxKind::Condition {
                what: CheckKind::Crowd,
                is_negated,
            }),
        ) {
            (Some((one, other)), _) => Check::crowd(one, other, self.users()),
            (None, Setup::Condition(fresh)) => fresh.check,
            (None, _) => Check::crowd(0, 0, UserSource::Trigger),
        }
    }

    fn alike(&self) -> Check {
        // Where there was only one lot, it was what whatever set the trigger off is compared with.
        let others = self
            .field(|text| &text.secondary_item_ids)
            .or_else(|| self.field(|text| &text.item_ids))
            .unwrap_or_else(|| {
                let old = self.old.split(';');
                old.filter_map(|id| id.parse().ok()).collect()
            });
        let others = self.present(others);
        let picks = self.field(|text| &text.primary_item_ids);
        let picks = self.present(picks.unwrap_or_default());
        let source = |number: Option<i32>, items: &[ItemId], lot: FurniSource| match number
            .and_then(FurniSource::of)
            .unwrap_or_default()
        {
            FurniSource::Trigger if !items.is_empty() => lot,
            source => source,
        };
        Check::Alike {
            picks: Picks {
                source: source(
                    self.field(|text| &text.furni_source),
                    &picks,
                    FurniSource::Picked,
                ),
                items: picks,
            },
            others: Picks {
                source: source(
                    self.field(|text| &text.compare_furni_source),
                    &others,
                    FurniSource::SecondPicks,
                ),
                items: others,
            },
            quantifier: quantifier(self.field(|text| &text.quantifier).unwrap_or(1) == 1),
        }
    }

    fn snapshot(&self) -> Snapshot {
        let mut snapshot = if self.text.is_some() {
            self.recorded(|text| text.settings.as_deref())
        } else {
            old_snapshot(self.old).unwrap_or_default()
        };
        self.leave_out_missing(&mut snapshot);
        if snapshot.source == FurniSource::Trigger && !snapshot.looks.is_empty() {
            snapshot.source = FurniSource::Picked;
        }
        snapshot
    }

    /// How furniture was that an effect puts back. The text is that of the condition, but with how long it
    /// waits at the end of an old one, and nothing in one without.
    fn restored(&self) -> Snapshot {
        if self.text.is_some() {
            let mut snapshot = self.recorded(|text| text.items.as_deref());
            self.leave_out_missing(&mut snapshot);
            return snapshot;
        }
        let is_whole = self.old.split(':').count() >= 6;
        let old = old_snapshot(self.old).filter(|_| is_whole);
        let mut snapshot = old.unwrap_or_default();
        self.leave_out_missing(&mut snapshot);
        if !snapshot.looks.is_empty() {
            snapshot.source = FurniSource::Picked;
        }
        snapshot
    }

    fn leave_out_missing(&self, snapshot: &mut Snapshot) {
        let looks = &mut snapshot.looks;
        looks.retain(|looks| self.state(looks.id).is_some());
    }

    /// How furniture was, by the fields of a text and the list in one of them.
    fn recorded(&self, list: impl Fn(&Text) -> Option<&[Was]>) -> Snapshot {
        let faces = self.field(|text| &text.direction);
        Snapshot {
            aspects: Aspects {
                state: self.is_ticked(|text| &text.state),
                rotation: matches!(faces, Some(Facing::Matters(true))),
                position: self.is_ticked(|text| &text.position),
                altitude: matches!(
                    self.field(|text| &text.altitude),
                    Some(Height::Matters(true))
                ),
            },
            source: self.furni_source(),
            quantifier: self.quantifier(),
            looks: self
                .field_ref(list)
                .unwrap_or_default()
                .iter()
                .filter_map(looks)
                .collect(),
        }
    }

    fn extra(&self, kind: ExtraKind) -> Extra {
        match kind {
            ExtraKind::Random => Extra::random(
                self.field(|text| &text.pick_amount).unwrap_or(1),
                self.field(|text| &text.skip_executions).unwrap_or(0),
            ),
            ExtraKind::Unseen => Extra::Unseen,
            ExtraKind::InOrder => Extra::InOrder,
            ExtraKind::Still => Extra::Still,
            ExtraKind::Pace => {
                // One without the field has a time of nothing, which is then as short as can be.
                let has_none = self.text.is_some().then_some(0);
                let time = self.field(|text| &text.duration_ms).or(has_none);
                let time = time.or(self.old_number());
                Extra::pace(time.unwrap_or_else(|| Extra::USUAL_PACE.into()))
            }
            ExtraKind::Carry => {
                let users = self.field(|text| &text.user_source);
                let mode = self.field(|text| &text.carry_mode);
                Extra::Carry {
                    by_square: mode.or(self.old_part(0)) == Some(1),
                    users: if self.text.is_none() && !self.old.trim_end_matches('\t').contains('\t')
                    {
                        // An old text without the people is about everybody.
                        Reach::Room
                    } else {
                        Reach::<UserSource>::of(self.reach(users, 1))
                    },
                }
            }
            ExtraKind::Physics => Extra::Physics(self.physics()),
            ExtraKind::Curve => Extra::Curve(self.curve()),
            ExtraKind::Throw => Extra::Throw(self.throw()),
            ExtraKind::Limit => {
                if self.text.is_some() {
                    let number = |number: Option<i32>| number.unwrap_or_default();
                    return Extra::limit(
                        number(self.field(|text| &text.max_executions)),
                        number(self.field(|text| &text.time_window_ms)),
                    );
                }
                let mut old = self.old.split(';').map(str::parse);
                let times = old.next().and_then(Result::ok);
                times.map_or(Extra::limit(1, 1_000), |times| {
                    Extra::limit(times, old.next().and_then(Result::ok).unwrap_or(1_000))
                })
            }
            ExtraKind::OrEval => self.or_eval(),
            ExtraKind::FilterFurni | ExtraKind::FilterPeople => {
                Extra::Filter(self.filter(kind == ExtraKind::FilterPeople))
            }
            ExtraKind::RankFurni => Extra::Rank(self.ranking(Holder::Furni)),
            ExtraKind::RankPeople => Extra::Rank(self.ranking(Holder::User)),
            ExtraKind::InsertPeople | ExtraKind::InsertFurni | ExtraKind::InsertNumber => {
                Extra::Insert(self.insert(kind))
            }
            ExtraKind::Catch => Extra::Catch(self.catcher()),
            ExtraKind::Bookmark => Extra::Bookmark(Box::new(self.bookmark())),
            ExtraKind::Stocktaking => Extra::Stocktaking(Box::new(self.stocktaking())),
            ExtraKind::Contract(kind) => Extra::Contract(Box::new(self.contract(kind))),
            ExtraKind::Captions => Extra::Captions(self.captions()),
            ExtraKind::Levels => Extra::Levels(self.levels()),
            ExtraKind::Button => Extra::Button(Box::new(self.button())),
            ExtraKind::Calendar => Extra::Calendar(self.calendar()),
            ExtraKind::Speaker => Extra::Speaker(self.speaker()),
            ExtraKind::Notice => Extra::Notice(self.notice()),
            ExtraKind::Share => Extra::Share(self.ticks()),
            ExtraKind::Import => Extra::Import(self.ticks()),
            ExtraKind::Gauge(kind) => Extra::Gauge(Box::new(self.gauge(kind))),
            ExtraKind::Leaderboard => Extra::Leaderboard(self.leaderboard()),
            ExtraKind::WebApi => Extra::WebApi(Box::new(self.web_keys())),
            ExtraKind::Achievements => Extra::Achievements(self.achievements()),
            ExtraKind::Label => Extra::Label(self.label()),
        }
    }

    /// One of the numbers of an old text with tabs in between, if it is one.
    fn old_part(&self, index: usize) -> Option<i32> {
        self.old.split('\t').nth(index)?.parse().ok()
    }

    /// The number of where an extra finds what it is about: a field, or a part of an old text. One without
    /// has it from what set the trigger off.
    fn reach(&self, field: Option<i32>, old: usize) -> i32 {
        field.or_else(|| self.old_part(old)).unwrap_or_default()
    }

    fn physics(&self) -> Physics {
        let is_ticked = |field: Option<bool>, index: usize| {
            field.unwrap_or_else(|| self.old_part(index) == Some(1))
        };
        let furni = |tick: Option<bool>, index: usize, source: Option<i32>, at: usize| Rule {
            is_ticked: is_ticked(tick, index),
            reach: Reach::<FurniSource>::of(self.reach(source, at)),
        };
        let users = self.field(|text| &text.move_through_users_source);
        Physics {
            keeps_height: is_ticked(self.field(|text| &text.keep_altitude), 0),
            through_furni: furni(
                self.field(|text| &text.move_through_furni),
                1,
                self.field(|text| &text.move_through_furni_source),
                4,
            ),
            through_people: Rule {
                is_ticked: is_ticked(self.field(|text| &text.move_through_users), 2),
                reach: Reach::<UserSource>::of(self.reach(users, 6)),
            },
            stopped_by: furni(
                self.field(|text| &text.block_by_furni),
                3,
                self.field(|text| &text.block_by_furni_source),
                5,
            ),
        }
    }

    fn curve(&self) -> Curve {
        // One without a shape goes straight, and one that is no number at all.
        let shape = self.field(|text| &text.curve_type).or(self.old_number());
        let shape = Shape::of(shape.unwrap_or_default());
        let intensity = self.field(|text| &text.intensity);
        let strength = self.field(|text| &text.strength);
        let furni = self.field(|text| &text.variable_furni_source);
        let ids = self.field(|text| &text.variable_furni_ids);
        Curve {
            is_variable: self.field(|text| &text.strength_mode) == Some(1),
            variable: self.variable(|text| &text.variable_token),
            holder: Holder::of(self.field(|text| &text.variable_target).unwrap_or_default()),
            users: self
                .field(|text| &text.variable_user_source)
                .and_then(UserSource::of)
                .unwrap_or_default(),
            furni: Picks {
                source: furni
                    .and_then(FurniSource::of)
                    .filter(|&source| source != FurniSource::Picked)
                    .unwrap_or_default(),
                items: self.present(ids.unwrap_or_default()),
            },
            ..Curve::new(
                shape,
                intensity.unwrap_or(Curve::USUAL_INTENSITY),
                strength.unwrap_or(Curve::USUAL_STRENGTH),
            )
        }
    }

    fn throw(&self) -> Throw {
        let Some(text) = &self.text else {
            return Throw::default();
        };
        let throw = Throw::new(text.params.as_deref().unwrap_or_default());
        let throw = if text.version.unwrap_or_default() < THROW_VERSION {
            throw.with_old_reports()
        } else {
            throw
        };
        throw.of(
            self.present(text.item_ids.clone().unwrap_or_default()),
            self.variable(|text| &text.time_token),
            self.variable(|text| &text.distance_token),
        )
    }

    fn variable(&self, field: impl Fn(&Text) -> &Option<String>) -> Option<Variable> {
        self.field(field).as_deref().and_then(Variable::stored)
    }

    fn or_eval(&self) -> Extra {
        // `3;0;2` is how they are counted, where the conditions come from, and the number that goes
        // with it.
        let old = self.old.trim_end_matches([';', '\t']).split([';', '\t']);
        let old: Vec<i32> = old
            .map(str::parse)
            .collect::<Result<_, _>>()
            .unwrap_or_default();
        let tally = self
            .field(|text| &text.evaluation_mode)
            .or(old.first().copied());
        let tally = tally.and_then(Tally::of).unwrap_or_default();
        let value = if self.text.is_some() {
            self.field(|text| &text.compare_value).unwrap_or_default()
        } else {
            old.get(2).copied().unwrap_or(1)
        };
        let source = self.furni_source();
        let picks = self.field(|text| &text.item_ids).unwrap_or_default();
        Extra::OrEval {
            tally,
            value: tally.value(value),
            picks: Picks {
                source,
                items: if source == FurniSource::Picked {
                    self.present(picks)
                } else {
                    Vec::new()
                },
            },
        }
    }
}

/// Whether an effect may wait for less than half a second. The others are never set that way.
const fn can_be_fine(kind: EffectKind) -> bool {
    !matches!(
        kind,
        EffectKind::Message
            | EffectKind::Frame
            | EffectKind::Cue(_)
            | EffectKind::Approach(_)
            | EffectKind::Media(MediaKind::Jingle)
            | EffectKind::Look(_)
            | EffectKind::Film(_)
            | EffectKind::Window { .. }
            | EffectKind::Tune(TuningKind::Height | TuningKind::Rollers | TuningKind::Music)
            | EffectKind::Play(
                PlayKind::Discharge { .. }
                    | PlayKind::ShiftClock
                    | PlayKind::RaiseHighScores
                    | PlayKind::WipeHighScores
            )
    )
}

const fn quantifier(is_for_any: bool) -> Quantifier {
    if is_for_any {
        Quantifier::Any
    } else {
        Quantifier::All
    }
}

/// The direction with some name, if there is one.
fn direction_named(name: &str) -> Option<Direction> {
    let mut named = DIRECTIONS.into_iter().zip(Direction::ALL);
    named.find_map(|(other, direction)| (other == name).then_some(direction))
}

/// What a direction is called.
fn name_of(direction: Direction) -> Option<String> {
    let mut named = DIRECTIONS.into_iter().zip(Direction::ALL);
    named.find_map(|(name, other)| (other == direction).then(|| name.to_owned()))
}

/// Where a piece is going, which is the direction it set out in unless it says otherwise.
fn course(item: &Was, start: Direction) -> Course {
    let way = item.direction.as_deref().and_then(direction_named);
    Course {
        id: ItemId::new(item.item_id),
        way: way.unwrap_or(start),
        facing: Direction::from_rotation(item.rotation),
    }
}

/// How some furniture was, if that is somewhere it can be.
fn looks(was: &Was) -> Option<Looks> {
    let state = was.state.as_deref().unwrap_or_default();
    Some(Looks {
        id: ItemId::new(was.item_id),
        state: state.chars().take(STATE_LENGTH).collect(),
        rotation: u8::try_from(was.rotation)
            .ok()
            .filter(|&facing| facing < 8)?,
        square: (
            u16::try_from(was.x.unwrap_or_default()).ok()?,
            u16::try_from(was.y.unwrap_or_default()).ok()?,
        ),
        z: Some(was.z.unwrap_or_default()).filter(|z| z.is_finite())?,
        wall: was.wall.clone(),
    })
}

/// `2:12-1-0-3-4;34-0-2-5-6;:1:0:1` is two pieces of furniture, each with its number, state, rotation
/// and square, and then what of that matters: the state, the rotation and the square.
fn old_snapshot(old: &str) -> Option<Snapshot> {
    let mut parts = old.split(':').skip(1);
    let items = parts.next()?;
    let mut is_ticked = || parts.next().map(|part| part == "1");
    let aspects = Aspects {
        state: is_ticked()?,
        rotation: is_ticked()?,
        position: is_ticked()?,
        altitude: false,
    };
    let read = |item: &str| {
        let mut parts = item.split('-');
        let id = parts.next()?.parse().ok()?;
        let state = parts.next()?.to_owned();
        let mut number = || parts.next()?.parse::<i32>().ok();
        let (rotation, x, y) = (number()?, number()?, number()?);
        looks(&Was {
            item_id: id,
            state: Some(state),
            rotation,
            x: Some(x),
            y: Some(y),
            z: parts.next().and_then(|z| z.parse().ok()),
            ..Was::default()
        })
    };
    Some(Snapshot {
        aspects,
        looks: items.split(';').filter_map(read).collect(),
        ..Snapshot::default()
    })
}

impl Text {
    fn with(picks: &Picks) -> Self {
        Self {
            furni_source: Some(picks.source.number()),
            item_ids: Some(numbers(&picks.items)),
            ..Self::default()
        }
    }

    fn of_keyword(keyword: &Keyword) -> Self {
        Self {
            hide_message: Some(keyword.is_hidden),
            owner_only: Some(keyword.by_owner),
            key: Some(keyword.key.clone()),
            match_mode: Some(match keyword.matching {
                Matching::Contains => 0,
                Matching::Whole => 1,
                Matching::Anything => 2,
            }),
            ..Self::default()
        }
    }

    fn of_trigger(trigger: &Trigger) -> Self {
        match trigger {
            Trigger::Says(keyword) => Self::of_keyword(keyword),
            Trigger::WalksOn(picks) | Trigger::WalksOff(picks) | Trigger::Clicks(picks) => {
                Self::with(picks)
            }
            Trigger::StepsOn(picks) => Self {
                each_step: Some(true),
                ..Self::with(picks)
            },
            Trigger::Toggled(watch) | Trigger::Changed(watch) => {
                let states = watch.states.iter().map(|(id, state)| Watched {
                    item_id: id.get(),
                    state: Some(state.clone()),
                });
                Self {
                    trigger_mode: Some(watch.only_saved.into()),
                    furni_source: Some(watch.source.number()),
                    snapshots: Some(states.collect()),
                    ..Self::default()
                }
            }
            Trigger::Every(_, time) => Self {
                repeat_time: i32::try_from(*time).ok(),
                ..Self::default()
            },
            Trigger::At(_, time) => Self {
                execute_time: i32::try_from(*time).ok(),
                ..Self::default()
            },
            Trigger::Enters(name) | Trigger::Leaves(name) => Self {
                username: Some(name.clone()),
                ..Self::default()
            },
            // The others have texts of their own.
            Trigger::Collides
            | Trigger::Happens(_)
            | Trigger::BotArrives { .. }
            | Trigger::BotMeets(_)
            | Trigger::Varied(_)
            | Trigger::Message(_)
            | Trigger::Frame(_)
            | Trigger::Dealt { .. }
            | Trigger::Round { .. }
            | Trigger::Result { .. }
            | Trigger::Scored { .. }
            | Trigger::Ticked { .. }
            | Trigger::Acts(_) => Self::default(),
            Trigger::Signalled(listening) => Self::of_listening(listening),
        }
    }

    /// Only what somebody is handed is written down like a message.
    fn of_treat(treat: &Treat) -> Self {
        match treat {
            Treat::Hold(message) => Self::of_message(message),
            _ => Self::default(),
        }
    }

    fn toggling(picks: &Picks, is_backwards: bool) -> Self {
        Self {
            toggle_type: Some(is_backwards.into()),
            ..Self::with(picks)
        }
    }

    fn of_deed(deed: &Deed) -> Self {
        match deed {
            Deed::Toggle { picks, backwards } => Self::toggling(picks, *backwards),
            Deed::Shuffle(picks)
            | Deed::Call { picks, .. }
            | Deed::Chase(picks)
            | Deed::Flee(picks) => Self::with(picks),
            Deed::ResetTimers
            | Deed::Dim
            | Deed::Give { .. }
            | Deed::Take(_)
            | Deed::Change { .. }
            | Deed::Tabulate(_)
            | Deed::Message(_)
            | Deed::Frame(_)
            | Deed::Cue(_)
            | Deed::Grant(_)
            | Deed::Raffle(_)
            | Deed::Pay(_)
            | Deed::Deal(_)
            | Deed::Rescind(_)
            | Deed::Supply(_)
            | Deed::Media(_)
            | Deed::Approach(_)
            | Deed::Progress(_)
            | Deed::Enrol(_)
            | Deed::Note(_)
            | Deed::Play(_)
            | Deed::Look(_)
            | Deed::Tune(_)
            | Deed::Style(_)
            | Deed::Film(_)
            | Deed::Window(_) => Self::default(),
            Deed::Direct(directive) => Self::of_directive(directive),
            Deed::Treat(treat) => Self::of_treat(treat),
            Deed::Say { message, .. } => Self::of_message(message),
            Deed::Teleport {
                picks,
                users,
                is_fast: is_at_once,
            }
            | Deed::WalkTo {
                picks,
                users,
                is_at_once,
            } => Self {
                fast_teleport: Some(*is_at_once),
                ..Self::with_and_about(picks, *users)
            },
            Deed::Kick { users, message } | Deed::Bid { users, message, .. } => Self {
                message: Some(message.clone()),
                ..Self::about(*users)
            },
            Deed::Restore(snapshot) => Self::of_snapshot(snapshot),
            Deed::Move {
                picks,
                heading,
                turn,
            } => Self {
                direction: Some(Facing::Way(heading.0)),
                rotation: Some(turn.0),
                ..Self::with(picks)
            },
            Deed::Patrol(patrol) => Self::of_patrol(patrol),
            Deed::Join { picks, side, gap } => Self {
                direction: Some(Facing::Way(*side)),
                spacing: Some((*gap).into()),
                ..Self::with(picks)
            },
            Deed::Shift {
                picks,
                columns,
                rows,
            } => Self::of_shift(picks, *columns, *rows),
            Deed::MoveTogether(flock) => Self::of_flock(flock),
            Deed::Signal { signal, .. } => Self::of_signal(signal),
            Deed::StepTogether { picks, way } => Self {
                direction: Some(Facing::Way(way.rotation().into())),
                ..Self::with(picks)
            },
            Deed::Raise { picks, lift } => Self::of_lift(picks, *lift),
            Deed::Push { users, push } => Self::of_push(*users, *push),
            Deed::PushFar {
                users,
                push,
                squares,
            } => Self {
                tile_count: Some((*squares).into()),
                ..Self::of_push(*users, *push)
            },
            Deed::Freeze { users, freeze } => Self::of_freeze(*users, *freeze),
            Deed::Thaw(users) => Self::about(*users),
            Deed::Bring { picks, users } => Self::with_and_about(picks, *users),
            Deed::PutOn {
                picks,
                users,
                resume,
            } => Self::of_putting_on(picks, *users, *resume),
            Deed::Gather { picks, onto } => Self::of_gathering(picks, onto),
        }
    }

    fn of_putting_on(picks: &Picks, users: UserSource, resume: Resume) -> Self {
        Self {
            walk_mode: Some(resume.number()),
            ..Self::with_and_about(picks, users)
        }
    }

    fn of_directive(directive: &Directive) -> Self {
        match directive {
            Directive::Alert(message) | Directive::Utter(message) => Self::of_message(message),
            _ => Self::default(),
        }
    }

    fn of_freeze(users: UserSource, freeze: Freeze) -> Self {
        Self {
            effect_id: Some(freeze.glow.into()),
            cancel_on_teleport: Some(freeze.ends_elsewhere),
            ..Self::about(users)
        }
    }

    fn of_lift(picks: &Picks, lift: Lift) -> Self {
        let height = f64::from(lift.hundredths) / 100.0;
        Self {
            operator: Some(lift.way.number()),
            altitude: Some(Height::Text(height.to_string())),
            ..Self::with(picks)
        }
    }

    fn of_shift(picks: &Picks, columns: i8, rows: i8) -> Self {
        Self {
            horizontal_direction: Some((columns >= 0).into()),
            horizontal_distance: Some(columns.unsigned_abs().into()),
            vertical_direction: Some((rows >= 0).into()),
            vertical_distance: Some(rows.unsigned_abs().into()),
            ..Self::with(picks)
        }
    }

    fn of_message(message: &Message) -> Self {
        Self {
            message: Some(message.text.clone()),
            user_source: Some(message.users.number()),
            visibility_selection: Some(message.to_everybody.into()),
            bubble_style: Some(message.bubble),
            bubble_width_override: Some(message.width.map_or(-1, i32::from)),
            ..Self::default()
        }
    }

    fn of_patrol(patrol: &Patrol) -> Self {
        Self {
            start_direction: name_of(patrol.start),
            blocked_action: Some(patrol.detour.number()),
            items: Some(patrol.courses.iter().map(Was::from).collect()),
            furni_source: Some(patrol.source.number()),
            block_on_user_collision: Some(patrol.hits_people),
            ..Self::default()
        }
    }

    fn of_flock(flock: &Flock) -> Self {
        Self {
            target_is_user: Some(flock.to_people),
            offset_x: Some(flock.columns.into()),
            offset_y: Some(flock.rows.into()),
            target_furni_source: Some(flock.beside.number()),
            user_source: Some(flock.users.number()),
            ..Self::with(&flock.picks)
        }
    }

    /// How some furniture was that an effect puts back.
    fn of_snapshot(snapshot: &Snapshot) -> Self {
        Self {
            items: Some(snapshot.looks.iter().map(Was::from).collect()),
            ..Self::of_aspects(snapshot)
        }
    }

    /// What about some furniture matters, and where that is found.
    fn of_aspects(snapshot: &Snapshot) -> Self {
        Self {
            state: Some(snapshot.aspects.state),
            position: Some(snapshot.aspects.position),
            direction: Some(Facing::Matters(snapshot.aspects.rotation)),
            altitude: Some(Height::Matters(snapshot.aspects.altitude)),
            furni_source: Some(snapshot.source.number()),
            ..Self::default()
        }
    }

    fn of_check(check: &Check) -> Self {
        let any = |quantifier: Quantifier| Some(i32::from(quantifier == Quantifier::Any));
        match check {
            Check::Has { .. }
            | Check::Compares { .. }
            | Check::Aged(_)
            | Check::Survey(_)
            | Check::Wealth { .. }
            | Check::Stock(_)
            | Check::Stored(_)
            | Check::MovesFit
            | Check::Game(_)
            | Check::Timing(_)
            | Check::Place(_)
            | Check::Person(_)
            | Check::Filmed { .. }
            | Check::Windows(_) => Self::default(),
            Check::Matches(snapshot) => Self {
                settings: Some(snapshot.looks.iter().map(Was::from).collect()),
                quantifier: any(snapshot.quantifier),
                ..Self::of_aspects(snapshot)
            },
            Check::Stands {
                picks,
                users,
                quantifier,
            } => Self {
                user_source: Some(users.number()),
                quantifier: any(*quantifier),
                ..Self::with(picks)
            },
            Check::Occupied { picks, quantifier } | Check::Covered { picks, quantifier } => Self {
                all: Some(*quantifier == Quantifier::All),
                ..Self::with(picks)
            },
            Check::Before(cycles) | Check::After(cycles) => Self {
                cycles: i32::try_from(*cycles).ok(),
                ..Self::default()
            },
            Check::Crowd { least, most, users } => Self {
                lower_limit: Some((*least).into()),
                upper_limit: Some((*most).into()),
                user_source: Some(users.number()),
                ..Self::default()
            },
            Check::Alike {
                picks,
                others,
                quantifier,
            } => Self {
                primary_item_ids: Some(numbers(&picks.items)),
                secondary_item_ids: Some(numbers(&others.items)),
                furni_source: Some(picks.source.number()),
                compare_furni_source: Some(others.source.number()),
                quantifier: any(*quantifier),
                ..Self::default()
            },
            Check::Count {
                comparison,
                quantity,
                of,
                items,
            } => Self::of_count(*comparison, *quantity, *of, items),
            Check::People {
                are,
                users,
                quantifier,
            } => Self {
                quantifier: any(*quantifier),
                ..Self::of_people(*are, *users)
            },
        }
    }

    fn of_extra(extra: &Extra) -> Self {
        match extra {
            Extra::Random { pick, skip } => Self {
                pick_amount: Some((*pick).into()),
                skip_executions: Some((*skip).into()),
                ..Self::default()
            },
            // One that goes by a variable has a text of its own.
            // The last of these have texts of their own.
            Extra::Unseen
            | Extra::InOrder
            | Extra::Still
            | Extra::Rank(_)
            | Extra::Insert(_)
            | Extra::Catch(_)
            | Extra::Bookmark(_)
            | Extra::Stocktaking(_)
            | Extra::Contract(_)
            | Extra::Captions(_)
            | Extra::Levels(_)
            | Extra::Calendar(_)
            | Extra::Speaker(_)
            | Extra::Notice(_)
            | Extra::Share(_)
            | Extra::Import(_)
            | Extra::Leaderboard(_)
            | Extra::WebApi(_)
            | Extra::Button(_)
            | Extra::Gauge(_)
            | Extra::Achievements(_)
            | Extra::Label(_) => Self::default(),
            Extra::Pace(time) => Self {
                duration_ms: Some((*time).into()),
                ..Self::default()
            },
            Extra::Carry { by_square, users } => Self {
                carry_mode: Some((*by_square).into()),
                user_source: Some(users.number()),
                ..Self::default()
            },
            Extra::Physics(physics) => Self {
                keep_altitude: Some(physics.keeps_height),
                move_through_furni: Some(physics.through_furni.is_ticked),
                move_through_users: Some(physics.through_people.is_ticked),
                block_by_furni: Some(physics.stopped_by.is_ticked),
                move_through_furni_source: Some(physics.through_furni.reach.number()),
                block_by_furni_source: Some(physics.stopped_by.reach.number()),
                move_through_users_source: Some(physics.through_people.reach.number()),
                ..Self::default()
            },
            Extra::Curve(curve) => Self {
                curve_type: Some(curve.shape.number()),
                intensity: Some(curve.intensity.into()),
                strength: Some(curve.strength.into()),
                strength_mode: Some(curve.is_variable.into()),
                variable_target: Some(curve.holder.number()),
                variable_user_source: Some(curve.users.number()),
                variable_furni_source: Some(curve.furni.source.number()),
                variable_token: Some(name(curve.variable.as_ref())),
                variable_furni_ids: Some(numbers(&curve.furni.items)),
                ..Self::default()
            },
            Extra::Throw(throw) => Self {
                version: Some(THROW_VERSION),
                params: Some(throw.numbers().to_vec()),
                item_ids: Some(numbers(&throw.items)),
                time_token: Some(name(throw.time.as_ref())),
                distance_token: Some(name(throw.distance.as_ref())),
                ..Self::default()
            },
            Extra::OrEval {
                tally,
                value,
                picks,
            } => Self {
                evaluation_mode: Some(tally.number()),
                compare_value: Some((*value).into()),
                ..Self::with(picks)
            },
            Extra::Filter(filter) => Self::of_filter(filter),
            Extra::Limit { times, window } => Self {
                max_executions: Some((*times).into()),
                time_window_ms: i32::try_from(*window).ok(),
                ..Self::default()
            },
        }
    }
}

impl From<&Looks> for Was {
    fn from(looks: &Looks) -> Self {
        let (x, y) = looks.square;
        Self {
            item_id: looks.id.get(),
            state: Some(looks.state.clone()),
            rotation: looks.rotation.into(),
            direction: None,
            x: Some(x.into()),
            y: Some(y.into()),
            z: Some(looks.z),
            wall: looks.wall.clone(),
        }
    }
}

impl From<&Course> for Was {
    fn from(course: &Course) -> Self {
        Self {
            item_id: course.id.get(),
            rotation: course.facing.rotation().into(),
            direction: name_of(course.way),
            ..Self::default()
        }
    }
}

/// What a variable is stored as, or nothing if none was chosen.
fn name(variable: Option<&Variable>) -> String {
    variable.map(ToString::to_string).unwrap_or_default()
}

fn numbers(items: &[ItemId]) -> Vec<i32> {
    items.iter().map(|id| id.get()).collect()
}
