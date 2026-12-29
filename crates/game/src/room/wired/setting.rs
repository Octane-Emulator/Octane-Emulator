//! Boxes coming into a room, being opened and being set.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use super::Sway;
use super::{Census, menu, selection};
use crate::furniture::wired::sheet::{self, Around};
use crate::furniture::wired::{
    Deed, Described, Extra, Family, Fault, Form, GuildFault, Neighbour, OwnGuild, Setup, Tailor,
    Terms,
};
use crate::furniture::{FloorItem, Item, ItemId, Nature, packet};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId, Visitor};

/// The state of a box that is not lit.
pub(in crate::room) const DARK: &str = "0";

/// The state of a selector that is not lit, if it leaves only some of what the others have found.
const DARK_FILTER: &str = "3";

/// What the hotel has looked up for the form of a box.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Enquiry<'a> {
    /// What the other rooms of the owner offer.
    pub(super) neighbours: &'a [Neighbour],
    /// The groups of whoever has the box.
    pub(super) guilds: &'a [OwnGuild],
}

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
        if matches!(nature, Some(Nature::Window(_))) {
            // Clients have to know that there is something with a window.
            self.wired.settings = self.wired.settings.wrapping_add(1);
        }
        let Some(Nature::Wired(kind)) = nature else {
            return;
        };
        arrangement.set_state(id, DARK.to_owned());
        if let Some(kind) = kind {
            let setup = setup.filter(|setup| setup.kind() == kind);
            let is_fresh = setup.is_none();
            let owner = arrangement.item(id).map_or(0, |item| item.owner.id);
            let setup = match setup.unwrap_or_else(|| Setup::fresh(kind)) {
                // Keys are no good for another box, or for somebody else who has it now.
                Setup::Extra(Extra::WebApi(keys)) => {
                    Setup::Extra(Extra::WebApi(Box::new(keys.bound_to(id, owner))))
                }
                setup => setup,
            };
            self.wired.install(id, setup, is_fresh);
            self.show_label(id);
        }
    }

    /// Takes note of something that has left the room, which may have been a box.
    pub(in crate::room) fn unwire(&mut self, id: ItemId) {
        self.take_label_away(id);
        self.take_windows_away(id);
        // What is put back later is what it was to the boxes that have picked it, as whoever only wants it elsewhere
        // expects. An antenna is not, and what is there for a while never comes back.
        let item = self.ground.arrangement.item(id);
        let comes_back = item.is_some_and(|item| {
            let is_antenna = item.definition.kind.nature == Nature::Antenna;
            !is_antenna && !id.is_passing() && !id.is_on_loan()
        });
        if !comes_back {
            self.wired.unpick(id);
        }
        self.wired.forget(id);
    }

    /// Somebody uses a box. It lights up, and they are shown what it is set to if they may see that.
    pub(in crate::room) fn touch_box(&mut self, visit: VisitId, id: ItemId) {
        // Clients open what is on a label by themselves.
        if self.label_on(id).is_some() {
            return;
        }
        let is_shown = if self.is_about_a_guild(id) {
            let may_look = self.may_look_into_guild(visit, id);
            if may_look {
                self.ask_for_guilds(visit, id, None);
            }
            may_look
        } else if self.asks_around(id) {
            let may_look = self.visitor(visit).is_some_and(|v| v.wired.may_look);
            if may_look {
                self.ledger.enter(Entry::Consulted(visit, id, None));
            }
            may_look
        } else {
            self.touch_contract(visit, id) || self.show_box(visit, id, Enquiry::default())
        };
        if is_shown {
            self.flash(id);
        }
    }

    /// Whether a box does something with a group.
    fn is_about_a_guild(&self, id: ItemId) -> bool {
        matches!(
            self.wired.setup(id).map(|setup| &**setup),
            Some(Setup::Effect(effect)) if matches!(effect.deed, Deed::Enrol(_))
        )
    }

    /// Whether somebody may look into a box about a group. Only whoever has the box may, and anybody else is told so who may
    /// look into others.
    fn may_look_into_guild(&self, visit: VisitId, id: ItemId) -> bool {
        let may_look = self.visitor(visit).is_some_and(|v| v.wired.may_look);
        may_look && self.is_theirs_or_told(visit, id)
    }

    fn is_theirs_or_told(&self, visit: VisitId, id: ItemId) -> bool {
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let lies = self.ground.arrangement.floor_item(id);
        let is_theirs = lies.map(|lies| lies.item.owner.id) == user;
        if !is_theirs && let Some(packet) = sheet::refused(&Fault::Guild(GuildFault::NotTheirs)) {
            self.tell_one(visit, packet);
        }
        is_theirs
    }

    /// Asks the hotel which groups whoever has a box has.
    fn ask_for_guilds(&self, visit: VisitId, id: ItemId, form: Option<(Family, Box<Form>)>) {
        if let Some(lies) = self.ground.arrangement.floor_item(id) {
            let owner = lies.item.owner.id;
            self.ledger
                .enter(Entry::GuildsAsked(visit, id, owner, form));
        }
    }

    /// The hotel has found out which groups whoever has a box has, for somebody who opens it or sets it.
    pub(in crate::room) fn consult_guilds(
        &mut self,
        visit: VisitId,
        id: ItemId,
        form: Option<(Family, Box<Form>)>,
        guilds: &[OwnGuild],
    ) {
        let enquiry = Enquiry {
            guilds,
            ..Enquiry::default()
        };
        self.answer_enquiry(visit, id, form, enquiry);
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
        let enquiry = Enquiry {
            neighbours,
            ..Enquiry::default()
        };
        self.answer_enquiry(visit, id, form, enquiry);
    }

    fn answer_enquiry(
        &mut self,
        visit: VisitId,
        id: ItemId,
        form: Option<(Family, Box<Form>)>,
        enquiry: Enquiry<'_>,
    ) {
        match form {
            Some((family, form)) => {
                self.set_box_knowing(visit, id, (family, Some(&form)), enquiry);
            }
            None => {
                self.show_box(visit, id, enquiry);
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
            if self.is_about_a_guild(id) {
                if self.may_look_into_guild(visit, id) {
                    self.ask_for_guilds(visit, id, None);
                }
            } else {
                self.show_box(visit, id, Enquiry::default());
            }
        }
    }

    /// Shows somebody what a box is set to, and says whether they may see it.
    fn show_box(&self, visit: VisitId, id: ItemId, enquiry: Enquiry<'_>) -> bool {
        if !self.visitor(visit).is_some_and(|v| v.wired.may_look) {
            return false;
        }
        let arrangement = &self.ground.arrangement;
        let (Some(placed), Some(item)) = (self.wired.boxes.get(&id), arrangement.floor_item(id))
        else {
            return false;
        };
        let viewer = self.visitor(visit).map_or(0, |v| v.profile.id);
        let setup = placed.setup_here(arrangement);
        let around = self.around(item, &setup, self.known_variables());
        let around = around.had_by(self.holders_of(id)).shown_to(viewer);
        let around = around.among(enquiry.neighbours).with_guilds(enquiry.guilds);
        let sheet = sheet::sheet(item, &setup, placed.is_fresh, &around, arrangement);
        self.tell_one(visit, sheet);
        true
    }

    /// What there is around a box that is said on its form, but for what only the hotel knows and who has the variable that
    /// it makes. `known` are the variables there are.
    fn around<'a>(
        &'a self,
        item: &FloorItem,
        setup: &'a Setup,
        known: impl Into<Cow<'a, [Described<'a>]>>,
    ) -> Around<'a> {
        let mut beside: Vec<_> = self.ground.arrangement.at(item.position).collect();
        beside.sort_by(|one, other| one.z.total_cmp(&other.z));
        let beside = beside.into_iter();
        let beside = beside.filter_map(|beside| self.wired.setup(beside.item.id));
        let all = self.wired.boxes.values().map(|placed| &*placed.setup);
        let around = Around::of(setup, beside.map(|setup| &**setup), all);
        let around = around.with_picks(self.settings.wired.limits.picks);
        let around = around.offering(&self.settings.wired.wardrobe);
        let buttons = self.wired.boxes.iter();
        let buttons = buttons.filter_map(|(&id, placed)| Some((id, menu::button(&placed.setup)?)));
        let around = around.showing(buttons.collect());
        let tables = self.settings.wired.limits.tables;
        let around = around.knowing(known, tables);
        match setup {
            Setup::Extra(Extra::Leaderboard(_)) => around.ranking(self.ranked_here(item.item.id)),
            _ => around,
        }
    }

    /// The form that sets another box to what this one is set to, and whether nobody has set it. `known` are the variables
    /// there are, which take long to work out for whoever asks for the forms of many.
    pub(super) fn form_of(
        &self,
        item: &FloorItem,
        known: &[Described<'_>],
    ) -> Option<(Form, bool)> {
        let placed = self.wired.boxes.get(&item.item.id)?;
        let setup = placed.setup_here(&self.ground.arrangement);
        let around = self.around(item, &setup, known);
        let form = sheet::form(item, &setup, &around, &self.ground.arrangement);
        Some((form, placed.is_fresh))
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
            Some(form) if self.is_about_a_guild(id) => {
                if self.visitor(visit).is_some_and(may_set) && self.is_theirs_or_told(visit, id) {
                    self.ask_for_guilds(visit, id, Some((family, form)));
                }
            }
            form => {
                let form = (family, form.as_deref());
                self.set_box_knowing(visit, id, form, Enquiry::default());
            }
        }
    }

    fn set_box_knowing(
        &mut self,
        visit: VisitId,
        id: ItemId,
        (family, form): (Family, Option<&Form>),
        enquiry: Enquiry<'_>,
    ) {
        match self.setup_from(visit, id, (family, form), enquiry) {
            Ok(Some(setup)) => {
                self.tell_one(visit, sheet::saved());
                self.settle_box(id, setup);
            }
            Ok(None) => {}
            Err(fault) => {
                if let Some(packet) = sheet::refused(&fault) {
                    self.tell_one(visit, packet);
                }
            }
        }
    }

    /// What a form sets a box to that somebody has filled in. It is nothing if they may not set any.
    pub(super) fn setup_from(
        &self,
        visit: VisitId,
        id: ItemId,
        (family, form): (Family, Option<&Form>),
        enquiry: Enquiry<'_>,
    ) -> Result<Option<Setup>, Fault> {
        let pass = self.visitor(visit).map(|visitor| visitor.wired);
        let Some(pass) = pass.filter(|pass| pass.may_set != Sway::Nothing) else {
            return Ok(None);
        };
        let lookup = |id, of| self.known_variable(id, of);
        let terms = Terms::new(self.settings.wired.limits, pass.may_set == Sway::Everything);
        let terms = terms.knowing(&lookup);
        let asker = self.visitor(visit).map_or(0, |v| v.profile.id);
        let rank = self.visitor(visit).map(|visitor| visitor.keys.rank);
        let terms = terms
            .giving(pass.bounty)
            .among(enquiry.neighbours)
            .asked_by(asker);
        let terms = terms.with_guilds(enquiry.guilds);
        let terms = terms.dressing(Tailor {
            wardrobe: Some(&self.settings.wired.wardrobe),
            reserved: Some(&self.settings.gear.reserved),
            rank: rank.unwrap_or_default(),
        });
        let terms = terms.furnished_from(self.settings.wired.articles.clone());
        let terms = terms.hearing(self.music.packs());
        self.read_form(id, family, form, terms)
    }

    /// Sets a box to what somebody has filled in.
    pub(super) fn settle_box(&mut self, id: ItemId, setup: Setup) {
        let before = self.wired.setup(id).map(Arc::clone);
        self.wired.install(id, setup.clone(), false);
        if before
            .as_deref()
            .is_some_and(|before| setup.has_other_prizes(before))
        {
            self.ledger.enter(Entry::PrizesChanged(id));
        }
        let setup = self.wired.with_passed(id, setup);
        self.ledger.enter(Entry::Wired(id, Box::new(setup)));
        self.rest_selector(id);
        if let Some(before) = before {
            self.settle_variable(id, &before);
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
