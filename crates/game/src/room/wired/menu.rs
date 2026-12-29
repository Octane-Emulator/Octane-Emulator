//! The menus that boxes make, and what somebody chooses in one.
//!
//! Every box for that is a [button](Button) of the room. Clients ask for the menu about people when somebody is clicked, and
//! are told the one about furniture when something is.

use std::sync::Arc;

use super::event::{Cause, Detail, Event, Who};
use super::packet as wired_packet;
use super::stack::Scene;
use super::variables::reading::Target;
use crate::furniture::wired::{
    Against, Asked, Asks, Button, ButtonState, Clause, Extra, Holder, Setup, UserSource, Whose,
};
use crate::furniture::{Arrangement, ItemId};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};

/// How long what is written on a button may get, in the client's units.
const LONGEST_LABEL: usize = 256;

/// What a menu is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuOf {
    /// Whoever goes by this number in the room.
    Somebody(i32),
    /// Furniture, by the number the client has for it, which is below zero for what hangs on a wall.
    Piece(i32),
}

/// A line of a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Row {
    /// The box that it is.
    pub(super) id: ItemId,
    /// What is written there.
    pub(super) text: String,
    /// Whether it can be chosen.
    pub(super) works: bool,
}

/// Whom or what somebody looks at the menu of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Clicked {
    Somebody(Who),
    Piece(ItemId),
}

/// The number the client has for a piece in a menu.
fn on_the_wire(id: ItemId, arrangement: &Arrangement) -> i32 {
    let number = arrangement.known(id).shown();
    if arrangement.wall_item(id).is_some() {
        number.wrapping_neg()
    } else {
        number
    }
}

/// As much of a text as there is room for on a button.
fn cut(text: &str) -> String {
    let mut length = 0;
    let fits = |letter: &char| {
        length += letter.len_utf16();
        length <= LONGEST_LABEL
    };
    text.chars().take_while(fits).collect()
}

impl<C: Client> Room<C> {
    /// All buttons of one of the menus, from the floor up.
    fn buttons(&self, is_for_people: bool) -> Vec<(ItemId, Arc<Setup>)> {
        let arrangement = &self.ground.arrangement;
        let boxes = self.wired.boxes.iter().filter_map(|(&id, placed)| {
            let button = button(&placed.setup)?;
            let is_it = button.is_there() && button.is_for_people() == is_for_people;
            let z = arrangement.floor_item(id)?.z;
            is_it.then(|| (z, (id, Arc::clone(&placed.setup))))
        });
        let mut boxes: Vec<_> = boxes.collect();
        // Two at the same height stay in the order of their numbers.
        boxes.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        boxes.into_iter().map(|(_, laid)| laid).collect()
    }

    /// Whether there is any button in the menu about people, or in that about furniture.
    pub(in crate::room) fn has_menu(&self, is_for_people: bool) -> bool {
        let mut boxes = self.wired.boxes.values();
        boxes.any(|placed| {
            button(&placed.setup)
                .is_some_and(|button| button.is_there() && button.is_for_people() == is_for_people)
        })
    }

    /// What is in the menu about somebody, as somebody sees it who has clicked them.
    pub(super) fn rows_about(&mut self, viewer: VisitId, who: Who) -> Vec<Row> {
        self.rows_of_menu(viewer, Clicked::Somebody(who))
    }

    /// Shows somebody the menu about a piece they have clicked, if there is anything in it.
    pub(in crate::room) fn show_menu_of(&mut self, viewer: VisitId, id: ItemId) {
        let rows = self.rows_of_menu(viewer, Clicked::Piece(id));
        if !rows.is_empty() {
            let number = on_the_wire(id, &self.ground.arrangement);
            self.tell_one(viewer, wired_packet::furniture_menu(number, &rows));
        }
    }

    fn rows_of_menu(&mut self, viewer: VisitId, clicked: Clicked) -> Vec<Row> {
        let buttons = self.buttons(matches!(clicked, Clicked::Somebody(_)));
        let mut rows = Vec::new();
        for (id, setup) in buttons {
            let Some(button) = button(&setup) else {
                continue;
            };
            let scene = scene(id, viewer, clicked);
            if !self.shows(button, viewer, clicked, &scene) {
                continue;
            }
            rows.push(Row {
                id,
                text: self.label(button, viewer, &scene),
                works: self.holds(button, ButtonState::Working, &scene),
            });
            if rows.len() >= Button::MOST {
                break;
            }
        }
        rows
    }

    /// Somebody has chosen a button in the menu of somebody or of something. It counts if it is there for them as things are
    /// now, whatever their client has shown them.
    pub(super) fn choose(&mut self, viewer: VisitId, of: MenuOf, id: ItemId) {
        let clicked = match of {
            MenuOf::Somebody(unit) => {
                let mut everybody = self.everybody();
                let who = everybody.find(|(_, other)| other.id() == unit);
                who.map(|(who, _)| Clicked::Somebody(who))
            }
            MenuOf::Piece(number) => {
                let id = ItemId::new(number.checked_abs().unwrap_or_default());
                let id = self.ground.arrangement.known(id);
                let is_there = self.ground.arrangement.item(id).is_some()
                    && on_the_wire(id, &self.ground.arrangement) == number;
                is_there.then_some(Clicked::Piece(id))
            }
        };
        let (Some(clicked), Some(setup)) = (clicked, self.wired.setup(id).map(Arc::clone)) else {
            return;
        };
        let Some(button) = button(&setup).filter(|_| self.visitor(viewer).is_some()) else {
            return;
        };
        let scene = scene(id, viewer, clicked);
        if !self.shows(button, viewer, clicked, &scene)
            || !self.holds(button, ButtonState::Working, &scene)
        {
            return;
        }
        let detail = Detail::Button {
            is_for_people: button.is_for_people(),
            name: button.name.as_str().into(),
        };
        self.happen(scene.event.detailed(detail));
    }

