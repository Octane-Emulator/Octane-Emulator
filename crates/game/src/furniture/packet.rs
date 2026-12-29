//! What the clients are told about furniture.
//!
//! The layouts are the reference implementation's, checked byte for byte against what it sends.

use std::borrow::Cow;
use std::collections::BTreeMap;

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::chest::write_look;
use super::details::{self, Details};
use super::dimmer::{Light, Lights};
use super::gift::Gift;
use super::item::{FloorItem, Item, ItemId, Stage, WallItem};
use super::kind::{Helper, Nature, Shown};
use super::note;
use super::placing::Refusal;
use crate::floor::{Tells, Tile, height};
use crate::room::has_many;

const STACK_HEIGHTS: Header = Header::new(558);
const WALL_ITEMS: Header = Header::new(1369);
const FLOOR_ITEMS_REMOVED: Header = Header::new(1451);
const RECOLOURED: Header = Header::new(181);
const ITEM_STATES: Header = Header::new(1453);
const FLOOR_ITEM_ADDED: Header = Header::new(1534);
const FLOOR_ITEMS: Header = Header::new(1778);
const BUBBLE_ALERT: Header = Header::new(1992);
const WALL_ITEM_CHANGED: Header = Header::new(2009);
const WALL_ITEM_ADDED: Header = Header::new(2187);
const WALL_ITEMS_REMOVED: Header = Header::new(2204);
const ITEM_STATE: Header = Header::new(2376);
const ITEM_DATA: Header = Header::new(2547);
const ITEM_STATE_NUMBER: Header = Header::new(3431);
const FLOOR_ITEM_REMOVED: Header = Header::new(2703);
const RELINKED: Header = Header::new(10303);
const NOTE: Header = Header::new(2202);
const LIGHTS: Header = Header::new(2710);
const TO_BE_LOST: Header = Header::new(3488);
const WALL_ITEM_REMOVED: Header = Header::new(3208);
const FLOOR_ITEM_CHANGED: Header = Header::new(3776);

/// How many pieces one packet describes. A room holds more than a packet does.
const ITEMS_IN_A_PACKET: usize = 250;

/// How many squares one packet tells of: it counts them in a byte.
const SQUARES_IN_A_PACKET: usize = 127;

/// What says that a state is a list of texts.
const LISTED: i32 = 2;

/// What says that two numbers come after the state: how far something is from breaking, or how long a plant still has.
const TWO_NUMBERS: i32 = 7;

/// What says that a state is made up of names and what each stands for.
const NAMED: i32 = 1;

/// The flag on a state that says the piece is one of a limited edition.
const LIMITED_FLAG: i32 = 256;

/// Everything that stands on the floor, in as many packets as it takes. An empty room takes one.
///
/// # Errors
///
/// [`WriteError`] when a state is too long to send.
pub fn floor_items<'a>(
    items: impl ExactSizeIterator<Item = &'a FloorItem>,
) -> Result<Vec<Packet>, WriteError> {
    let items: Vec<&FloorItem> = items.collect();
    if items.is_empty() {
        return Ok(vec![some_floor_items(&[])?]);
    }
    items
        .chunks(ITEMS_IN_A_PACKET)
        .map(some_floor_items)
        .collect()
}

fn some_floor_items(items: &[&FloorItem]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(FLOOR_ITEMS, 8 + items.len() * 96);
    owners(&mut packet, items.iter().map(|item| &item.item))?;
    packet.write_i32(length(items.len()));
    for item in items {
        floor_item(&mut packet, item, true)?;
    }
    Packet::seal(packet)
}

/// Everything that hangs on the walls.
///
/// # Errors
///
/// [`WriteError`] when there is too much of it to send.
pub fn wall_items<'a>(
    items: impl ExactSizeIterator<Item = &'a WallItem> + Clone,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(WALL_ITEMS, 8 + items.len() * 96);
    owners(&mut packet, items.clone().map(|item| &item.item))?;
    packet.write_i32(length(items.len()));
    for item in items {
        wall_item(&mut packet, item)?;
    }
    Packet::seal(packet)
}

