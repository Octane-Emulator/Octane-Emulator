//! Trying a room out: whoever has that switched on builds nothing, and uses only what anybody may.

use super::bot::BotEntry;
use super::packet as room_packet;
use super::pet::PetEntry;
use super::pet::packet::{self as pet_packet, PetRefusal};
use super::{Adorning, Client, Command, Dimming, Entry, Room, Tool, VisitId};
use crate::furniture::placing::Refusal;
use crate::furniture::{ItemId, Usage, packet};

impl<C: Client> Room<C> {
    /// Has nothing come of what somebody asks that they may not while they try the room out. They hear what a
    /// visitor would. Everything else is given back, to be done.
    pub(super) fn hold_back(&mut self, command: Command<C>) -> Option<Command<C>> {
        let visit = builder(&command);
        if !visit.is_some_and(|visit| self.is_trying_out(visit)) {
            return Some(command);
        }
        match command {
            Command::Use(_, item) | Command::UseAt(_, item, _) if self.is_for_everybody(item) => {
                return Some(command);
            }
            // They may try again as soon as they are told, and have to have it back by then.
            Command::Place(visit, item, _) => self.turn_down(visit, item.id),
            Command::Stick(visit, note, _) => self.turn_down(visit, note.id),
            Command::PlaceBot(visit, bot, ..) => {
                self.ledger
                    .enter(Entry::Bot(BotEntry::Refused(visit, bot.id)));
                self.tell_one(
                    visit,
                    room_packet::bot_refused(room_packet::BotRefusal::NotWelcome),
                );
            }
            Command::PlacePet(visit, pet, ..) => {
                self.ledger
                    .enter(Entry::Pet(PetEntry::Refused(visit, pet.id)));
                self.tell_one(visit, pet_packet::refused(PetRefusal::NotWelcome));
            }
            Command::MoveOnWall(visit, ..) => self.refuse(visit, Refusal::NoRights),
            Command::Move(visit, item, ..) | Command::PutAt(visit, item, _) => {
                // Their client has moved it already.
                if let Some(item) = self.ground.arrangement.floor_item(item) {
                    let stays = packet::floor_item_changed(item);
                    self.refuse(visit, Refusal::NoRights);
                    self.tell_one(visit, stays);
                }
            }
            _ => {}
        }
        None
    }

    fn is_trying_out(&self, visit: VisitId) -> bool {
        self.visitor(visit)
            .is_some_and(|visitor| visitor.keys.tries_out)
    }

    /// Whether something is for everybody to use. What is not there is for nobody.
    fn is_for_everybody(&self, id: ItemId) -> bool {
        let item = self.ground.arrangement.item(id);
        item.is_some_and(|item| item.usage() == Usage::Everybody)
    }

    fn turn_down(&mut self, visit: VisitId, item: ItemId) {
        self.ledger.enter(Entry::Refused(visit, item));
        self.refuse(visit, Refusal::NoRights);
    }
}

/// Who asks for something that is not done for whoever tries a room out, or not always.
const fn builder<C>(command: &Command<C>) -> Option<VisitId> {
    match command {
        Command::Place(visit, ..)
        | Command::Move(visit, ..)
        | Command::Build(visit, Tool::Height(Some(_)) | Tool::Underpass(true))
        | Command::SetLevel(visit, ..)
        | Command::PutAt(visit, ..)
        | Command::Adorn(visit, _, Adorning::Tint(_))
        | Command::MoveOnWall(visit, ..)
        | Command::PickUp(visit, _)
        | Command::PickUpMany(visit, _)
        | Command::Use(visit, _)
        | Command::UseAt(visit, ..)
        | Command::Dim(visit, Dimming::Switch | Dimming::Set(..))
        | Command::Stick(visit, ..)
        | Command::PlaceBot(visit, ..)
        | Command::MoveBot(visit, ..)
        | Command::TakeBot(visit, ..)
        | Command::PlacePet(visit, ..)
        | Command::MovePet(visit, ..)
        | Command::TakePet(visit, ..) => Some(*visit),
        _ => None,
    }
}
