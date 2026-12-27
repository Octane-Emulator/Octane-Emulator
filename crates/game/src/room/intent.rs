//! What somebody walks somewhere for, and does once they are there.

use super::Room;
use super::pet::PetId;
use super::visitor::{Client, VisitId};
use crate::floor::Position;
use crate::furniture::ItemId;

/// What somebody is on their way to do. It comes to nothing if they are sent anywhere else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Intent {
    /// Where they have to be for it.
    goal: Position,
    act: Act,
}

/// Something one has to be near for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Act {
    /// Scratching a pet.
    Scratch(PetId),
    /// Getting on a horse.
    Mount(PetId),
    /// Giving a pet what they hold.
    HandOver(PetId),
    /// Giving somebody else what they hold.
    HandTo(VisitId),
    /// Filling a bowl with water.
    Fill(ItemId),
    /// Using a machine.
    Vend(ItemId),
    /// Pressing a switch.
    Press(ItemId),
    /// Setting off fireworks.
    Launch(ItemId),
    /// Striking something until it breaks.
    Crack(ItemId),
    /// Stepping into a teleporter.
    Board(ItemId),
}

impl Intent {
    pub(super) const fn new(goal: Position, act: Act) -> Self {
        Self { goal, act }
    }

    pub(super) const fn act(self) -> Act {
        self.act
    }
}

impl<C: Client> Room<C> {
    /// Has somebody walk up to a square for something. If they are beside it already they do it at
    /// once, and if there is no way there, not at all.
    pub(super) fn approach(&mut self, visit: VisitId, target: Position, act: Act) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let from = visitor.unit.position();
        let Some(goal) = self.ground.square_beside(target, from) else {
            return;
        };
        if goal == from {
            self.perform(visit, act);
            return;
        }
        self.go_and(visit, goal, act);
    }

    /// Sends somebody to a square, to do something there.
    pub(super) fn go_and(&mut self, visit: VisitId, goal: Position, act: Act) {
        self.send(visit, goal);
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit)
            && visitor.may_be_sent()
            && visitor.unit.goal() == goal
        {
            visitor.intent = Some(Intent { goal, act });
        }
    }

    /// Sends somebody to a square, if they can go anywhere.
    pub(super) fn send(&mut self, visit: VisitId, goal: Position) {
        let visitor = self.visitors.iter_mut().find(|v| v.visit == visit);
        if let Some(visitor) = visitor.filter(|visitor| visitor.may_be_sent()) {
            self.ground.drive(&mut visitor.unit, goal);
        }
    }

    /// Has everybody do what they came for who has arrived.
    pub(super) fn carry_out_intents(&mut self) {
        let mut arrived = Vec::new();
        for visitor in &mut self.visitors {
            let unit = &visitor.unit;
            let is_there = |intent: &Intent| unit.position() == intent.goal;
            match visitor.intent {
                Some(intent) if unit.goal() != intent.goal => visitor.intent = None,
                Some(intent) if is_there(&intent) => {
                    visitor.intent = None;
                    arrived.push((visitor.visit, intent.act));
                }
                _ => {}
            }
        }
        for (visit, act) in arrived {
            self.perform(visit, act);
        }
    }

    fn perform(&mut self, visit: VisitId, act: Act) {
        match act {
            Act::Scratch(pet) => self.reach_pet(visit, pet),
            Act::Mount(horse) => self.mount(visit, horse),
            Act::HandOver(pet) => self.give_pet(visit, pet),
            Act::HandTo(whom) => self.hand_to(visit, whom),
            Act::Fill(bowl) => self.fill(bowl),
            Act::Vend(machine) => self.vend(visit, machine),
            Act::Press(switch) => self.press_switch(visit, switch),
            Act::Launch(rocket) => self.launch(visit, rocket),
            Act::Crack(item) => self.crack(visit, item),
            Act::Board(booth) => self.board(visit, booth),
        }
    }
}