/// Whose the pieces that follow are: they themselves carry only a number.
fn owners<'a>(
    packet: &mut PacketWriter,
    items: impl Iterator<Item = &'a Item>,
) -> Result<(), WriteError> {
    let owners: BTreeMap<i32, &str> = items
        // What is only a double is nobody's.
        .filter(|item| !item.id.is_double())
        .map(|item| (item.owner.id, &*item.owner.name))
        .collect();
    packet.write_i32(length(owners.len()));
    for (id, name) in owners {
        packet.write_i32(id);
        packet.write_string(name)?;
    }
    Ok(())
}

/// Something was put on the floor.
///
/// # Errors
///
/// [`WriteError`] when its state is too long to send.
pub fn floor_item_added(item: &FloorItem) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(FLOOR_ITEM_ADDED, 128);
    floor_item(&mut packet, item, true)?;
    packet.write_string(&item.item.owner.name)?;
    Packet::seal(packet)
}

/// Something on the floor has moved, or changed in some other way.
///
/// # Errors
///
/// [`WriteError`] when its state is too long to send.
pub fn floor_item_changed(item: &FloorItem) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(FLOOR_ITEM_CHANGED, 128);
    floor_item(&mut packet, item, false)?;
    Packet::seal(packet)
}

/// Something was taken off the floor.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn floor_item_removed(item: &FloorItem) -> Result<Packet, WriteError> {
    floor_item_gone(item, item.item.owner.id)
}

/// Something is gone from the floor that goes to nobody: the box of a gift that has been opened, or what was
/// only rented.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn box_removed(item: &FloorItem) -> Result<Packet, WriteError> {
    floor_item_gone(item, 0)
}

fn floor_item_gone(item: &FloorItem, to: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(FLOOR_ITEM_REMOVED, 24);
    packet.write_string(&item.item.id.shown().to_string())?;
    // Whether it ran out, as something rented does.
    packet.write_bool(false);
    packet.write_i32(to);
    // How long the client waits before it takes it away.
    packet.write_i32(0);
    packet.write_bool(false);
    Packet::seal(packet)
}

/// These are gone from the floor, all at once.
///
/// # Errors
///
/// [`WriteError`] when there are more of them than a packet holds.
pub fn floor_items_removed(items: &[ItemId], by: i32) -> Result<Packet, WriteError> {
    items_removed(FLOOR_ITEMS_REMOVED, items, by)
}

/// These are gone from the walls, all at once.
///
/// # Errors
///
/// [`WriteError`] when there are more of them than a packet holds.
pub fn wall_items_removed(items: &[ItemId], by: i32) -> Result<Packet, WriteError> {
    items_removed(WALL_ITEMS_REMOVED, items, by)
}

/// Whom clients are told that several things were taken by when wired has done it. It is zero when they have all gone
/// back to their owner.
pub const WIRED: i32 = -1;

fn items_removed(header: Header, items: &[ItemId], by: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(header, items.len() * 4 + 9);
    packet.write_i32(length(items.len()));
    for item in items {
        packet.write_i32(item.shown());
    }
    // Who took them. It is nobody in particular when they have all gone back to their owner.
    packet.write_i32(by);
    // Whether it was done through the list of furniture nobody can see.
    packet.write_bool(false);
    Packet::seal(packet)
}

/// Something was hung on a wall.
///
/// # Errors
///
/// [`WriteError`] when its state is too long to send.
pub fn wall_item_added(item: &WallItem) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(WALL_ITEM_ADDED, 128);
    wall_item(&mut packet, item)?;
    packet.write_string(&item.item.owner.name)?;
    Packet::seal(packet)
}

/// Something on a wall has moved, or changed in some other way.
///
/// # Errors
///
/// [`WriteError`] when its state is too long to send.
pub fn wall_item_changed(item: &WallItem) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(WALL_ITEM_CHANGED, 128);
    wall_item(&mut packet, item)?;
    packet.write_string(&item.item.owner.id.to_string())?;
    Packet::seal(packet)
}

/// What a note says, for somebody who reads it.
///
/// # Errors
///
/// [`WriteError`] when that is too long to send.
pub fn note(item: &Item) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(NOTE, 128);
    packet.write_string(&item.id.shown().to_string())?;
    packet.write_string(&item.state)?;
    Packet::seal(packet)
}

/// Something was taken off a wall.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn wall_item_removed(item: &WallItem) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(WALL_ITEM_REMOVED, 20);
    packet.write_string(&item.item.id.shown().to_string())?;
    packet.write_i32(item.item.owner.id);
    packet.write_bool(false);
    Packet::seal(packet)
}

