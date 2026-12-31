//! The furniture people have, and what they do with what is in their room.

use std::sync::Arc;

use octane_game::furniture::packet as room_packet;
use octane_game::furniture::placing::Refusal;
use octane_game::furniture::{Mount, Nature, Record};
use octane_game::{
    Adorning, Command, Dimming, End, Entry, ExactSpot, Item, ItemId, Placement, Rights, Tool,
    VisitId,
};
use octane_net::ConnectionId;

use super::renting::let_rents_run;
use super::{Hotel, Moment};
use crate::account::Account;
use crate::furniture::packet;
use crate::room::occupant::Occupant;
use crate::session::{FurnitureRequest, Session};

/// Who may do anything in any room.
pub(super) const OWNS_ANY_ROOM: &str = "acc_anyroomowner";

/// Who may build at a height of their own, where they have rights.
const BUILDS_HIGH: &str = "cmd_buildheight";

/// Whether somebody may build at a height of their own in a room where they may do this much.
pub(super) fn may_build_high(account: &Account, rights: Rights) -> bool {
    rights != Rights::None
        && account.rank.holds_in_room(BUILDS_HIGH, true)
        && !account.builds_nothing()
}

impl Hotel {
    /// A client wants to know what furniture somebody has.
    pub(super) fn list_furniture(&mut self, id: ConnectionId, now: Moment) {
        self.read_belongings_again(id, now);
        self.show_furniture(id);
    }

