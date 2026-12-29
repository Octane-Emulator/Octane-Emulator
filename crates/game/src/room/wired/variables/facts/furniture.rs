//! What there is to know of furniture.

use super::{packed, rounded};
use crate::floor::{Direction, Position};
use crate::furniture::details::{Details, Toner, Values};
use crate::furniture::{FloorItem, Helper, Item, ItemId, Shown};
use crate::room::Room;
use crate::room::building::has_many;
use crate::room::games::Pace;
use crate::room::visitor::Client;

/// The sort of furniture that is only there for a while.
const DOUBLE: i32 = 2;

/// How many ways furniture can be turned that is not known to be drawn facing only some.
const STRAIGHT: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

/// The ways a piece can face, in the order of their numbers.
pub(super) fn ways(piece: &FloorItem) -> Vec<Direction> {
    match piece.item.definition.drawing.facings() {
        Some(facings) => facings.iter().collect(),
        None => STRAIGHT.to_vec(),
    }
}

/// Which of them it faces. One that faces a way it cannot counts as facing the next it can.
fn way(piece: &FloorItem) -> i32 {
    let ways = ways(piece);
    let next = ways.iter().position(|&way| way >= piece.rotation);
    next.and_then(|index| i32::try_from(index).ok())
        .unwrap_or_default()
}

/// The colour something puts behind the room, if it does that.
fn toner(item: &Item) -> Option<Toner> {
    let is_one = item.definition.kind.shown == Shown::Details(Details::Toner);
    is_one.then(|| Toner::read(&item.state))
}

/// What something says of the part of a room it hides, if it hides one.
fn hidden_area(item: &Item, name: &str) -> Option<i32> {
    let is_one = item.definition.kind.shown == Shown::Details(Details::Values(Values::HiddenArea));
    let settings = is_one.then(|| Values::HiddenArea.read(&item.state))?;
    let is_on = |name| i32::from(settings.number(name) == 1);
    Some(match name {
        "~area_hide.root_x" => settings.number("rootX"),
        "~area_hide.root_y" => settings.number("rootY"),
        "~area_hide.width" => settings.number("width"),
        "~area_hide.length" => settings.number("length"),
        "~area_hide.is_invisible_furni" => is_on("invisibility"),
        "~area_hide.hiding_wallitems" => is_on("wallItems"),
        "~area_hide.inverted" => is_on("invert"),
        _ => return None,
    })
}

impl<C: Client> Room<C> {
    /// Whether something is so of a piece, or it has it.
    pub(in crate::room::wired::variables) fn has_piece_fact(&self, id: ItemId, name: &str) -> bool {
        let arrangement = &self.ground.arrangement;
        match name {
            "@can_move_freely" => self.wired.values.moves_freely(id),
            "@is_stackable" | "@can_stand_on" | "@can_sit_on" | "@can_lay_on" => {
                self.fact_of_piece(id, name) == Some(1)
            }
            "@wallitem_offset" => arrangement.wall_item(id).is_some(),
            "@gravity" => arrangement.floor_item(id).is_some(),
            _ => self.fact_of_piece(id, name).is_some(),
        }
    }

    /// The number of something about a piece. What hangs on a wall is on no square.
    pub(super) fn fact_of_piece(&self, id: ItemId, name: &str) -> Option<i32> {
        let arrangement = &self.ground.arrangement;
        let piece = arrangement.floor_item(id);
        let item = arrangement.item(id)?;
        let definition = &item.definition;
        let square = piece.map_or(Position::new(0, 0), |piece| piece.position);
        let way = || piece.map(way).unwrap_or_default();
        Some(match name {
            // The client knows what hangs on a wall by a number below zero.
            "@id" if piece.is_none() => id.get().checked_neg()?,
            "@id" => id.get(),
            "@class_id" => definition.id,
            "@height" => rounded(item.height()),
            "@state" => item.state.trim().parse().unwrap_or_default(),
            "@position_x" => square.x.into(),
            "@position_y" => square.y.into(),
            "@position" => packed(square),
            "@occupation" => (packed(square) << 8) | (way() & 0xFF),
            "@rotation" => way(),
            "@altitude" => rounded(piece.map(|piece| piece.z).unwrap_or_default()),
            "@type" if id.is_double() => DOUBLE,
            // There is no furniture that nobody sees.
            "@is_invisible" | "@type" => 0,
            "@opacity" => self.wired.opacity(None, id).into(),
            "@is_stackable" => definition.allows_stacking.into(),
            "@can_stand_on" => definition.allows_walking.into(),
            "@can_sit_on" => definition.allows_sitting.into(),
            "@can_lay_on" => definition.allows_lying.into(),
            "@wallitem_offset" => {
                let wall = arrangement.wall_item(id);
                wall.is_some_and(|item| !item.place.as_str().trim().is_empty())
                    .into()
            }
            "@dimensions.x" => definition.width.into(),
            "@dimensions.y" => definition.length.into(),
            "@owner_id" => item.owner.id,
            "@gravity" => self.wired.gravity.holds(id).into(),
            "~teleport.target_id" => item.leads_to?.get(),
            "~background_color.hue" => toner(item)?.colour()[0],
            "~background_color.saturation" => toner(item)?.colour()[1],
            "~background_color.lightness" => toner(item)?.colour()[2],
            "~clock.state" => match self.pace(id)? {
                Pace::Stopped => 0,
                Pace::Going => 1,
                Pace::Paused => 2,
            },
            "~clock.pulse_count" => self.halves_on(id)?,
            "~clock.is_game_aware" => self.pace(id).map(|_| 1)?,
            name if name.starts_with("~chest.") => {
                let chest = item.chest.as_ref()?;
                let inside = chest.inside();
                match name {
                    "~chest.locked" => inside.care.lock.is_locked.into(),
                    "~chest.is_auto_lock" => inside.care.lock.locks_itself.into(),
                    "~chest.is_open" => inside.care.access.everybody_looks.into(),
                    "~chest.is_donatable" => inside.care.access.everybody_gives.into(),
                    _ => {
                        drop(inside);
                        if name == "~chest.capacity" {
                            chest.capacity()
                        } else {
                            chest.amount()
                        }
                    }
                }
            }
            "~walk_helper.is_multi_walk" => {
                let helper = piece.filter(|_| definition.kind.helper == Some(Helper::StackAndWalk));
                has_many(helper?).into()
            }
            name if name.starts_with("~area_hide.") => hidden_area(item, name)?,
            _ => return None,
        })
    }
}
