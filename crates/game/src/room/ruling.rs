//! Furniture that decides something for the whole room, or for the part of it around it.
//!
//! Switches turn something off for as long as they are on: the camera, wired, handing each other things. Clients
//! have to know of most of them. Areas have nobody heard in them, let some people build there, or hide what is there.

use std::sync::Arc;

use super::Room;
use super::chat::Voice;
use super::ledger::Entry;
use super::packet as room_packet;
use super::visitor::{Client, VisitId, Visitor};
use crate::floor::{Direction, Position, TileState};
use crate::furniture::details::{Details, Settings, Toner, Values};
use crate::furniture::placing::Refusal;
use crate::furniture::{
    Definition, FloorItem, Item, ItemId, Nature, Owner, Rule, Shown, Stage, packet,
};

/// How many cycles the signs stay that show how far an area reaches.
const SIGNS_STAY: u32 = 6;

/// Signs somebody sees for a moment.
#[derive(Debug)]
pub(super) struct Signs {
    visit: VisitId,
    items: Vec<FloorItem>,
    cycles: u32,
}

/// The settings of an area of this sort, or `None` for anything else.
fn settings_of(item: &Item, sort: Values) -> Option<Settings> {
    let shown = Shown::Details(Details::Values(sort));
    (item.definition.kind.shown == shown).then(|| sort.read(&item.state))
}

/// Whether an area around something takes in a square.
fn reaches(settings: &Settings, from: Position, to: Position) -> bool {
    let (x, y) = (i32::from(to.x), i32::from(to.y));
    let (at_x, at_y) = (i32::from(from.x), i32::from(from.y));
    let is_within = |at: i32, value: i32, back: &str, front: &str| {
        value >= at.saturating_sub(settings.number(back))
            && value <= at.saturating_add(settings.number(front))
    };
    is_within(at_x, x, "tilesBack", "tilesFront") && is_within(at_y, y, "tilesRight", "tilesLeft")
}

/// Whether some people named with a build area include somebody.
fn names(settings: &Settings, name: &str) -> bool {
    let builders = settings.get("builders").unwrap_or_default();
    !name.is_empty() && builders.split(';').any(|builder| builder == name)
}

impl<C: Client> Room<C> {
    /// Whether something in the room rules this, being switched on.
    pub(super) fn rules(&self, rule: Rule) -> bool {
        self.ground.arrangement.rules(rule)
    }

    /// Whether somebody is not heard where they are.
    pub(super) fn is_silenced(&self, speaker: &Visitor<C>, voice: Voice) -> bool {
        let may_whisper =
            matches!(voice, Voice::Whisper(_)) && self.settings.chat.whispers_pass_silence;
        if speaker.presence.is_always_heard || may_whisper {
            return false;
        }
        let at = speaker.unit.position();
        self.ground.arrangement.floor_items().any(|item| {
            settings_of(&item.item, Values::MuteArea).is_some_and(|settings| {
                settings.get("state") == Some("1") && reaches(&settings, item.position, at)
            })
        })
    }

    /// Whether somebody may put something of theirs on a square, or move it there from another.
    pub(super) fn check_build(
        &self,
        visit: VisitId,
        item: &Item,
        from: Option<&FloorItem>,
        (to, rotation): (Position, Direction),
    ) -> Result<(), Refusal> {
        let tile = self.ground.layout.tile(to).ok_or(Refusal::NoSpace)?;
        if tile.state() == TileState::Invalid {
            return Err(Refusal::NoSpace);
        }
        let visitor = self.visitor(visit).ok_or(Refusal::NoRights)?;
        if visitor.keys.moves_furniture || self.check_rights(visit).is_ok() {
            return Ok(());
        }
        if let Some(space) = self.space_of(visit) {
            let moving = FloorItem {
                item: item.clone(),
                position: to,
                rotation,
                z: 0.0,
            };
            let may = self.may_furnish(visit, space, &moving, from);
            return may.then_some(()).ok_or(Refusal::NoRights);
        }
        let is_theirs = item.owner.id == visitor.profile.id;
        let mut areas = self.ground.arrangement.floor_items().filter_map(|area| {
            let settings = settings_of(&area.item, Values::BuildArea)?;
            let is_here = reaches(&settings, area.position, to);
            (is_here && names(&settings, &visitor.profile.name)).then_some((area, settings))
        });
        let (area, settings) = areas.next().ok_or(Refusal::NoRights)?;
        let may_move = is_theirs
            && !item.definition.kind.needs_rights
            && from.is_none_or(|from| reaches(&settings, area.position, from.position));
        may_move.then_some(()).ok_or(Refusal::NoRights)
    }