    pub(super) fn show_furniture(&mut self, id: ConnectionId) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let packets = session
            .guest()
            .and_then(|guest| {
                let_rents_run(guest, Moment::now());
                guest.furniture.list()
            })
            .map(|items| packet::inventory(&items, &self.catalogue));
        match packets {
            Some(Ok(packets)) => packets
                .into_iter()
                .for_each(|packet| session.send(Ok(packet))),
            Some(Err(error)) => session.send(Err(error)),
            None => {}
        }
    }

    /// Somebody puts something they have in the room they are in.
    pub(super) fn place(&mut self, id: ConnectionId, item: ItemId, at: Option<Placement>) {
        let inside = self.whereabouts(id);
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some((room, visit)) = inside else {
            if session.guest().is_some() {
                session.send(room_packet::refusal(Refusal::NoRights));
            }
            return;
        };
        let Some(at) = at else {
            return;
        };
        let Some(guest) = session.guest() else {
            return;
        };
        let kept = guest.furniture.get(item);
        if kept.is_some_and(|item| item.definition.kind.nature == Nature::Note) {
            // The client asks for that in another way.
            return;
        }
        let_rents_run(guest, Moment::now());
        let Some(sent) = guest.furniture.send(item, visit) else {
            return;
        };
        let fits = match at {
            Placement::Floor(..) => sent.definition.mount == Mount::Floor,
            Placement::Wall(_) => sent.definition.mount == Mount::Wall,
        };
        if fits {
            self.tell_room(room, Command::Place(visit, Box::new(sent), at));
        } else {
            guest.furniture.keep(item);
        }
    }

    /// Somebody does something in the room they are in.
    pub(super) fn act(&self, id: ConnectionId, command: impl FnOnce(VisitId) -> Command<Occupant>) {
        if let Some((room, visit)) = self.whereabouts(id) {
            self.tell_room(room, command(visit));
        }
    }

    /// A client asks something of a piece of furniture other than to use it.
    pub(super) fn with_furniture(
        &mut self,
        id: ConnectionId,
        request: FurnitureRequest,
        now: Moment,
    ) {
        match request {
            FurnitureRequest::Handle(item, how) => {
                self.act(id, |visit| Command::Handle(visit, item, how));
            }
            FurnitureRequest::Relink(one, other) => {
                self.act(id, |visit| Command::Relink(visit, one, other));
            }
            FurnitureRequest::Dim(dimming) => self.dim(id, dimming, now),
            FurnitureRequest::Underpass(allows) => {
                self.act(id, |visit| Command::Build(visit, Tool::Underpass(allows)));
            }
            FurnitureRequest::Tint(item, colour) => {
                self.act(id, |visit| {
                    Command::Adorn(visit, item, Adorning::Tint(colour))
                });
            }
            FurnitureRequest::Dress(item) => {
                self.act(id, |visit| Command::Adorn(visit, item, Adorning::Dress));
            }
            FurnitureRequest::PickKit(item, for_women, figure) => self.act(id, |visit| {
                Command::Adorn(visit, item, Adorning::Kit { for_women, figure })
            }),
            FurnitureRequest::NameClothes(item, name) => self.name_clothes(id, item, &name),
            FurnitureRequest::ThrowAway(item, count) => self.throw_away(id, item, count),
            FurnitureRequest::NameParcel(item, name) => self.name_parcel(id, item, name),
            FurnitureRequest::Engrave(item, text) => self.engrave(id, item, &text, now),
            FurnitureRequest::Recolour(item, reach, colour) => {
                self.act(id, |visit| Command::Recolour(visit, item, reach, colour));
            }
            FurnitureRequest::AskSpace(item) => {
                self.act(id, |visit| Command::AskSpace(visit, item));
            }
            FurnitureRequest::WantSpace(item) => {
                self.act(id, |visit| Command::WantSpace(visit, item));
            }
            FurnitureRequest::CancelSpace(item) => {
                self.act(id, |visit| Command::CancelSpace(visit, item));
            }
            FurnitureRequest::CancelMystery => self.act(id, Command::CancelMystery),
            FurnitureRequest::Redeem(item) => {
                self.act(id, |visit| Command::UseUp(visit, item, End::Clothes));
            }
            FurnitureRequest::Craft(request) => self.craft(id, request),
            FurnitureRequest::PutAway => self.act(id, Command::PutAway),
            FurnitureRequest::HandTo(user) => {
                self.act(id, |visit| Command::HandTo(visit, user));
            }
            FurnitureRequest::Vow(item, accepts) => self.vow(id, item, accepts, now),
            FurnitureRequest::SetValues(item, values) => self.set_values(id, item, values),
            FurnitureRequest::PickHeight(height) => self.pick_height(id, height),
            FurnitureRequest::SetLevel(item, level) => {
                self.act(id, |visit| Command::SetLevel(visit, item, level));
            }
            FurnitureRequest::PutAt(item, square, rotation, z) => {
                let spot = ExactSpot {
                    square,
                    rotation,
                    z: f64::from(z) / 10_000.0,
                    may_choose_height: self.may_choose_height(id),
                };
                self.act(id, |visit| Command::PutAt(visit, item, spot));
            }
            FurnitureRequest::PriceRent {
                hangs,
                name,
                is_for_good,
            } => self.price_rent(id, hangs, &name, is_for_good, now),
            FurnitureRequest::Rent(item, is_for_good) => {
                self.act(id, |visit| Command::AskRent(visit, item, is_for_good));
            }
            FurnitureRequest::RentHeld(item, is_for_good) => {
                self.rent_held(id, item, is_for_good, now);
            }
            request => self.with_note(id, request, now),
        }
    }

    /// Whether somebody may build at a height of their own where they are.
    fn may_build_high(&self, id: ConnectionId) -> bool {
        self.guest(id).is_some_and(|guest| {
            let stay = guest.stay();
            stay.is_some_and(|stay| may_build_high(&guest.account, stay.rights))
        })
    }

    fn may_choose_height(&self, id: ConnectionId) -> bool {
        let guest = self.guest(id);
        self.may_build_high(id)
            || guest.is_some_and(|guest| guest.account.rank.holds(OWNS_ANY_ROOM))
    }

    /// Somebody picks how far above the floor they build, in hundredths, or builds on top of what is there again.
    fn pick_height(&self, id: ConnectionId, height: Option<i32>) {
        if height.is_some() && !self.may_build_high(id) {
            return;
        }
        let (least, most) = self.house.building;
        let height = height.map(|height| {
            let height = f64::from(height) / 100.0;
            height.min(f64::from(most)).max(f64::from(least))
        });
        self.act(id, |visit| Command::Build(visit, Tool::Height(height)));
    }

    /// Somebody does something with the dimmer of the room they are in.
    pub(super) fn dim(&self, id: ConnectionId, dimming: Dimming, now: Moment) {
        let Dimming::Set(light, _) = &dimming else {
            self.act(id, |visit| Command::Dim(visit, dimming));
            return;
        };
        let Some((guest, stay)) = self
            .guest(id)
            .and_then(|guest| Some((guest, guest.stay()?)))
        else {
            return;
        };
        // Only whoever may set it is held to what they ask.
        let may_set = self.open.get(&stay.room).is_some_and(|open| {
            let rights = stay.standing.rights(&open.record, &guest.account.rank);
            rights != Rights::None && !guest.account.builds_nothing()
        });
        if !may_set {
            return;
        }
        match light.fault(self.house.lights_in_any_colour) {
            Some(fault) => self.report_words(id, fault, now),
            None => self.act(id, |visit| Command::Dim(visit, dimming)),
        }
    }

    /// Something has become of a copy in a room.
    #[expect(
        clippy::too_many_lines,
        reason = "it is a list of what can become of furniture"
    )]
    pub(super) fn furniture_entered(&mut self, entry: Entry) {
        match entry {
            Entry::Placed(_, record) => self.out_of_inventory(&record),
            Entry::Refused(visit, item) => {
                // Whoever has left meanwhile has everything back already.
                if let Some(id) = self.visits.get(&visit).map(|visit| visit.id)
                    && let Some(guest) = self.guest_mut(id)
                {
                    guest.furniture.keep(item);
                }
            }
            Entry::Changed(_)
            | Entry::Exchanged(..)
            | Entry::JukeboxIn(_)
            | Entry::JukeboxOut
            | Entry::Grown(..)
            | Entry::DiscIn(..)
            | Entry::DiscOut(..)
            | Entry::Played(_)
            | Entry::Plays(..)
            | Entry::Fetched(..)
            | Entry::WiredStopped(_)
            | Entry::Scored(_)
            | Entry::HighScores(..)
            | Entry::RollerSpeed(_)
            | Entry::Awake(..)
            | Entry::Identified(..)
            | Entry::LookedInto(_)
            | Entry::Sought(..)
            | Entry::Respects(..)
            | Entry::Redrawn(..)
            | Entry::Hindered(..)
            | Entry::Met(..)
            | Entry::Wired(..)
            | Entry::Tagged(..)
            | Entry::Muted(..)
            | Entry::Gagged(..)
            | Entry::WindowSet(..)
            | Entry::Commanded { .. }
            | Entry::Variable(_)
            | Entry::Lit(_)
            | Entry::Boarded(..)
            | Entry::Hopped(..)
            | Entry::Discarded(_)
            | Entry::RanOut(..)
            | Entry::Dressed(..)
            | Entry::Kitted(..)
            | Entry::Objected(..)
            | Entry::Broken(_)
            | Entry::Endowed(..)
            | Entry::WayOut(..)
            | Entry::Unlocked(..)
            | Entry::AtAltar(..)
            | Entry::SpaceAsked(..)
            | Entry::SpaceWanted(..)
            | Entry::Vacated(..)
            | Entry::UsedUp(..)
            | Entry::KickWars(_)
            | Entry::CameraOff(_)
            | Entry::Toned(_)
            | Entry::Feat(_)
            | Entry::Strove(..)
            | Entry::PromiseAsked(..)
            | Entry::Skated(..)
            | Entry::Rode(..)
            | Entry::RentAsked(..)
            | Entry::TouchedPole(_)
            | Entry::Called(..)
            | Entry::Departed(_)
            | Entry::Relinked(..)
            | Entry::Rights(..)
            | Entry::Sent(_)
            | Entry::Wished(..)
            | Entry::Declared(..)
            | Entry::Shared(_)
            | Entry::Consulted(..)
            | Entry::DrawnUp(..)
            | Entry::MaterialAsked(..)
            | Entry::Built(..)
            | Entry::FacesAsked(_)
            | Entry::Provided(_)
            | Entry::Granted(..)
            | Entry::Raffled(..)
            | Entry::Advanced(_)
            | Entry::Pursued(..)
            | Entry::Enrolled(..)
            | Entry::GuildsAsked(..)
            | Entry::PrizesChanged(_)
            | Entry::Chest(..)
            | Entry::ChestSet(_)
            | Entry::ChestGave(..)
            | Entry::Proposed(..)
            | Entry::Withdrawn(..)
            | Entry::ChestsAsked(..)
            | Entry::Bot(_)
            | Entry::Pet(_) => {}
            Entry::Unwrapped(gift) => self.unwrap(&gift),
            Entry::GivenUp(_, item) => self.given_up(*item),
            Entry::PickedUp(visit, item) => {
                self.links_taken([&*item]);
                self.picked_up(visit, *item);
            }
            Entry::Cleared(items) => {
                self.links_taken(&items);
                self.given_back(items);
            }
        }
    }

    /// A copy is in a room now, and so not in the inventory of its owner any more.
    fn out_of_inventory(&mut self, record: &Record) {
        let Some(session) = self.session_of(record.owner) else {
            return;
        };
        let known = session.guest().and_then(|guest| {
            let shown = guest.furniture.get(record.id).map(Item::shown_id);
            guest.furniture.remove(record.id);
            shown
        });
        session.send(packet::item_removed(
            known.unwrap_or_else(|| record.id.get()),
        ));
    }

    /// A copy is out of a room, and back with its owner.
    fn picked_up(&mut self, visit: VisitId, item: Item) {
        let owner = item.owner.id;
        let taker = self.visits.get(&visit).map(|visit| visit.id);
        let took_it_themselves = taker == self.connections.get(&owner).copied();
        self.back_with_owner(item, took_it_themselves);
    }

    /// The same, if it is known whether its owner has taken it.
    pub(super) fn back_with_owner(&mut self, item: Item, took_it_themselves: bool) {
        let owner = item.owner.id;
        let catalogue = Arc::clone(&self.catalogue);
        let Some(session) = self.session_of(owner) else {
            return;
        };

        session.send(packet::items_are_new([item.id].into_iter()));
        session.send(match catalogue.article(item.definition.id) {
            Some(article) if took_it_themselves => packet::item_changed(&item, article),
            _ => packet::out_of_date(),
        });
        if let Some(guest) = session.guest() {
            let_rents_run(guest, Moment::now());
            guest.furniture.add(item);
        }
    }

    /// Everything somebody had in a room is out of it, and back with them.
    pub(super) fn given_back(&mut self, items: Vec<Item>) {
        let Some(owner) = items.first().map(|item| item.owner.id) else {
            return;
        };
        let Some(session) = self.session_of(owner) else {
            return;
        };
        session.send(packet::items_are_new(items.iter().map(|item| item.id)));
        session.send(packet::out_of_date());
        if let Some(guest) = session.guest() {
            let_rents_run(guest, Moment::now());
            for item in items {
                guest.furniture.add(item);
            }
        }
    }

    pub(super) fn session_of(&mut self, user: i32) -> Option<&mut Session> {
        let id = self.connections.get(&user)?;
        self.sessions.get_mut(id)
    }
}
