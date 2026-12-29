//! What is in a room on loan from the builders' club.
//!
//! The clients have numbers of their own for that. The room goes by the hotel's, as everything else does, and so what
//! a client asks for is put into those before anything is done with it.

use super::altar::Craft;
use super::command::Command;
use super::visitor::{Client, VisitId};
use super::wired::WiredCommand;
use super::{Rights, Room};
use crate::furniture::ItemId;
use crate::furniture::wired::Form;

/// Has a form go by the hotel's numbers. What hangs on a wall has its number below zero on it.
fn know_picks(form: &mut Form, known: &impl Fn(ItemId) -> ItemId) {
    for pick in form.picks.iter_mut().chain(&mut form.second_picks) {
        *pick = if *pick < 0 {
            let id = known(ItemId::new(pick.saturating_neg()));
            id.get().saturating_neg()
        } else {
            known(ItemId::new(*pick)).get()
        };
    }
}

/// Has what is asked go by the hotel's numbers.
///
/// Whatever a client may name a piece of furniture in that is in its room has to be here.
fn know_items<C>(command: &mut Command<C>, known: &impl Fn(ItemId) -> ItemId) {
    match command {
        Command::Move(_, item, ..)
        | Command::SetLevel(_, item, _)
        | Command::PutAt(_, item, _)
        | Command::AskRent(_, item, _)
        | Command::Rent(item, _)
        | Command::Adorn(_, item, _)
        | Command::MoveOnWall(_, item, _)
        | Command::PickUp(_, item)
        | Command::GiveUp(_, item, _)
        | Command::Unwrap(_, item)
        | Command::Use(_, item)
        | Command::Click(_, item)
        | Command::Handle(_, item, _)
        | Command::WriteNote(_, item, _)
        | Command::ReadNote(_, item)
        | Command::TearOff(_, item)
        | Command::BreakUp(item, _)
        | Command::UseUp(_, item, _)
        | Command::Screen(_, item, _)
        | Command::UseAt(_, item, _)
        | Command::Recolour(_, item, ..)
        | Command::AskSpace(_, item)
        | Command::WantSpace(_, item)
        | Command::CancelSpace(_, item)
        | Command::LetSpace(item, _)
        | Command::Promise(item, _)
        | Command::Engrave(_, item, _)
        | Command::Spent(item, _)
        | Command::Reveal(item, _)
        | Command::Unpack(item, _)
        | Command::LookInto(_, item, _)
        | Command::Nest(_, item, _)
        | Command::Wired(WiredCommand::OpenBox(_, item) | WiredCommand::WishForLink(_, item, _)) => {
            *item = known(*item);
        }
        Command::Relink(_, one, other) | Command::Link(_, one, other) => {
            *one = known(*one);
            *other = known(*other);
        }
        Command::PickUpMany(_, items) => {
            for item in items.iter_mut() {
                *item = known(*item);
            }
        }
        Command::AtAltar(_, item, craft) => {
            *item = known(*item);
            if let Craft::Weigh(items) | Craft::Try(items) = &mut **craft {
                for item in items.iter_mut() {
                    *item = known(*item);
                }
            }
        }
        Command::Wired(WiredCommand::SetBox(_, item, _, form)) => {
            *item = known(*item);
            if let Some(form) = form {
                know_picks(form, known);
            }
        }
        Command::Wired(WiredCommand::Consult(_, item, form, _)) => {
            *item = known(*item);
            if let Some((_, form)) = form {
                know_picks(form, known);
            }
        }
        _ => {}
    }
}

impl<C: Client> Room<C> {
    /// Has what is asked go by the hotel's numbers for what is on loan here.
    pub(super) fn know_loans(&self, command: &mut Command<C>) {
        let arrangement = &self.ground.arrangement;
        know_items(command, &|id| arrangement.known(id));
    }

    /// Takes out everything that is on loan, for somebody who may do that.
    pub(super) fn return_loans(&mut self, visit: VisitId) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        if visitor.rights >= Rights::GroupAdmin {
            let picker = visitor.profile.id;
            self.clear(picker, |item| item.id.is_on_loan());
        }
    }
}
