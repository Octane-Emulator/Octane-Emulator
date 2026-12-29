//! Trying a room out as anybody would find it who comes in.
//!
//! Somebody who builds can switch this on. Their client shows them the room as if they could do nothing there, and the room
//! has them build nothing until they switch it off: what they ask for is refused here, before anything else hears of it. The
//! room is no less theirs for that, and everybody sees that by what they carry.

use super::Room;
use super::adorning::Adorning;
use super::bot::BotEntry;
use super::building::Tool;
use super::command::Command;
use super::dimming::Dimming;
use super::ledger::Entry;
use super::packet::{BotRefusal, bot_refused};
use super::pet::{PetEntry, packet as pet_packet};
use super::visitor::{Client, VisitId};
use crate::furniture::placing::Refusal;
use crate::furniture::{ItemId, Usage, packet};

impl<C: Client> Room<C> {
    /// What of a command is left to do. That is nothing if somebody wants to build who only tries the room out, and they are
    /// told so as whoever has no rights is.
    ///
    /// Nor is anything if somebody wants to use something whose view wired shows around without letting them, and they are told
    /// nothing.
    pub(super) fn hold_back(&mut self, command: Command<C>) -> Option<Command<C>> {
        if let Command::Use(visit, _) | Command::UseAt(visit, ..) | Command::Handle(visit, ..) =
            &command
            && self.visitor(*visit).is_some_and(|v| !v.view.may_use())
        {
            return None;
        }
        let is_refused = match &command {
            Command::Place(visit, ..)
            | Command::Stick(visit, ..)
            | Command::Move(visit, ..)
            | Command::PutAt(visit, ..)
            | Command::MoveOnWall(visit, ..)
            | Command::PickUp(visit, _)
            | Command::TryPickUp(visit, _)
            | Command::PickUpMany(visit, _)
            | Command::SetLevel(visit, ..)
            | Command::Dim(visit, Dimming::Switch | Dimming::Set(..))
            | Command::Adorn(visit, _, Adorning::Tint(_))
            | Command::Build(visit, Tool::Height(Some(_)) | Tool::Underpass(true))
            | Command::PlaceBot(visit, ..)
            | Command::MoveBot(visit, ..)
            | Command::TakeBot(visit, ..)
            | Command::PlacePet(visit, ..)
            | Command::MovePet(visit, ..)
            | Command::TakePet(visit, ..) => self.is_testing(*visit),
            Command::Use(visit, item) | Command::UseAt(visit, item, _) => {
                self.is_testing(*visit) && !self.is_for_everybody(*item)
            }
            _ => false,
        };
        if !is_refused {
            return Some(command);
        }
        self.refuse_to_build(command);
        None
    }

    /// Whether somebody tries the room out.
    fn is_testing(&self, visit: VisitId) -> bool {
        self.visitor(visit)
            .is_some_and(|visitor| visitor.wired.is_testing)
    }

    /// Whether everybody may use something.
    fn is_for_everybody(&self, id: ItemId) -> bool {
        let item = self.ground.arrangement.item(id);
        item.is_some_and(|item| item.usage() == Usage::Everybody)
    }

    /// Gives back what was to come into the room, and says why not where whoever has no rights is told.
    fn refuse_to_build(&mut self, command: Command<C>) {
        match command {
            // They may try again as soon as they are told, and have to have it back by then.
            Command::Place(visit, item, _) | Command::Stick(visit, item, _) => {
                self.ledger.enter(Entry::Refused(visit, item.id));
                self.refuse(visit, Refusal::NoRights);
            }
            // The client has moved it already.
            Command::Move(visit, item, ..) | Command::PutAt(visit, item, _) => {
                if let Some(there) = self.ground.arrangement.floor_item(item) {
                    self.refuse(visit, Refusal::NoRights);
                    self.tell_one(visit, packet::floor_item_changed(there));
                }
            }
            Command::MoveOnWall(visit, ..) => self.refuse(visit, Refusal::NoRights),
            Command::PlaceBot(visit, bot, ..) => {
                let refused = BotEntry::Refused(visit, bot.id);
                self.ledger.enter(Entry::Bot(refused));
                self.tell_one(visit, bot_refused(BotRefusal::NotWelcome));
            }
            Command::PlacePet(visit, pet, ..) => {
                let refused = PetEntry::Refused(visit, pet.id);
                self.ledger.enter(Entry::Pet(refused));
                let why = pet_packet::PetRefusal::NotWelcome;
                self.tell_one(visit, pet_packet::refused(why));
            }
            _ => {}
        }
    }
}