    /// Gives those who could build in an area back what they have there, once it does not reach there any more.
    pub(super) fn close_area(&mut self, was: &FloorItem) {
        let Some(before) = settings_of(&was.item, Values::BuildArea) else {
            return;
        };
        let now = self.ground.arrangement.floor_item(was.item.id);
        let now = now.and_then(|now| {
            let settings = settings_of(&now.item, Values::BuildArea)?;
            Some((now.position, settings))
        });
        // Whoever is not named any more keeps what they have there, as in the emulator.
        let builders = now.as_ref().map_or(&before, |(_, settings)| settings);
        let is_left = |item: &FloorItem| {
            item.item.id != was.item.id
                && names(builders, &item.item.owner.name)
                && item.footprint().any(|square| {
                    reaches(&before, was.position, square)
                        && !now
                            .as_ref()
                            .is_some_and(|(at, settings)| reaches(settings, *at, square))
                })
        };
        let items = self.ground.arrangement.floor_items();
        let left = items.filter(|item| is_left(item) && !self.is_opening(item.item.id));
        let left: Vec<ItemId> = left.map(|item| item.item.id).collect();
        let mut taken = Vec::new();
        for id in left {
            taken.extend(self.take_out(id));
        }
        if !taken.is_empty() {
            self.ledger.enter(Entry::Cleared(taken));
        }
    }

    /// Shows somebody for a moment how far an area reaches that they have just set.
    pub(super) fn mark_area(&mut self, visit: VisitId, id: ItemId, sign: &Arc<Definition>) {
        let Some(area) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let settings = settings_of(&area.item, Values::MuteArea)
            .or_else(|| settings_of(&area.item, Values::BuildArea));
        let Some(settings) = settings else {
            return;
        };
        let tiles = self.ground.layout.tiles().filter(|tile| {
            tile.state() != TileState::Invalid && reaches(&settings, area.position, tile.position())
        });
        let items: Vec<FloorItem> = tiles
            .zip(1..)
            .map(|(tile, number)| FloorItem {
                item: signpost(ItemId::new(-number), sign),
                position: tile.position(),
                rotation: Direction::North,
                z: tile.stack_height(),
            })
            .collect();
        for packet in self
            .sound(packet::floor_items(items.iter()))
            .into_iter()
            .flatten()
        {
            self.tell_one(visit, Ok(packet));
        }
        self.signs.push(Signs {
            visit,
            items,
            cycles: SIGNS_STAY,
        });
    }

    /// Takes away the signs that have been there long enough.
    pub(super) fn run_signs(&mut self, cycles: u32) {
        if self.signs.is_empty() {
            return;
        }
        for signs in &mut self.signs {
            signs.cycles = signs.cycles.saturating_sub(cycles);
        }
        let gone: Vec<Signs> = self.signs.extract_if(.., |s| s.cycles == 0).collect();
        for signs in gone {
            for item in &signs.items {
                self.tell_one(signs.visit, packet::box_removed(item));
            }
        }
    }

    /// Lets everybody know what something has come to decide for the room, if it does. It has another state, was
    /// put down, or is gone.
    pub(super) fn heed(&mut self, item: &Item) {
        if settings_of(item, Values::HiddenArea).is_some() {
            let is_there = self.ground.arrangement.item(item.id).is_some();
            self.tell(hidden_area(item, is_there));
        }
        if item.definition.kind.shown == Shown::Details(Details::Toner) {
            self.ledger.enter(Entry::Toned(self.toned()));
        }
        let rule = match item.definition.kind.nature {
            Nature::Ruling(rule) => Some(rule),
            _ => None,
        };
        if rule == Some(Rule::Unseen) || item.definition.is_invisible {
            self.tell(self.unseen());
            self.tell_rules();
        }
        match rule {
            Some(Rule::HandItems) => {
                self.tell(room_packet::hands_are_tied(
                    self.id.get(),
                    self.rules(Rule::HandItems),
                ));
                self.tell_rules();
            }
            Some(Rule::Chooser) => self.tell_rules(),
            Some(Rule::Camera) => {
                self.tell_rules();
                self.ledger
                    .enter(Entry::CameraOff(self.rules(Rule::Camera)));
            }
            Some(Rule::KickWars) => {
                let is_on = self.rules(Rule::KickWars);
                self.ledger.enter(Entry::KickWars(is_on));
            }
            _ => {}
        }
    }

