//! The gate to the changing room: whoever walks through it wears the clothes of a team, until they walk through one
//! again or leave the room.

use crate::furniture::ItemId;
use crate::furniture::details::{Kits, kitted, kitted_over};
use crate::room::ledger::Entry;
use crate::room::profile::Gender;
use crate::room::visitor::{Client, VisitId, Visitor};
use crate::room::wired::Who;
use crate::room::{Room, packet};

impl<C: Client> Room<C> {
    /// Somebody walks through the gate.
    pub(super) fn change_clothes(&mut self, who: Who, gate: ItemId) {
        let Who::Visitor(visit) = who else { return };
        if let Some(before) = self.games.kits.remove(&visit) {
            let is_own = !self.has_look_kept(visit);
            self.wear_kit(visit, before, is_own);
            return;
        }
        let item = self.ground.arrangement.item(gate);
        let Some((item, visitor)) = item.zip(self.visitor(visit)) else {
            return;
        };
        let own = visitor.profile.figure.clone();
        let kits = Kits::read(&item.state);
        let kit = match visitor.profile.gender {
            Gender::Female => kits.women,
            Gender::Male => kits.men,
        };
        let figure = if self.settings.kits_keep_clothes {
            kitted_over(&own, kit)
        } else {
            Some(kitted(&own, kit))
        };
        if let Some(figure) = figure {
            self.games.kits.insert(visit, own);
            self.wear_kit(visit, figure, false);
        }
    }

    /// Somebody wears something that is not theirs, or their own again if that is so. Everybody sees it.
    pub(in crate::room) fn wear_kit(&mut self, visit: VisitId, figure: String, is_own: bool) {
        let wearer = self.visitors.iter_mut().find(|v| v.visit == visit);
        if let Some(visitor) = wearer {
            visitor.profile.figure.clone_from(&figure);
        }
        self.ledger.enter(Entry::Kitted(visit, figure, is_own));
        if let Some(visitor) = self.visitor(visit) {
            self.tell(packet::looks(&visitor.profile, visitor.unit.id()));
        }
    }

    /// Somebody who is gone from the room wears what is theirs again.
    pub(super) fn hand_in_kit(&mut self, gone: &Visitor<C>) {
        let before = self.games.kits.remove(&gone.visit);
        if let Some(own) = self.own_look(gone.visit).or(before) {
            self.ledger.enter(Entry::Kitted(gone.visit, own, true));
        }
    }

    /// What somebody looked like before they were dressed by a gate, if they were.
    pub(in crate::room) fn before_kit(&self, visit: VisitId) -> Option<&String> {
        self.games.kits.get(&visit)
    }

    /// Somebody has chosen what to wear. Whatever they had on before is not to come back.
    pub(in crate::room) fn forget_own_look(&mut self, visit: VisitId) {
        self.games.kits.remove(&visit);
        self.own_look(visit);
    }
}
