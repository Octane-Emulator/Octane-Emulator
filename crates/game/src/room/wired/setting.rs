//! Boxes coming into a room, being opened and being set.

use std::collections::HashMap;
use std::sync::Arc;

use super::Sway;
use super::{Census, selection};
use crate::furniture::wired::sheet::{self, Around};
use crate::furniture::wired::{Extra, Family, Fault, Form, Neighbour, Setup, Tailor, Terms};
use crate::furniture::{Item, ItemId, Nature, packet};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId, Visitor};

/// The state of a box that is not lit.
pub(in crate::room) const DARK: &str = "0";

/// The state of a selector that is not lit, if it leaves only some of what the others have found.
const DARK_FILTER: &str = "3";

impl<C: Client> Room<C> {
    /// The room with its boxes set as they were when it closed. One that nobody has set has none of these.
    #[must_use]
    pub fn with_wired(
        mut self,
        setups: impl IntoIterator<Item = (ItemId, Setup)>,
        census: Arc<Census>,
    ) -> Self {
        self.wired.census = census;
        let mut setups: HashMap<ItemId, Setup> = setups.into_iter().collect();
        let boxes: Vec<ItemId> = self
            .ground
            .arrangement
            .floor_items()
            .filter(|item| is_box(&item.item))
            .map(|item| item.item.id)
            .collect();
        for id in boxes {
            self.wire(id, setups.remove(&id));
        }
        self
    }

    /// Takes note of something that has come into the room, which may be a box.
    pub(in crate::room) fn wire(&mut self, id: ItemId, setup: Option<Setup>) {
        let arrangement = &mut self.ground.arrangement;
        let nature = arrangement
            .floor_item(id)
            .map(|item| item.item.definition.kind.nature);
        let Some(Nature::Wired(kind)) = nature else {
            return;
        };
        arrangement.set_state(id, DARK.to_owned());
        if let Some(kind) = kind {
            let setup = setup.filter(|setup| setup.kind() == kind);
            let is_fresh = setup.is_none();
            let setup = setup.unwrap_or_else(|| Setup::fresh(kind));
            self.wired.install(id, setup, is_fresh);
        }
    }

    /// Somebody uses a box. It lights up, and they are shown what it is set to if they may see that.
    pub(in crate::room) fn touch_box(&mut self, visit: VisitId, id: ItemId) {
        let is_shown = if self.asks_around(id) {
            let may_look = self.visitor(visit).is_some_and(|v| v.wired.may_look);
            if may_look {
                self.ledger.enter(Entry::Consulted(visit, id, None));
            }
            may_look
        } else {
            self.touch_contract(visit, id) || self.show_box(visit, id, &[])
        };
        if is_shown {
            self.flash(id);
        }
    }

    /// Whether the form of a box has something on it that the other rooms of the owner offer. The hotel is asked what
    /// that is before anybody is shown one or can set it.
    fn asks_around(&self, id: ItemId) -> bool {
        matches!(
            self.wired.setup(id).map(|setup| &**setup),
            Some(Setup::Reference(_) | Setup::Extra(Extra::Notice(_)))
        )
    }

    /// The hotel has found out what the other rooms of the owner offer, for somebody who opens a box or sets it.
    pub(in crate::room) fn consult(
        &mut self,
        visit: VisitId,
        id: ItemId,
        form: Option<(Family, Box<Form>)>,
        neighbours: &[Neighbour],
    ) {
        match form {
            Some((family, form)) => {
                self.set_box_among(visit, id, (family, Some(&form)), neighbours);
            }
            None => {
                self.show_box(visit, id, neighbours);
            }
        }
    }

    /// Has somebody's client open a box they have put down, if they may see what it is set to.
    pub(in crate::room) fn offer_box(&self, visit: VisitId, id: ItemId) {
        if self.visitor(visit).is_some_and(|v| v.wired.may_look) {
            self.tell_one(visit, sheet::open(id));
        }
    }

    /// Somebody wants to know what a box is set to. Extras are only shown to those who use them.
    pub(in crate::room) fn open_box(&self, visit: VisitId, id: ItemId) {
        let setup = self.wired.setup(id);
        if setup.is_some_and(|setup| !setup.kind().family().is_extra()) {
            self.show_box(visit, id, &[]);
        }
    }

    /// Shows somebody what a box is set to, and says whether they may see it.
    fn show_box(&self, visit: VisitId, id: ItemId, neighbours: &[Neighbour]) -> bool {
        if !self.visitor(visit).is_some_and(|v| v.wired.may_look) {
            return false;
        }
        let arrangement = &self.ground.arrangement;
        let (Some(placed), Some(item)) = (self.wired.boxes.get(&id), arrangement.floor_item(id))
        else {
            return false;
        };
        let mut beside: Vec<_> = arrangement.at(item.position).collect();
        beside.sort_by(|one, other| one.z.total_cmp(&other.z));
        let beside = beside.into_iter();
        let beside = beside.filter_map(|beside| self.wired.setup(beside.item.id));
        let all = self.wired.boxes.values().map(|placed| &*placed.setup);
        let around = Around::of(&placed.setup, beside.map(|setup| &**setup), all);
        let around = around.had_by(self.holders_of(id));
        let around = around.with_picks(self.settings.wired.limits.picks);
        let around = around.among(neighbours);
        let around = around.offering(&self.settings.wired.wardrobe);
        let tables = self.settings.wired.limits.tables;
        let around = around.knowing(self.known_variables(), tables);
        let sheet = sheet::sheet(item, &placed.setup, placed.is_fresh, &around, arrangement);
        self.tell_one(visit, sheet);
        true
    }