    /// The colour behind the room on a photo, which is black unless something says otherwise.
    pub(super) fn toned(&self) -> [u8; 3] {
        let items = self.ground.arrangement.floor_items();
        let toners =
            items.filter(|item| item.item.definition.kind.shown == Shown::Details(Details::Toner));
        let mut colours = toners.filter_map(|item| Toner::read(&item.item.state).on_photos());
        colours.next().unwrap_or_default()
    }

    /// What is not to be seen, if anything is on that hides it.
    pub(super) fn unseen(&self) -> Result<polaris_protocol::Packet, polaris_protocol::WriteError> {
        let is_on = self.rules(Rule::Unseen);
        let items = self.ground.arrangement.floor_items();
        let hidden = items.filter(|item| is_on && item.item.definition.is_invisible);
        let hidden: Vec<ItemId> = hidden.map(|item| item.item.id).collect();
        room_packet::unseen(self.id.get(), is_on, &hidden)
    }

    /// What rules the room, as it is told to somebody.
    fn rules_for(
        &self,
        visitor: &Visitor<C>,
    ) -> Result<polaris_protocol::Packet, polaris_protocol::WriteError> {
        room_packet::ruling(&room_packet::Ruling {
            ties_hands: self.rules(Rule::HandItems),
            hides_people: self.rules(Rule::Chooser),
            moves_furniture: visitor.keys.moves_furniture,
            hides_unseen: self.rules(Rule::Unseen),
            forbids_photos: self.rules(Rule::Camera),
        })
    }

    fn tell_rules(&self) {
        for visitor in &self.visitors {
            if let Some(packet) = self.sound(self.rules_for(visitor)) {
                visitor.client.send(&packet);
            }
        }
    }

    /// Tells whoever has just come in what rules the room.
    pub(super) fn explain_rules(&self) {
        let Some(newcomer) = self.visitors.last() else {
            return;
        };
        let items = self.ground.arrangement.floor_items();
        let hidden = items.filter(|item| {
            let settings = settings_of(&item.item, Values::HiddenArea);
            settings.is_some_and(|settings| settings.number("state") == 1)
        });
        let hidden: Vec<_> = hidden.map(|item| hidden_area(&item.item, true)).collect();
        let packets = std::iter::once(self.unseen()).chain(hidden).chain([
            room_packet::hands_are_tied(self.id.get(), self.rules(Rule::HandItems)),
            self.rules_for(newcomer),
        ]);
        for packet in packets {
            if let Some(packet) = self.sound(packet) {
                newcomer.client.send(&packet);
            }
        }
        // The hotel does not know until the first is in.
        if self.visitors.len() == 1 {
            if self.rules(Rule::KickWars) {
                self.ledger.enter(Entry::KickWars(true));
            }
            if self.rules(Rule::Camera) {
                self.ledger.enter(Entry::CameraOff(true));
            }
            let toned = self.toned();
            if toned != [0; 3] {
                self.ledger.enter(Entry::Toned(toned));
            }
        }
    }
}

/// The part of a room something hides, or does not any more.
fn hidden_area(
    item: &Item,
    is_there: bool,
) -> Result<polaris_protocol::Packet, polaris_protocol::WriteError> {
    let settings = Values::HiddenArea.read(&item.state);
    let number = |name| settings.number(name);
    room_packet::hidden_area(&room_packet::HiddenArea {
        item: item.id,
        is_on: is_there && number("state") == 1,
        root: (number("rootX"), number("rootY")),
        size: (number("width"), number("length")),
        is_inverted: number("invert") == 1,
        hides_walls: number("wallItems") == 1,
        is_unseen: number("invisibility") == 1,
    })
}

/// A sign that is nobody's and stands nowhere.
fn signpost(id: ItemId, sign: &Arc<Definition>) -> Item {
    Item {
        id,
        definition: Arc::clone(sign),
        owner: Owner {
            id: -1,
            name: "System".into(),
        },
        borrower: None,
        state: "1".to_owned(),
        limited: None,
        rented_for: -1,
        allows_underpass: false,
        stage: Stage::default(),
        leads_to: None,
        crest: None,
        colour: None,
        video: None,
        growth: None,
    }
}
