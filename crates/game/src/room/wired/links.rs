//! Links: one stack having others go off that lie in the same room or in another.
//!
//! What a stack sends through a Link is handed to the hotel, which knows where the others are that hear it and
//! has it [delivered](Delivery) there. The room only knows of its own Links whether [anything](Links::connect)
//! hears them. What arrives is something that happens by itself, like time: nobody has done it.
//!
//! Two rooms can send things back and forth for ever. Everything that is sent says how many Links it has come
//! through because of the first, and there is only so much a room sends and receives in a second. What waits before
//! it is sent has come through none, in the emulator as well. And no effect goes off twice because of the same
//! [thing](Errand), however it comes back to it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::Room;
use super::event::{Cause, Event};
use super::packet as wired_packet;
use super::stack::{self, Scene, Stack};
use super::variables::scopes::{Luggage, ScopeId};
use super::wording::Caught;
use crate::furniture::wired::{
    Extra, Frame, FurniSource, Intake, Letter, Parcel, Picks, Row, Setup, Speaker, Subject,
    Trigger, Worth,
};
use crate::furniture::{ItemId, Nature, packet};
use crate::room::ledger::Entry;
use crate::room::rights::Rights;
use crate::room::visitor::{Client, VisitId};

/// How many cycles are counted together: a second.
const SECOND: u64 = 2;

/// What is said of something nobody said, and of what a stack has no name for.
const NOTHING: &str = "null";

/// What is said of a number there is not.
const NO_NUMBER: &str = "-1";

/// How much may go through Links.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkRules {
    /// How many Links something may come through because of what was sent through the first.
    pub hops: u32,
    /// How much a room may send in a second, each Link by itself.
    pub sends: u32,
    /// How much it may receive.
    pub receives: u32,
}

impl Default for LinkRules {
    fn default() -> Self {
        Self {
            hops: 10,
            sends: 50,
            receives: 100,
        }
    }
}

/// What had something sent through a first Link, whatever it has come through since: something that happened in a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Errand {
    room: i32,
    /// Which opening of the room that was in, for occasions are counted anew in each.
    opening: u64,
    occasion: u64,
}

/// Something that a stack has sent through a Link, for whatever hears it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shipment {
    /// The Link.
    pub link: ItemId,
    /// Whose that is.
    pub owner: i32,
    /// What it is.
    pub parcel: Parcel,
    /// How many Links it comes through with this one, because of what was sent first.
    pub hops: u32,
    /// What that was sent for.
    pub errand: Errand,
}

/// Something that comes out of a Link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    /// The Link.
    pub link: ItemId,
    /// What was sent, and through which other.
    pub shipment: Shipment,
    /// The room that was sent in.
    pub from: i32,
}

/// What somebody wants with a Link of theirs. The hotel sees to it, if it is theirs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkWish {
    /// To see how it is set, and which networks there are.
    Show,
    /// To have it on a network, by the number that was typed, and whether it is to hear itself.
    Connect(String, bool),
    /// To have a new network of this name.
    Found(String),
    /// To call one something else.
    Rename(String, String),
    /// To do away with one.
    Dissolve(String),
    /// To see what is on one.
    List(String),
}

/// Whether somebody may have what they want with a Link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkStanding {
    /// They may.
    Theirs,
    /// It is not theirs, or they have no rights where it is.
    NotTheirs,
    /// There is no such Link there.
    Gone,
}

/// What came out of a Link and had a stack go off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Arrival {
    /// How many Links it has come through.
    hops: u32,
    /// The room it was sent in.
    pub(super) from: i32,
    /// What it has written into messages, by the names of the places.
    pub(super) written: Vec<(String, String)>,
}

/// The Links of a room.
#[derive(Debug, Default)]
pub(super) struct Links {
    /// Those that something hears, by whose they are.
    heard: BTreeMap<i32, BTreeSet<ItemId>>,
    sent: Tally,
    received: Tally,
}