/// Whether somebody means it, before they pick up what remembers something. Their client asks them.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn values_would_be_lost(id: ItemId, is_on_wall: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(TO_BE_LOST, 84);
    packet.write_bool_as_i32(is_on_wall);
    packet.write_i32(id.shown());
    packet.write_string("wiredfurni.variables.pickup.title")?;
    packet.write_string("wiredfurni.variables.pickup.body")?;
    Packet::seal(packet)
}

/// Something has another state, and is otherwise as it was. A state that is no number is sent as
/// zero.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn item_state(id: ItemId, state: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(ITEM_STATE, 8);
    packet.write_i32(id.shown());
    packet.write_i32(state.parse().unwrap_or(0));
    Packet::seal(packet)
}

/// Something is shown in another state than its own.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn item_state_number(id: ItemId, state: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(ITEM_STATE_NUMBER, 8);
    packet.write_i32(id.shown());
    packet.write_i32(state);
    Packet::seal(packet)
}

/// Whether somebody has had two teleporters lead to each other.
///
/// # Errors
///
/// None in practice: there is no text in it.
pub fn relinked(is_done: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(RELINKED, 4);
    packet.write_i32(i32::from(!is_done));
    Packet::seal(packet)
}

/// How a room is lit, and its dimmer, if it has one.
///
/// # Errors
///
/// [`WriteError`] when a colour is too long to send.
pub fn lights(lights: &Lights, dimmer: Option<&Item>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(LIGHTS, 104);
    let told = lights.in_order();
    packet.write_i32(length(told.len()));
    packet.write_i32(lights.that_is_on().map_or(1, |light| light.number));
    for light in told {
        packet.write_i32(light.number);
        packet.write_i32(if light.is_behind { 2 } else { 1 });
        packet.write_string(&light.colour)?;
        packet.write_i32(light.brightness);
    }
    let shining = dimmer.and_then(|dimmer| Light::read(&dimmer.state));
    packet.write_bool(shining.is_some_and(|light| light.is_on));
    packet.write_i32(dimmer.map_or(0, |dimmer| dimmer.id.shown()));
    // Only the hotel's own client reads on from here.
    packet.write_i32(length(told.len()));
    for light in told {
        packet.write_bool(light.spares_lamps);
    }
    Packet::seal(packet)
}

/// Some things on the floor have other states, and are otherwise as they were.
///
/// # Errors
///
/// [`WriteError`] when the states are too long to send.
pub fn item_states(items: &[&FloorItem]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(ITEM_STATES, 4 + items.len() * 12);
    packet.write_i32(length(items.len()));
    for item in items {
        packet.write_i32(item.item.id.shown());
        state(&mut packet, &item.item)?;
    }
    Packet::seal(packet)
}

/// Something on the floor has another state, told in full.
///
/// # Errors
///
/// [`WriteError`] when the state is too long to send.
pub fn item_data(item: &Item) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(ITEM_DATA, 32);
    packet.write_string(&item.id.shown().to_string())?;
    state(&mut packet, item)?;
    Packet::seal(packet)
}

/// How high things stand now on some squares, in as many packets as it takes.
///
/// # Errors
///
/// None that can happen: the packets are of a few hundred bytes at most.
pub fn stack_heights(tiles: &[Tile], tells: Tells) -> Result<Vec<Packet>, WriteError> {
    tiles
        .chunks(SQUARES_IN_A_PACKET)
        .map(|tiles| {
            let mut packet = PacketWriter::with_capacity(STACK_HEIGHTS, 1 + tiles.len() * 4);
            packet.write_u8(byte(tiles.len()));
            for tile in tiles {
                packet.write_u8(byte(tile.position().x));
                packet.write_u8(byte(tile.position().y));
                packet.write_i16(tells.of(*tile));
            }
            Packet::seal(packet)
        })
        .collect()
}

/// Something could not be put where somebody wanted it.
///
/// # Errors
///
/// None that can happen: the packet is of a few dozen bytes.
pub fn refusal(why: Refusal) -> Result<Packet, WriteError> {
    objection(why.text())
}