    /// Somebody sets a box, with a form for one of some family.
    pub(in crate::room) fn set_box(
        &mut self,
        visit: VisitId,
        id: ItemId,
        family: Family,
        form: Option<Box<Form>>,
    ) {
        let may_set = |visitor: &Visitor<C>| visitor.wired.may_set != Sway::Nothing;
        match form {
            Some(form) if self.asks_around(id) => {
                if self.visitor(visit).is_some_and(may_set) {
                    let form = Some((family, form));
                    self.ledger.enter(Entry::Consulted(visit, id, form));
                }
            }
            form => self.set_box_among(visit, id, (family, form.as_deref()), &[]),
        }
    }

    fn set_box_among(
        &mut self,
        visit: VisitId,
        id: ItemId,
        (family, form): (Family, Option<&Form>),
        neighbours: &[Neighbour],
    ) {
        let pass = self.visitor(visit).map(|visitor| visitor.wired);
        let Some(pass) = pass.filter(|pass| pass.may_set != Sway::Nothing) else {
            return;
        };
        let terms = Terms::new(self.settings.wired.limits, pass.may_set == Sway::Everything);
        let rank = self.visitor(visit).map(|visitor| visitor.keys.rank);
        let terms = terms.giving(pass.bounty).dressing(Tailor {
            wardrobe: Some(&self.settings.wired.wardrobe),
            reserved: Some(&self.settings.gear.reserved),
            rank: rank.unwrap_or_default(),
        });
        let before = self.wired.setup(id).map(Arc::clone);
        match self.read_form(id, family, form, terms.among(neighbours)) {
            Ok(Some(setup)) => {
                self.wired.install(id, setup.clone(), false);
                if before
                    .as_deref()
                    .is_some_and(|before| setup.has_other_prizes(before))
                {
                    self.ledger.enter(Entry::PrizesChanged(id));
                }
                let setup = self.wired.with_passed(id, setup);
                self.ledger.enter(Entry::Wired(id, Box::new(setup)));
                self.tell_one(visit, sheet::saved());
                self.rest_selector(id);
                if let Some(before) = before {
                    self.settle_variable(id, &before);
                }
            }
            Ok(None) => {}
            Err(fault) => {
                if let Some(packet) = sheet::refused(&fault) {
                    self.tell_one(visit, packet);
                }
            }
        }
    }

    /// Puts a selector that has been set in the state it is in until it looks for something, which is not the
    /// same for all of them.
    fn rest_selector(&mut self, id: ItemId) {
        let setup = self.wired.setup(id);
        let Some(selector) = setup.and_then(|setup| selection::selector(setup)) else {
            return;
        };
        let state = if selector.narrows { DARK_FILTER } else { DARK };
        self.ground.arrangement.set_state(id, state.to_owned());
        self.tell(packet::item_state(id, state));
    }

    /// What a form sets a box to. There is nothing to say to whoever sets a box that is not there, if it
    /// is a trigger or a condition.
    fn read_form<'a>(
        &'a self,
        id: ItemId,
        family: Family,
        form: Option<&Form>,
        terms: Terms<'a>,
    ) -> Result<Option<Setup>, Fault> {
        // The client has forms of their own for effects, extras and selectors, and sends any as any.
        let is_either =
            |family| matches!(family, Family::Effect | Family::Extra | Family::Selector);
        let before = self.wired.setup(id).filter(|setup| {
            let own = setup.kind().family();
            own == family || (is_either(own) && is_either(family))
        });
        let Some(before) = before else {
            return if is_either(family) {
                Err(Fault::NoSuchBox(id))
            } else {
                Ok(None)
            };
        };
        let form = form.ok_or(Fault::Malformed(family))?;
        let boxes = self.wired.boxes.iter();
        let arrangement = &self.ground.arrangement;
        let lies = arrangement.floor_item(id);
        let stacked = lies
            .into_iter()
            .flat_map(|lies| arrangement.at(lies.position));
        let stacked = stacked
            .map(|item| item.item.id)
            .filter(|&other| other != id);
        let stacked = stacked.filter_map(|other| self.wired.setup(other));
        let terms = terms
            .beside(id, boxes.map(|(&id, placed)| (id, &*placed.setup)))
            .knowing(self.known_variables())
            .stacked_with(stacked.map(|setup| &**setup))
            .holding(self.holdings_of(id))
            .owned_by(lies.map_or(0, |lies| lies.item.owner.id));
        form.read(before, &self.ground.arrangement, &terms)
            .map(Some)
    }
}

/// Whether something is a box.
pub(in crate::room) fn is_box(item: &Item) -> bool {
    matches!(item.definition.kind.nature, Nature::Wired(_))
}
