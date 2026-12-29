//! What programs do with the variables of a room over the web.
//!
//! A box in the room holds [keys](crate::furniture::wired::WebKeys) for that. The room knows nothing of the web: the server hands
//! it a [`WebCall`], which it does in one go like any other command. While it does, the call sees the room as a [`WebRoom`], so
//! that nobody comes in or goes halfway through.
//!
//! Only what boxes of this room make is there for programs, and only if it is remembered for good and is no table.

use std::collections::BTreeSet;
use std::fmt;

use crate::furniture::wired::{Extra, Held, Holder, Origins, Setup, Variable, WebKeys};
use crate::furniture::{ItemId, Mount};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::event::Who;
use crate::room::wired::variables::{Keeper, VariableEntry};

/// A variable that programs can get at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebVariable {
    /// The box that makes it.
    pub id: ItemId,
    /// What it is called.
    pub name: String,
    /// What has it: people, furniture or the room.
    pub holder: Holder,
    /// Whether it is a number.
    pub has_number: bool,
    /// Whether its numbers are called something.
    pub has_names: bool,
}

/// What sort of thing has variables, as programs tell them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WebSort {
    /// People, be they there or not.
    Users,
    /// Pets.
    Pets,
    /// Bots.
    Bots,
    /// Furniture on the floor.
    Floor,
    /// Furniture on the walls.
    Wall,
}

impl WebSort {
    /// Whose variables these have.
    #[must_use]
    pub const fn holder(self) -> Holder {
        match self {
            Self::Users | Self::Pets | Self::Bots => Holder::User,
            Self::Floor | Self::Wall => Holder::Furni,
        }
    }
}

/// A room as a call over the web sees it. Whatever something is of one of the sorts goes by its own number.
pub trait WebRoom {
    /// The keys in the room, if there is just one box that has any.
    fn keys(&self) -> Option<&WebKeys>;

    /// Whether that box is of whoever has the room. Its keys are good for nothing otherwise.
    fn is_owned(&self) -> bool;

    /// The variables, those of the room first, then those of furniture and those of people.
    fn variables(&self) -> Vec<WebVariable>;

    /// Whether something is in the room. Whoever has any variable for good is taken for being there.
    fn knows(&self, sort: WebSort, number: i32) -> bool;

    /// What somebody, a pet or a bot that is there is called.
    fn name_of(&self, sort: WebSort, number: i32) -> Option<String>;

    /// What a variable is for something, if it has it.
    fn value_of(&self, variable: &WebVariable, sort: WebSort, number: i32) -> Option<Held>;

    /// All of a sort that have a variable.
    fn holders(&self, variable: &WebVariable, sort: WebSort) -> Vec<(i32, Held)>;

    /// What a variable is for the room.
    fn value_for_room(&self, variable: &WebVariable) -> Held;

    /// Gives something a variable, or gives it anew.
    fn give(&mut self, variable: &WebVariable, sort: WebSort, number: i32, value: Option<i32>);

    /// Changes the number of one that something has.
    fn change(&mut self, variable: &WebVariable, sort: WebSort, number: i32, value: i32);

    /// Takes one from something.
    fn remove(&mut self, variable: &WebVariable, sort: WebSort, number: i32);

    /// Changes the number of one of the room.
    fn change_for_room(&mut self, variable: &WebVariable, value: i32);

    /// Takes a variable from all that have it, and says how many those were.
    fn clear(&mut self, variable: &WebVariable) -> usize;
}

/// What is done with a room. It must not wait for anything.
type Call = Box<dyn FnOnce(&mut dyn WebRoom) + Send>;

/// Something a program wants of a room. If it is dropped nothing comes of it, which whoever has sent it has to notice.
pub struct WebCall(Call);

impl WebCall {
    /// A call that does this with the room. It must not wait: the whole room does, for as long as it takes.
    pub fn new(call: impl FnOnce(&mut dyn WebRoom) + Send + 'static) -> Self {
        Self(Box::new(call))
    }