    /// Whether somebody who has clicked something sees a button in the menu of that.
    fn shows(&self, button: &Button, viewer: VisitId, clicked: Clicked, scene: &Scene) -> bool {
        let is_for_people = matches!(clicked, Clicked::Somebody(_));
        button.is_there()
            && button.is_for_people() == is_for_people
            && self.is_there_for(button, viewer, clicked)
            && self.holds(button, ButtonState::Seen, scene)
    }

    fn is_there_for(&self, button: &Button, viewer: VisitId, clicked: Clicked) -> bool {
        match clicked {
            Clicked::Piece(id) => {
                let hangs = self.ground.arrangement.wall_item(id).is_some();
                button.is_on_furniture(hangs)
            }
            Clicked::Somebody(Who::Visitor(visit)) => button
                .on_players()
                .is_some_and(|whose| self.is_one_of(whose, viewer, visit)),
            Clicked::Somebody(Who::Pet(pet)) => {
                let pet = self.companions.iter().find(|c| c.pet.id == pet);
                let viewer = self.visitor(viewer);
                pet.zip(viewer).is_some_and(|(pet, viewer)| {
                    button.is_on_pet(pet.pet.owner.id == viewer.profile.id)
                })
            }
            Clicked::Somebody(Who::Bot(_)) => button.is_on_bots(),
        }
    }

    /// Whether a player is one of those that a button is there for.
    fn is_one_of(&self, whose: Whose, viewer: VisitId, visit: VisitId) -> bool {
        match whose {
            Whose::All => true,
            Whose::Own => viewer == visit,
            Whose::Others => viewer != visit,
            Whose::SameTeam | Whose::OtherTeams => {
                let (own, theirs) = (self.side_of(viewer), self.side_of(visit));
                theirs.is_some() && (own == theirs) == (whose == Whose::SameTeam)
            }
        }
    }

    /// Whether all clauses hold that say whether a button is seen, or whether it works.
    fn holds(&self, button: &Button, about: ButtonState, scene: &Scene) -> bool {
        let mut clauses = button.clauses(about);
        clauses.all(|clause| self.is_so(&clause, scene))
    }

    fn is_so(&self, clause: &Clause<'_>, scene: &Scene) -> bool {
        let is_had = self.has_asked(&clause.what, scene);
        match clause.asks {
            Asks::Has => is_had,
            Asks::HasNot => !is_had,
            Asks::Compares(Some(order), against) => {
                let other = match against {
                    Against::Number(number) => Some(number.into()),
                    Against::Variable(other) => self.number_asked(&other, scene),
                    Against::Nothing => None,
                };
                let number = self.number_asked(&clause.what, scene);
                number
                    .zip(other)
                    .is_some_and(|(number, other)| order.holds(number, other))
            }
            Asks::Compares(None, _) | Asks::Nothing => false,
        }
    }

    /// What has a variable that a clause is about.
    fn bearer(&self, asked: &Asked<'_>, scene: &Scene) -> Option<Target> {
        let keeper = match asked.holder()? {
            Holder::Room => super::Keeper::Room,
            Holder::Furni => super::Keeper::Piece(scene.event.item?),
            Holder::User => {
                let who = if asked.users == UserSource::Clicked {
                    scene.event.target
                } else {
                    scene.event.who
                };
                self.keeper_of(who?)?
            }
            Holder::Context => return None,
        };
        Some(Target::Lasting(keeper))
    }

    fn has_asked(&self, asked: &Asked<'_>, scene: &Scene) -> bool {
        let bearer = self.bearer(asked, scene).zip(asked.variable);
        bearer.is_some_and(|(bearer, variable)| self.has(bearer, variable, scene))
    }

    /// The number of a variable that a clause is about, if whatever that is has it.
    fn number_asked(&self, asked: &Asked<'_>, scene: &Scene) -> Option<i64> {
        let bearer = self.bearer(asked, scene)?;
        let variable = asked.variable?;
        let is_had = self.has(bearer, variable, scene);
        is_had.then(|| self.number_of(bearer, variable, scene))?
    }

    /// What is written on a button as somebody sees it, with all that stands for something filled in.
    fn label(&mut self, button: &Button, viewer: VisitId, scene: &Scene) -> String {
        let name = self.visitor(viewer).map(|v| v.profile.name.clone());
        let text = self.counted_in(&button.label, &name.unwrap_or_default());
        cut(&self.worded(text, scene))
    }
}

/// The button a box is, if it is one.
pub(super) fn button(setup: &Setup) -> Option<&Button> {
    match setup {
        Setup::Extra(Extra::Button(button)) => Some(button),
        _ => None,
    }
}

/// What there is for a button to go by: who has clicked, and whom or what.
fn scene(id: ItemId, viewer: VisitId, clicked: Clicked) -> Scene {
    let event = Event::new(Cause::Chose, Some(Who::Visitor(viewer)));
    let event = match clicked {
        Clicked::Somebody(who) => event.to(who),
        Clicked::Piece(id) => event.with(id),
    };
    Scene::new(id, event, 0)
}
