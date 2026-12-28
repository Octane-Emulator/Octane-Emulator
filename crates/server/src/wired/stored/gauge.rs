//! What extras are written down as that show what a variable is beside whoever has it.

use polaris_game::ItemId;
use polaris_game::furniture::wired::{
    Audience, Bound, Extra, Gauge, GaugeKind, GaugeLooks, Holder, Setup, Showing,
};
use serde::{Deserialize, Serialize};

use super::Source;

/// The text of such an extra. One from before there was a choice does not say what has to become of the variable.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct GaugeText {
    source: i32,
    visibility: i32,
    show_mode: i32,
    show_duration_ms: i32,
    style_id: i32,
    color_id: i32,
    width_id: i32,
    segments: i32,
    default_min: i32,
    default_max: i32,
    override_min_enabled: bool,
    override_max_enabled: bool,
    override_min_target: i32,
    override_max_target: i32,
    audience_value: i32,
    category_extra: i32,
    override_min_item_id: i32,
    override_max_item_id: i32,
    audience_item_id: i32,
    icon: String,
    update_mask: Option<i32>,
    show_on_hover: bool,
    renderer_param: i32,
    stack_order: i32,
}

/// The number for what is the room's, where the other is for whoever has the variable that is shown.
const OF_ROOM: i32 = 1;

/// The number for furniture, where the other is for people.
const OF_FURNITURE: i32 = 1;

fn chosen(number: i32) -> Option<ItemId> {
    (number > 0).then(|| ItemId::new(number))
}

impl Source<'_> {
    pub(super) fn gauge(&self, kind: GaugeKind) -> Gauge {
        let Some(text) = self.own_fields::<Option<GaugeText>>().flatten() else {
            return Gauge::unset(kind);
        };
        let gauge = Gauge {
            kind,
            of: if text.source == OF_FURNITURE {
                Holder::Furni
            } else {
                Holder::User
            },
            audience: Audience::of(text.visibility),
            admits: (chosen(text.audience_item_id), text.audience_value),
            showing: Showing::of(text.show_mode),
            moments: text.update_mask.unwrap_or(Gauge::USUAL_MOMENTS),
            is_pointed_at: text.show_on_hover,
            time: text.show_duration_ms,
            looks: GaugeLooks {
                style: text.style_id,
                color: text.color_id,
                width: text.width_id,
                painter: text.renderer_param,
                segments: text.segments,
                special: text.category_extra,
            },
            least: Bound {
                number: text.default_min,
                is_variable: text.override_min_enabled,
                is_of_room: text.override_min_target == OF_ROOM,
                variable: chosen(text.override_min_item_id),
            },
            most: Bound {
                number: text.default_max,
                is_variable: text.override_max_enabled,
                is_of_room: text.override_max_target == OF_ROOM,
                variable: chosen(text.override_max_item_id),
            },
            order: text.stack_order,
            icon: text.icon,
        };
        gauge.settled()
    }
}

/// The text of such an extra, or nothing if it is another box.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let Setup::Extra(Extra::Gauge(gauge)) = setup else {
        return None;
    };
    Some(serde_json::to_string(&GaugeText::of(gauge)))
}

impl GaugeText {
    fn of(gauge: &Gauge) -> Self {
        let number = |id: Option<ItemId>| id.map_or(0, ItemId::get);
        Self {
            source: i32::from(gauge.of == Holder::Furni),
            visibility: gauge.audience.number(),
            show_mode: gauge.showing.number(),
            show_duration_ms: gauge.time,
            style_id: gauge.looks.style,
            color_id: gauge.looks.color,
            width_id: gauge.looks.width,
            segments: gauge.looks.segments,
            default_min: gauge.least.number,
            default_max: gauge.most.number,
            override_min_enabled: gauge.least.is_variable,
            override_max_enabled: gauge.most.is_variable,
            override_min_target: gauge.least.is_of_room.into(),
            override_max_target: gauge.most.is_of_room.into(),
            audience_value: gauge.admits.1,
            category_extra: gauge.looks.special,
            override_min_item_id: number(gauge.least.variable),
            override_max_item_id: number(gauge.most.variable),
            audience_item_id: number(gauge.admits.0),
            icon: gauge.icon.clone(),
            update_mask: Some(gauge.moments),
            show_on_hover: gauge.is_pointed_at,
            renderer_param: gauge.looks.painter,
            stack_order: gauge.order,
        }
    }
}