    /// Does it with a room.
    pub fn see_to(self, room: &mut dyn WebRoom) {
        (self.0)(room);
    }
}

impl fmt::Debug for WebCall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WebCall(..)")
    }
}

/// What somebody or something keeps its variables under, if there can be any such thing.
fn keeper(sort: WebSort, number: i32) -> Option<Keeper> {
    Some(match sort {
        WebSort::Users => Keeper::Somebody(number),
        WebSort::Pets => Keeper::pet(number)?,
        WebSort::Bots => Keeper::bot(number)?,
        WebSort::Floor | WebSort::Wall => Keeper::Piece(ItemId::new(number)),
    })
}

impl<C: Client> Room<C> {
    /// Does something over the web.
    pub(in crate::room::wired) fn browse(&mut self, call: WebCall) {
        call.see_to(self);
    }

    /// The keys in the room, if there is just one box that has any.
    fn web_keys(&self) -> Option<(ItemId, &WebKeys)> {
        let mut boxes = self
            .wired
            .boxes
            .iter()
            .filter_map(|(&id, placed)| match &*placed.setup {
                Setup::Extra(Extra::WebApi(keys)) => Some((id, &**keys)),
                _ => None,
            });
        let only = boxes.next()?;
        boxes.next().is_none().then_some(only)
    }

    /// Changes a variable for a program, and sees to all that comes of it.
    fn change_over_the_web<T>(&mut self, what: impl FnOnce(&mut Self) -> T) -> T {
        self.change_for(Origins::WEB, what)
    }
}

impl<C: Client> WebRoom for Room<C> {
    fn keys(&self) -> Option<&WebKeys> {
        self.web_keys().map(|(_, keys)| keys)
    }

    fn is_owned(&self) -> bool {
        let owner = self
            .web_keys()
            .and_then(|(id, _)| self.ground.arrangement.item(id));
        owner.is_some_and(|item| item.owner.id == self.settings.owner.id)
    }

    fn variables(&self) -> Vec<WebVariable> {
        let is_plain = |name: &str| {
            let is_sign = |sign: u8| sign.is_ascii_alphanumeric() || sign == b'_';
            (1..=40).contains(&name.len()) && name.bytes().all(is_sign)
        };
        let known = self.known_variables();
        let own = known.iter().filter(|variable| {
            let made = self.wired.own_maker(variable.id(), variable.holder());
            made.is_some_and(|made| made.lasts.is_kept() && made.table.is_none())
                && is_plain(variable.name())
        });
        let own = own.map(|variable| WebVariable {
            id: variable.id(),
            name: variable.name().to_owned(),
            holder: variable.holder(),
            has_number: variable.has_number(),
            has_names: self.trimmings(variable.id()).naming.is_there(),
        });
        let mut own: Vec<WebVariable> = own.collect();
        // As they are listed in the tools.
        own.sort_by_cached_key(|variable| {
            let id = Variable::Made(variable.id).on_the_wire(variable.holder);
            let name = variable.name.to_lowercase();
            (variable.holder.on_the_wire(), name, id)
        });
        own
    }

    fn knows(&self, sort: WebSort, number: i32) -> bool {
        let Some(keeper) = keeper(sort, number) else {
            return false;
        };
        let arrangement = &self.ground.arrangement;
        match sort {
            WebSort::Users => self.who_is(keeper).is_some() || self.wired.values.has_any(keeper),
            WebSort::Pets | WebSort::Bots => self.who_is(keeper).is_some(),
            WebSort::Floor => arrangement.floor_item(ItemId::new(number)).is_some(),
            WebSort::Wall => {
                let item = arrangement.item(ItemId::new(number));
                item.is_some_and(|item| item.definition.mount == Mount::Wall)
            }
        }
    }

    fn name_of(&self, sort: WebSort, number: i32) -> Option<String> {
        let who = self.who_is(keeper(sort, number)?)?;
        Room::name_of(self, who).filter(|name| !name.is_empty())
    }