impl Links {
    /// Of all Links of somebody, these are the ones that something hears.
    pub(super) fn connect(&mut self, owner: i32, links: impl IntoIterator<Item = ItemId>) {
        let links: BTreeSet<ItemId> = links.into_iter().collect();
        if links.is_empty() {
            self.heard.remove(&owner);
        } else {
            self.heard.insert(owner, links);
        }
    }

    fn is_heard(&self, owner: i32, link: ItemId) -> bool {
        let links = self.heard.get(&owner);
        links.is_some_and(|links| links.contains(&link))
    }
}

/// Counts something in a second, which begins with the first that is counted after the last one.
#[derive(Debug, Default)]
struct Tally {
    since: Option<u64>,
    count: u32,
}

impl Tally {
    /// Whether there may be one more in this cycle, if there may be so many.
    fn admits(&mut self, cycle: u64, most: u32) -> bool {
        if self.since.is_none_or(|since| cycle >= since + SECOND) {
            *self = Self {
                since: Some(cycle),
                count: 0,
            };
        }
        let is_admitted = self.count < most;
        self.count += u32::from(is_admitted);
        is_admitted
    }
}

impl<C: Client> Room<C> {
    /// Of all Links of somebody, only these are heard by anything from now on.
    pub(in crate::room) fn connect_links(&mut self, owner: i32, links: Vec<ItemId>) {
        self.wired.links.connect(owner, links);
    }

    fn is_link(&self, id: ItemId) -> bool {
        let item = self.ground.arrangement.item(id);
        item.is_some_and(|item| item.definition.kind.nature == Nature::Link)
    }

    /// Somebody uses a Link. Whoever it belongs to has their window for it opened, be it that they may do nothing
    /// there, and of the others those who may do something are told whose it is.
    pub(in crate::room) fn touch_link(&self, visit: VisitId, id: ItemId) {
        let (Some(visitor), Some(link)) = (self.visitor(visit), self.ground.arrangement.item(id))
        else {
            return;
        };
        if visitor.profile.id == link.owner.id {
            self.tell_one(visit, wired_packet::open_link(id));
        } else if visitor.rights != Rights::None {
            self.tell_one(visit, wired_packet::not_their_link());
        }
    }