/// Something has not been given another colour, for a reason that has this name in the client's texts.
///
/// # Errors
///
/// None that can happen: the packet is of a few dozen bytes.
pub fn not_recoloured(why: &str) -> Result<Packet, WriteError> {
    objection(&format!("builder.recolor.error.{why}"))
}

fn objection(text: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(BUBBLE_ALERT, 80);
    packet.write_string("furni_placement_error")?;
    packet.write_i32(1);
    packet.write_string("message")?;
    packet.write_string(text)?;
    Packet::seal(packet)
}

/// These are all of another colour now.
///
/// # Errors
///
/// None that can happen: the packet is of a few thousand bytes at most.
pub fn recoloured(items: &[ItemId], colour: [u8; 3]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(RECOLOURED, 14 + items.len() * 4);
    packet.write_i32(1);
    packet.write_i32(length(items.len()));
    for item in items {
        packet.write_i32(item.shown());
    }
    for part in colour {
        packet.write_i16(part.into());
    }
    Packet::seal(packet)
}

fn floor_item(
    packet: &mut PacketWriter,
    floor: &FloorItem,
    is_new: bool,
) -> Result<(), WriteError> {
    let item = &floor.item;
    let definition = &item.definition;

    packet.write_i32(item.id.shown());
    packet.write_i32(definition.sprite);
    packet.write_i32(i32::from(floor.position.x));
    packet.write_i32(i32::from(floor.position.y));
    packet.write_i32(i32::from(floor.rotation.rotation()));
    packet.write_string(&height::text(floor.z))?;
    // How high it is, for what the client puts people on.
    if definition.kind.is_one_high || definition.name == "gnome_box" {
        packet.write_string("1.0")?;
    } else if definition.allows_walking || definition.allows_sitting {
        packet.write_string(&height::text(item.height()))?;
    } else {
        packet.write_string("")?;
    }

    // Most furniture has nothing to say here, and says so with another number once it is known.
    packet.write_i32(match definition.kind.extra {
        _ if definition.kind.shown == Shown::Gift => Gift::read(&item.state).look(),
        1 if !is_new => 0,
        _ if definition.kind.helper == Some(Helper::Walk) => has_many(floor).into(),
        extra => extra,
    });
    state(packet, item)?;
    packet.write_i32(item.rented_for);
    abilities(packet, item);
    Ok(())
}

fn wall_item(packet: &mut PacketWriter, wall: &WallItem) -> Result<(), WriteError> {
    let item = &wall.item;
    packet.write_string(&item.id.shown().to_string())?;
    packet.write_i32(item.definition.sprite);
    packet.write_string(wall.place.as_str())?;
    packet.write_string(if item.definition.kind.nature == Nature::Note {
        note::seen(&item.state)
    } else {
        &item.state
    })?;
    packet.write_i32(item.rented_for);
    abilities(packet, item);
    Ok(())
}

/// What can be done with a piece, and by whom.
fn abilities(packet: &mut PacketWriter, item: &Item) {
    let definition = &item.definition;
    packet.write_i32(item.usage().number());
    packet.write_i32(item.owner.id);
    packet.write_i32(i32::from(definition.allows_stacking));
    packet.write_i32(i32::from(definition.allows_sitting));
    packet.write_i32(i32::from(definition.allows_lying));
    packet.write_i32(i32::from(definition.allows_walking));
    packet.write_i32(i32::from(definition.width));
    packet.write_i32(i32::from(definition.length));
    packet.write_i32(item.leads_to.map_or(0, ItemId::shown));
}

