//! What effects do with the variables that are there by themselves.

use super::setting::{HABBICON, HAND, WIRED_EFFECT};
use crate::furniture::ItemId;
use crate::furniture::wired::{Holder, Operand, Operation, Subject};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::stack::Scene;
use crate::room::wired::variables::Keeper;
use crate::room::wired::variables::reading::Target;

/// Whether somebody has rights in the room.
const RIGHTS: &str = "@has_rights";

/// Whether furniture lets others through.
const MOVES_FREELY: &str = "@can_move_freely";

impl<C: Client> Room<C> {
    /// Gives something to people that is there by itself, such as something to hold, or lets furniture move
    /// freely.
    pub(in crate::room::wired::variables) fn give_fact(
        &mut self,
        scene: &Scene,
        effect: ItemId,
        name: &str,
        (what, number): (&Subject, &Operand),
        replaces: bool,
    ) {
        let is_shared = !(number.is_variable && number.is_own);
        let shared = self.first_number(number, what, scene);
        if is_shared && shared.is_none() {
            return;
        }
        if name == MOVES_FREELY {
            self.let_move_freely(scene, what, true);
            return;
        }
        if what.holder != Holder::User {
            return;
        }
        let manner = self.manner_of(effect, scene);
        for target in self.targets(what, scene) {
            let number = if is_shared {
                shared
            } else {
                let own = number.made();
                own.and_then(|own| self.number_had(target, own, scene))
            };
            let is_kept = !replaces && self.has_fact(target, name, scene);
            let Some(number) = number.filter(|_| !is_kept) else {
                continue;
            };
            if name == RIGHTS {
                self.settle_rights(target, true);
            } else {
                self.set_fact(target, name, number, &manner);
            }
        }
    }

    /// Takes it again.
    pub(in crate::room::wired::variables) fn take_fact(
        &mut self,
        scene: &Scene,
        effect: ItemId,
        name: &str,
        what: &Subject,
    ) {
        if name == MOVES_FREELY {
            self.let_move_freely(scene, what, false);
            return;
        }
        if what.holder != Holder::User {
            return;
        }
        let manner = self.manner_of(effect, scene);
        for target in self.targets(what, scene) {
            match name {
                RIGHTS => self.settle_rights(target, false),
                HAND | HABBICON if self.has_fact(target, name, scene) => {
                    self.set_fact(target, name, 0, &manner);
                }
                _ => {}
            }
        }
    }

    /// Changes the number of it for whatever an effect is about, as far as that has any.
    pub(in crate::room::wired::variables) fn change_fact(
        &mut self,
        scene: &Scene,
        effect: ItemId,
        name: &str,
        what: &Subject,
        (operation, by): (Operation, &Operand),
    ) {
        if what.holder == Holder::Context {
            let by = if operation.is_alone() {
                Some(0)
            } else {
                let references = self.references_for(what, operation, by, scene);
                references.and_then(|mut all| all.number(Target::Occasion, 0, &mut self.chance))
            };
            if let Some(by) = by {
                self.change_marked(name, (operation, by), scene);
            }
            return;
        }
        if !what.holder.can_set(name) {
            return;
        }
        let mut references = self.references_for(what, operation, by, scene);
        let manner = self.manner_of(effect, scene);
        let mut index = 0;
        for target in self.targets(what, scene) {
            let before = self.fact(target, name, scene);
            let Some(before) = before.and_then(|number| i32::try_from(number).ok()) else {
                continue;
            };
            let references = references.as_mut();
            let other = references.and_then(|all| all.number(target, index, &mut self.chance));
            index += 1;
            let Some(other) = other.and_then(|other| i32::try_from(other).ok()) else {
                continue;
            };
            // Something can only be put in somebody's hand, or on them. What they have there is no number to reckon with.
            let number = if name == HAND || name == WIRED_EFFECT {
                if operation != Operation::Set {
                    continue;
                }
                other
            } else {
                self.reckon(before, operation, other)
            };
            self.set_fact(target, name, number, &manner);
        }
    }

    fn settle_rights(&mut self, target: Target, has_rights: bool) {
        if let Target::Lasting(keeper) = target
            && let Some(who) = self.who_is(keeper)
        {
            self.set_rights(who, has_rights);
        }
    }

    fn let_move_freely(&mut self, scene: &Scene, what: &Subject, is_free: bool) {
        if what.holder != Holder::Furni {
            return;
        }
        for target in self.targets(what, scene) {
            let Target::Lasting(Keeper::Piece(id)) = target else {
                continue;
            };
            if self.ground.arrangement.floor_item(id).is_some() {
                self.wired.values.let_move_freely(id, is_free);
            }
        }
    }
}