    /// Somebody wants something with a Link. The hotel sees to it, and is told whether they may.
    pub(in crate::room) fn wish_for_link(&self, visit: VisitId, id: ItemId, wish: LinkWish) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let link = self.ground.arrangement.item(id);
        let link = link.filter(|_| self.is_link(id));
        let standing = match link {
            None => LinkStanding::Gone,
            Some(link) if link.owner.id == visitor.profile.id && visitor.rights != Rights::None => {
                LinkStanding::Theirs
            }
            Some(_) => LinkStanding::NotTheirs,
        };
        self.ledger.enter(Entry::Wished(visit, id, wish, standing));
    }

    /// Sends a message through Links.
    pub(super) fn send_letter(&mut self, scene: &Scene, effect: ItemId, letter: &Letter) {
        let links = self.links_for(effect, &letter.links, scene, |speaker| speaker.messages);
        if links.is_empty() {
            return;
        }
        let text = if letter.is_typed {
            self.worded(letter.text.clone(), scene)
        } else {
            let said = scene.event.said.as_deref();
            said.unwrap_or(NOTHING).to_owned()
        };
        self.send_through(&links, &Parcel::message(&text), scene);
    }

    /// Sends a frame through Links.
    pub(super) fn send_frame(&mut self, scene: &Scene, effect: ItemId, frame: &Frame) {
        let links = self.links_for(effect, &frame.links, scene, |speaker| speaker.frames);
        if links.is_empty() {
            return;
        }
        let mut rows = Vec::with_capacity(frame.rows.len());
        for row in &frame.rows {
            if let Some(text) = self.text_of(row, &frame.furni, scene) {
                rows.push((row.key.clone(), text));
            }
        }
        self.send_through(&links, &Parcel::frame(rows), scene);
    }

    /// The Links an effect sends through: its own, and then those of the speakers beside it.
    fn links_for(
        &self,
        effect: ItemId,
        own: &Picks,
        scene: &Scene,
        speaks: impl Fn(&Speaker) -> bool,
    ) -> Vec<ItemId> {
        let mut links = self.picked_at(own, scene);
        let arrangement = &self.ground.arrangement;
        if let Some(lies) = arrangement.floor_item(effect) {
            let beside = Stack::at(lies.position, arrangement, &self.wired);
            for (_, setup) in &beside.extras {
                if let Setup::Extra(Extra::Speaker(speaker)) = &**setup
                    && speaks(speaker)
                {
                    links.extend(&speaker.links);
                }
            }
        }
        let mut all = Vec::new();
        for link in links {
            if self.is_link(link) && !all.contains(&link) {
                all.push(link);
            }
        }
        all.truncate(self.settings.wired.limits.picks);
        all
    }

    /// The text of a row of a frame, or nothing if it is left out.
    fn text_of(&mut self, row: &Row, furni: &[ItemId], scene: &Scene) -> Option<String> {
        let is_called = match &row.worth {
            Worth::Number => return Some(row.number.to_string()),
            Worth::Text(text) => return Some(self.worded(text.clone(), scene)),
            Worth::Variable => false,
            Worth::InWords => true,
        };
        if row.what.variable.is_none() {
            return is_called.then(String::new);
        }
        let what = Subject {
            furni: Picks {
                source: match row.what.furni.source {
                    FurniSource::SecondPicks => FurniSource::Picked,
                    source => source,
                },
                items: furni.to_vec(),
            },
            ..row.what.clone()
        };
        let otherwise = if is_called { NOTHING } else { NO_NUMBER };
        let number = self.first_in_words(&what, is_called, scene);
        Some(number.unwrap_or_else(|| otherwise.to_owned()))
    }

    /// What anything that is done now is done for.
    pub(super) fn errand(&self) -> Errand {
        self.wired.errand.unwrap_or(Errand {
            room: self.id.get(),
            opening: self.settings.seed,
            occasion: self.wired.clock.occasion(),
        })
    }

    /// Hands something to the hotel for whatever hears these Links. One that nothing hears, or that has had too
    /// much go through it, does not light up either.
    fn send_through(&mut self, links: &[ItemId], parcel: &Parcel, scene: &Scene) {
        let hops = scene
            .event
            .arrival
            .as_ref()
            .map_or(0, |arrival| arrival.hops);
        let rules = self.settings.wired.links;
        if hops >= rules.hops {
            return;
        }
        let cycle = self.wired.clock.cycle();
        let errand = self.errand();
        for &link in links {
            let owner = self.ground.arrangement.item(link).map(|item| item.owner.id);
            let Some(owner) = owner.filter(|&owner| self.wired.links.is_heard(owner, link)) else {
                continue;
            };
            if !self.wired.links.sent.admits(cycle, rules.sends) {
                return;
            }
            self.flip(link);
            self.ledger.enter(Entry::Sent(Shipment {
                link,
                owner,
                parcel: parcel.clone(),
                hops: hops + 1,
                errand,
            }));
        }
    }

    /// Something comes out of a Link, if it is still there and still belongs to whom it did. The triggers that wait
    /// for that go off, one after the other.
    pub(in crate::room) fn receive(&mut self, delivery: &Delivery) {
        let Delivery { link, shipment, .. } = delivery;
        let item = self.ground.arrangement.item(*link);
        let is_theirs = item.is_some_and(|item| item.owner.id == shipment.owner);
        if !is_theirs || !self.is_link(*link) {
            return;
        }
        let cycle = self.wired.clock.cycle();
        let most = self.settings.wired.links.receives;
        if !self.wired.links.received.admits(cycle, most) {
            return;
        }
        self.show_flip(*link);

        let cause = match shipment.parcel {
            Parcel::Message(_) => Cause::Message,
            Parcel::Frame(_) => Cause::Frame,
        };
        self.wired.errand = Some(shipment.errand);
        for (trigger, _) in self.triggers_for(cause) {
            self.wired.come_to_cycle();
            // One that has gone off before may have changed what this is set to.
            let setup = self.wired.setup(trigger).map(Arc::clone);
            let Some(waits) = setup.as_deref().and_then(stack::trigger) else {
                continue;
            };
            // It counts as time does.
            let tick = Event::new(Cause::Time, None);
            if waits.links().contains(link) && self.admits(&tick) {
                self.see_to(|room| {
                    room.wired.news.open();
                    let event = room.arrival(waits, delivery, cause);
                    room.wired.is_prompt = true;
                    room.wired.is_late = true;
                    room.start(trigger, event, &Caught::default());
                    room.publish();
                });
            }
        }
        self.wired.errand = None;
    }

    /// What has happened for a trigger that something comes out of a Link for.
    fn arrival(&mut self, waits: &Trigger, delivery: &Delivery, cause: Cause) -> Event {
        let shipment = &delivery.shipment;
        let mut arrival = Arrival {
            hops: shipment.hops,
            from: delivery.from,
            written: Vec::new(),
        };
        let event = Event::new(cause, None).with(delivery.link).by_wired();
        match (&shipment.parcel, waits) {
            (Parcel::Message(text), _) => Event {
                said: Some(Arc::clone(text)),
                arrival: Some(Arc::new(arrival)),
                ..event
            },
            (Parcel::Frame(texts), Trigger::Frame(intake)) => {
                let scope = self.take_delivery_in(intake, texts, &mut arrival);
                Event {
                    scope: Some(scope),
                    arrival: Some(Arc::new(arrival)),
                    ..event
                }
            }
            (Parcel::Frame(_), _) => event,
        }
    }

    /// Takes what a trigger wants out of a frame. What is to be a variable is one of the stack.
    fn take_delivery_in(
        &mut self,
        intake: &Intake,
        texts: &[(String, String)],
        arrival: &mut Arrival,
    ) -> ScopeId {
        let mut luggage = Luggage::default();
        for row in &intake.rows {
            let text = texts.iter().find(|(key, _)| *key == row.key);
            let text = text.map(|(_, text)| text.as_str());
            if row.is_variable {
                if let Some(number) = text.and_then(whole_number)
                    && let Some(variable) = row.variable
                    && let Some(held) = self.wired.new_for_a_stack(variable, number)
                {
                    luggage.insert(variable, held);
                }
                continue;
            }
            let text = text.unwrap_or(NOTHING).to_owned();
            let mut written = arrival.written.iter_mut();
            match written.find(|(place, _)| *place == row.place) {
                Some((_, other)) => *other = text,
                None => arrival.written.push((row.place.clone(), text)),
            }
        }
        self.wired.scopes.unpack(None, luggage)
    }

    /// Shows that something has come out of a Link, before anything comes of it.
    fn show_flip(&mut self, id: ItemId) {
        let Some(squares) = self.turn_over(id) else {
            return;
        };
        let Some(link) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        if link.item.limited.is_some() {
            self.tell(packet::floor_item_changed(link));
        } else {
            self.tell(packet::item_state(id, &link.item.state));
        }
        self.tell_heights(&squares);
    }
}

impl Trigger {
    /// The Links it listens to.
    fn links(&self) -> &[ItemId] {
        match self {
            Self::Message(links) | Self::Frame(Intake { links, .. }) => links,
            _ => &[],
        }
    }
}

/// The number a text is, if it is nothing but one, written with the digits from 0 to 9.
fn whole_number(text: &str) -> Option<i32> {
    // A plus before it is not taken, which reading it would allow.
    text.parse().ok().filter(|_| !text.starts_with('+'))
}