    fn value_of(&self, variable: &WebVariable, sort: WebSort, number: i32) -> Option<Held> {
        let held = *self
            .wired
            .values
            .get((keeper(sort, number)?, variable.id))?;
        let number = held.number.unwrap_or_default();
        Some(Held {
            number: variable.has_number.then_some(number),
            ..held
        })
    }

    fn holders(&self, variable: &WebVariable, sort: WebSort) -> Vec<(i32, Held)> {
        let everybody: BTreeSet<Keeper> = self.everybody_here();
        let holders = self.wired.values.of(variable.id).filter_map(|(keeper, _)| {
            let number = match (sort, keeper) {
                (WebSort::Users, Keeper::Somebody(user @ 1..)) => user,
                (WebSort::Pets | WebSort::Bots, keeper) => {
                    everybody.get(&keeper)?;
                    match (sort, self.who_is(keeper)?) {
                        (WebSort::Pets, Who::Pet(pet)) => pet.get(),
                        (WebSort::Bots, Who::Bot(bot)) => bot.get(),
                        _ => return None,
                    }
                }
                (WebSort::Floor | WebSort::Wall, Keeper::Piece(id)) => {
                    self.knows(sort, id.get()).then_some(id.get())?
                }
                _ => return None,
            };
            Some((number, self.value_of(variable, sort, number)?))
        });
        holders.collect()
    }

    fn value_for_room(&self, variable: &WebVariable) -> Held {
        let held = self.wired.values.get((Keeper::Room, variable.id));
        let held = held.copied().unwrap_or_default();
        Held {
            number: held.number.or(Some(0)),
            ..held
        }
    }

    fn give(&mut self, variable: &WebVariable, sort: WebSort, number: i32, value: Option<i32>) {
        let Some(keeper) = keeper(sort, number) else {
            return;
        };
        let place = (keeper, variable.id);
        if self.is_there(keeper) {
            self.change_over_the_web(|room| room.give_one(place, value.unwrap_or_default()));
        } else {
            self.keep_quietly(place, value);
        }
    }

    fn change(&mut self, variable: &WebVariable, sort: WebSort, number: i32, value: i32) {
        let Some(keeper) = keeper(sort, number) else {
            return;
        };
        let place = (keeper, variable.id);
        if self.is_there(keeper) {
            self.change_over_the_web(|room| room.can_be_set(place) && room.set(place, value));
        } else {
            self.set_quietly(place, value);
        }
    }

    fn remove(&mut self, variable: &WebVariable, sort: WebSort, number: i32) {
        let Some(keeper) = keeper(sort, number) else {
            return;
        };
        let place = (keeper, variable.id);
        if self.is_there(keeper) {
            self.change_over_the_web(|room| room.take_one(place));
        } else if self.wired.values.take(place).is_some() {
            self.note(VariableEntry::Lost(keeper, variable.id));
        }
    }

    fn change_for_room(&mut self, variable: &WebVariable, value: i32) {
        let place = (Keeper::Room, variable.id);
        self.change_over_the_web(|room| room.can_be_set(place) && room.set(place, value));
    }

    fn clear(&mut self, variable: &WebVariable) -> usize {
        let (id, holder) = (variable.id, variable.holder);
        if holder == Holder::Room {
            let is_taken = self.change_over_the_web(|room| room.take_one((Keeper::Room, id)));
            return usize::from(is_taken);
        }
        self.change_over_the_web(|room| room.take_from_all(id, holder))
    }
}

#[cfg(test)]
mod tests {
    use super::{WebSort, keeper};

    #[test]
    fn pets_and_bots_are_told_apart_from_people_with_the_same_number() {
        let sorts = [WebSort::Users, WebSort::Pets, WebSort::Bots, WebSort::Floor];
        let keepers = sorts.map(|sort| keeper(sort, 7));
        assert!(keepers.iter().all(Option::is_some));
        for (index, one) in keepers.iter().enumerate() {
            assert!(keepers.iter().skip(index + 1).all(|other| other != one));
        }
    }
}