/// The state of a piece as the client draws it, and its number in a limited edition.
///
/// # Errors
///
/// [`WriteError`] when the state is too long to send.
pub fn state(packet: &mut PacketWriter, item: &Item) -> Result<(), WriteError> {
    if let Some(chest) = &item.chest {
        let limited = item.limited.map_or(0, |_| LIMITED_FLAG);
        write_look(packet, chest, &item.state, limited)?;
        edition(packet, item);
        return Ok(());
    }
    if let Some(scores) = &item.scores {
        let limited = item.limited.map_or(0, |_| LIMITED_FLAG);
        scores.write(packet, &item.state, limited)?;
        edition(packet, item);
        return Ok(());
    }
    let without_tabs;
    let shown = match item.definition.kind.shown {
        Shown::AsSaved if item.definition.kind.nature == Nature::Note => {
            without_tabs = item.state.replace('\t', "");
            &*without_tabs
        }
        Shown::AsSaved => item.state.as_str(),
        Shown::BeforeTab => match item.state.split('\t').next() {
            Some(time) if time.parse::<i32>().is_ok() => time,
            _ => "0",
        },
        Shown::BeforeSemicolon => item.state.split(';').next().unwrap_or_default(),
        Shown::Lamp if matches!(item.state.as_bytes(), [b'0'..=b'9']) => &item.state,
        Shown::Nothing if item.stage == Stage::Open => "1",
        Shown::Nothing if item.stage == Stage::Busy => "2",
        Shown::Nothing
        | Shown::Lamp
        | Shown::Special
        | Shown::Details(_)
        | Shown::Cracks
        | Shown::Gift => "0",
    };
    let limited = if item.limited.is_some() {
        LIMITED_FLAG
    } else {
        0
    };
    let crest = item.crest.as_ref();
    let crest = crest.and_then(|crest| Some((crest.guild, crest.look.as_ref()?)));
    if let Some(growth) = item.growth {
        packet.write_i32(TWO_NUMBERS | limited);
        packet.write_string(&item.state)?;
        packet.write_i32(growth.thirsty_in);
        packet.write_i32(growth.dies_in);
    } else if let Shown::Details(details) = item.definition.kind.shown {
        let state = match (details, &item.video) {
            (Details::Video, Some(video)) => Cow::Owned(details::poster(video)),
            (Details::Video, None) => Cow::Borrowed(""),
            _ => item.saved_state(),
        };
        details::write(packet, details, &state, limited)?;
    } else if item.definition.kind.shown == Shown::Cracks {
        let definition = &item.definition;
        let blows = item.state.parse().unwrap_or(0);
        let cracks = definition.service.cracks.as_ref();
        packet.write_i32(TWO_NUMBERS | limited);
        let look = cracks.map(|cracks| cracks.look(blows, definition.states));
        packet.write_string(look.as_deref().unwrap_or("0"))?;
        packet.write_i32(blows);
        packet.write_i32(cracks.map_or(0, |cracks| cracks.blows));
    } else if item.definition.kind.shown == Shown::Gift {
        packet.write_i32(NAMED | limited);
        card(packet, item)?;
    } else if let Some((guild, look)) = crest {
        packet.write_i32(LISTED | limited);
        let guild = guild.to_string();
        let (first, second) = &look.colours;
        let said = [shown, &guild, &look.badge, first, second];
        packet.write_i32(length(said.len()));
        for text in said {
            packet.write_string(text)?;
        }
    } else {
        packet.write_i32(limited);
        packet.write_string(shown)?;
    }
    edition(packet, item);
    Ok(())
}

/// Which copy of a limited edition something is, if it is one.
fn edition(packet: &mut PacketWriter, item: &Item) {
    if let Some(limited) = item.limited {
        packet.write_i32(limited.number);
        packet.write_i32(limited.of);
    }
}

/// What the card of a gift says, and whether the box bursts open.
fn card(packet: &mut PacketWriter, item: &Item) -> Result<(), WriteError> {
    let gift = Gift::read(&item.state);
    let is_bursting = item.stage == Stage::Bursting;
    let said = [
        ("EXTRA_PARAM", ""),
        ("MESSAGE", &gift.message),
        ("PURCHASER_NAME", &gift.sender.0),
        ("PURCHASER_FIGURE", &gift.sender.1),
        ("PRODUCT_CODE", ""),
        ("state", if is_bursting { "1" } else { "0" }),
        // The client warns of what is written on any other.
        (
            "TRUSTED_SENDER",
            if gift.is_trusted { "true" } else { "false" },
        ),
    ];
    packet.write_i32(length(said.len()));
    for (name, value) in said {
        packet.write_string(name)?;
        packet.write_string(value)?;
    }
    Ok(())
}

/// A count as the wire has it. One too large for it is a packet too large to send in any case.
pub(super) fn length(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

/// A small number as the wire has it. A floor is at most 256 squares a side, and a packet tells of
/// no more than 127 of them, so nothing is given up.
fn byte(value: impl TryInto<u8>) -> u8 {
    value.try_into().unwrap_or(u8::MAX)
}
