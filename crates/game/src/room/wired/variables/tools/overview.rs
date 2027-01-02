//! Which variables there are in a room, and what has them.

use std::collections::{BTreeMap, BTreeSet};

use crate::furniture::ItemId;
use crate::furniture::wired::{Described, Held, Holder, PartId, Variable};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::event::Who;
use crate::room::wired::variables::Keeper;

/// The variables something has, by the boxes that make them.
pub(super) type Belongings = BTreeMap<ItemId, Held>;

/// The variables of people or of furniture, and who has which.
#[derive(Debug, Default)]
pub(super) struct Side<'a> {
    /// In the order of their names.
    pub(super) known: Vec<Described<'a>>,
    /// By the number people, pets and bots are told apart by, or that of the piece.
    pub(super) holders: BTreeMap<i32, Belongings>,
    /// The number clients have for a piece on loan, by the hotel's.
    pub(super) loans: BTreeMap<i32, i32>,
}

/// All variables of a room, and what has them.
#[derive(Debug, Default)]
pub(super) struct Overview<'a> {
    pub(super) people: Side<'a>,
    pub(super) furniture: Side<'a>,
    /// Those of the room, which has all of them.
    pub(super) room: Vec<Described<'a>>,
    pub(super) kept: Belongings,
    /// Those that go with an occasion.
    pub(super) occasion: Vec<Described<'a>>,
    /// The tables of other rooms among them.
    pub(super) borrowed: BTreeSet<ItemId>,
}

impl<'a> Overview<'a> {
    /// All the variables, in the order clients are told of them.
    pub(super) fn known(&self) -> Vec<Described<'a>> {
        let sides = [
            &self.people.known,
            &self.furniture.known,
            &self.room,
            &self.occasion,
        ];
        sides.into_iter().flatten().cloned().collect()
    }
}

/// The number something is known by in the creator tools.
pub(super) const fn number_of(keeper: Keeper) -> i32 {
    match keeper {
        Keeper::Somebody(number) => number,
        Keeper::Piece(id) => id.get(),
        Keeper::Room => 0,
    }
}

impl<C: Client> Room<C> {
    /// The number a client knows something by in the creator tools.
    pub(super) fn shown_number(&self, keeper: Keeper) -> i32 {
        match keeper {
            Keeper::Piece(id) => self.ground.arrangement.known(id).shown(),
            keeper => number_of(keeper),
        }
    }

    /// Everybody who can have variables and is there, by what they keep them under.
    pub(super) fn everybody_here(&self) -> BTreeSet<Keeper> {
        let people = self.visitors.iter().map(|v| Who::Visitor(v.visit));
        let bots = self.residents.iter().map(|r| Who::Bot(r.bot.id));
        let pets = self.companions.iter().map(|c| Who::Pet(c.pet.id));
        let all = people.chain(bots).chain(pets);
        all.filter_map(|who| self.keeper_of(who)).collect()
    }

    /// Every piece there is that can have some.
    fn every_piece(&self) -> Vec<Keeper> {
        let floor = self.ground.arrangement.floor_items();
        let floor = floor.map(|item| Keeper::Piece(item.item.id));
        let walls = self.ground.arrangement.wall_items();
        let walls = walls.map(|item| Keeper::Piece(item.item.id));
        floor.chain(walls).collect()
    }

    /// Whether something counts among what has variables. Pets and bots only do if they have one of their own.
    pub(super) fn is_among_holders(&self, keeper: Keeper) -> bool {
        !matches!(keeper, Keeper::Somebody(..=0)) || self.wired.values.has_any(keeper)
    }

