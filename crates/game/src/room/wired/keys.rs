//! New keys for programs that want the variables of the room.
//!
//! A [box](crate::furniture::wired::WebKeys) has two of them, and whoever has the box can have either made anew, which is the
//! end of the one before it. The hotel draws them, for what the room draws by lot could be guessed.

use std::collections::BTreeMap;

use crate::furniture::placing::Refusal;
use crate::furniture::wired::{BoxKind, Extra, ExtraKind, Fault, Setup, WebKey, WebKeys, sheet};
use crate::furniture::{Item, ItemId, Nature};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};

/// How many cycles have to go by before a box has another new key.
const REST: u64 = 4;

/// In which cycle boxes had a new key last.
#[derive(Debug, Default)]
pub(super) struct Renewals(BTreeMap<ItemId, u64>);

impl Renewals {
    /// Whether a box can have another now, which counts as one if so.
    fn allow(&mut self, id: ItemId, now: u64) -> bool {
        let last = self.0.get(&id);
        let is_rested = last.is_none_or(|&last| now >= last.saturating_add(REST));
        if is_rested {
            self.0.insert(id, now);
        }
        is_rested
    }

    pub(super) fn forget(&mut self, id: ItemId) {
        self.0.remove(&id);
    }
}

impl<C: Client> Room<C> {
    /// Whether something can be put in the room if it has keys for programs: only by whoever has both, and only one.
    pub(in crate::room) fn check_keys(&self, item: &Item) -> Result<(), Refusal> {
        const HAS_KEYS: Nature = Nature::Wired(Some(BoxKind::Extra(ExtraKind::WebApi)));
        if item.definition.kind.nature != HAS_KEYS {
            return Ok(());
        }
        if item.owner.id != self.settings.owner.id {
            return Err(Refusal::NotTheirRoom);
        }
        let mut boxes = self.wired.boxes.iter();
        let is_other = |id: ItemId, setup: &Setup| {
            id != item.id && matches!(setup, Setup::Extra(Extra::WebApi(_)))
        };
        if boxes.any(|(&id, placed)| is_other(id, &placed.setup)) {
            return Err(Refusal::SecondWebBox);
        }
        Ok(())
    }

    /// Somebody wants another key in place of one in a box. They are the only one who is ever told of it.
    pub(super) fn change_key(&mut self, visit: VisitId, id: ItemId, reads: bool, key: WebKey) {
        let Some(visitor) = self.visitor(visit).filter(|visitor| visitor.wired.may_look) else {
            return;
        };
        let asker = visitor.profile.id;
        let setup = self.wired.setup(id).map(|setup| &**setup);
        let Some(Setup::Extra(Extra::WebApi(keys))) = setup else {
            return;
        };
        let keys = WebKeys::clone(keys);
        let owner = self.ground.arrangement.item(id).map(|item| item.owner.id);
        if owner != Some(asker) || asker != self.settings.owner.id {
            if let Some(packet) = sheet::refused(&Fault::NoKey) {
                self.tell_one(visit, packet);
            }
            return;
        }
        let now = self.wired.clock.cycle();
        if !self.wired.renewals.allow(id, now) {
            return;
        }
        let told = sheet::new_key(id, reads, &key);
        let keys = keys.bound_to(id, asker).with(key, reads);
        let setup = Setup::Extra(Extra::WebApi(Box::new(keys)));
        self.wired.install(id, setup.clone(), false);
        self.ledger.enter(Entry::Wired(id, Box::new(setup)));
        self.tell_one(visit, told);
    }
}