    /// What is there and has a variable, `everybody` being who is there. Nothing has a pointer, and who has which
    /// table is not said.
    pub(super) fn having(
        &self,
        (id, holder): (ItemId, Holder),
        everybody: &BTreeSet<Keeper>,
    ) -> Vec<(Keeper, Held)> {
        let is_here = |keeper: &Keeper| match keeper {
            Keeper::Somebody(_) => everybody.contains(keeper),
            Keeper::Piece(_) | Keeper::Room => true,
        };
        if let Some(part) = PartId::of(id, holder) {
            let maker = self.wired.own_maker(part.of, holder);
            let trimmings = self.trimmings(part.of);
            let part_of = maker.and_then(|maker| trimmings.part(part, maker.has_value));
            let Some(worked_out) = part_of else {
                return Vec::new();
            };
            let zone = &self.settings.wired.zone;
            let whole = self.wired.values.of(part.of);
            let whole = whole.map(|one| self.as_of_today(part.of, one));
            let parts = whole.filter(|(keeper, _)| is_here(keeper));
            let parts = parts.filter_map(|(keeper, held)| {
                let number = worked_out.value(&held, zone);
                let is_had = number.is_some() || !worked_out.is_a_sign();
                is_had.then_some((keeper, Held { number, ..held }))
            });
            return parts.collect();
        }
        if !self.wired.is_echo(id) {
            let held = self.wired.values.of(id);
            let held = held.map(|one| self.as_of_today(id, one));
            return held.filter(|(keeper, _)| is_here(keeper)).collect();
        }
        match self.wired.echoed(id) {
            Some(Variable::Made(there)) => {
                let there = self.having((*there, holder), everybody).into_iter();
                let otherwise = |held: Held| Held {
                    number: held.number.or(Some(0)),
                    ..held
                };
                there
                    .map(|(keeper, held)| (keeper, otherwise(held)))
                    .collect()
            }
            Some(Variable::BuiltIn(_)) => {
                let all = match holder {
                    Holder::User => {
                        let everybody = everybody.iter().copied();
                        everybody
                            .filter(|&who| self.is_among_holders(who))
                            .collect()
                    }
                    Holder::Furni => self.every_piece(),
                    Holder::Room | Holder::Context => Vec::new(),
                };
                let had = all.into_iter();
                had.filter_map(|keeper| Some((keeper, self.kept_by_echo((keeper, id))?)))
                    .collect()
            }
            None => Vec::new(),
        }
    }

    /// The variables of people or furniture among some, and who has them.
    fn side_of_all<'a>(
        &self,
        all: &[Described<'a>],
        holder: Holder,
        everybody: &BTreeSet<Keeper>,
    ) -> Side<'a> {
        let known = of(all, holder);
        let mut holders: BTreeMap<i32, Belongings> = BTreeMap::new();
        let mut loans = BTreeMap::new();
        for variable in &known {
            if variable.is_pointer() || variable.table().is_some() {
                continue;
            }
            for (keeper, held) in self.having((variable.id(), holder), everybody) {
                let number = number_of(keeper);
                let shown = self.shown_number(keeper);
                if shown != number {
                    loans.insert(number, shown);
                }
                let belongings = holders.entry(number).or_default();
                belongings.insert(variable.id(), held);
            }
        }
        Side {
            known,
            holders,
            loans,
        }
    }

    /// What a variable is for the room, which has all of its own from the beginning.
    pub(super) fn kept_by_room(&self, variable: &Described<'_>) -> Held {
        let id = variable.id();
        if variable.is_pointer() || variable.table().is_some() {
            return Held {
                number: Some(0),
                ..Held::default()
            };
        }
        let held = self.kept((Keeper::Room, id)).or_else(|| {
            // What is not so of one just now is nothing, and has its times all the same.
            let whole = self.worked_out(id, Holder::Room)?.of;
            let whole = self.wired.values.get((Keeper::Room, whole))?;
            Some(Held {
                number: None,
                ..*whole
            })
        });
        let held = held.unwrap_or_default();
        Held {
            number: held.number.or(Some(0)),
            ..held
        }
    }

    /// All variables of the room, and what has them.
    pub(super) fn overview(&self) -> Overview<'_> {
        let all = self.known_variables();
        let everybody = self.everybody_here();
        let room = of(&all, Holder::Room);
        let kept = room.iter();
        let kept = kept.map(|variable| (variable.id(), self.kept_by_room(variable)));
        Overview {
            people: self.side_of_all(&all, Holder::User, &everybody),
            furniture: self.side_of_all(&all, Holder::Furni, &everybody),
            kept: kept.collect(),
            room,
            occasion: self.of_the_occasion(&all),
            borrowed: all
                .iter()
                .filter(|variable| variable.table().is_some())
                .map(Described::id)
                .filter(|&id| self.wired.reference(id).is_some())
                .collect(),
        }
    }

    /// Those among some that go with an occasion: what boxes make, what stands for others, what is another by one more
    /// name, and what is known of marked rows.
    fn of_the_occasion<'a>(&'a self, all: &[Described<'a>]) -> Vec<Described<'a>> {
        let mut own = of(all, Holder::Context);
        own.sort_by_key(
            |variable| match (variable.is_pointer(), variable.is_echo()) {
                (false, false) => 0,
                (true, _) => 1,
                (false, true) => 2,
            },
        );
        own.extend(self.marked_variables());
        own
    }
}

/// Those among some variables that something of this sort has, in the order of their names.
fn of<'a>(all: &[Described<'a>], holder: Holder) -> Vec<Described<'a>> {
    let own = all.iter().filter(|variable| variable.holder() == holder);
    let mut own: Vec<Described<'a>> = own.cloned().collect();
    Described::sort(&mut own);
    own
}
