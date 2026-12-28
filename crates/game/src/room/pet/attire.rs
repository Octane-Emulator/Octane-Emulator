//! What horses wear: saddles, and colours for their coat and mane.

use super::packet as pet_packet;
use super::{Looks, PetEntry, PetId, Saddle};
use crate::furniture::{Item, ItemId};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};

/// How many markings a coat comes in, each with a number of its own.
const MARKINGS: i32 = 4;

/// What a piece of furniture does to the looks of a horse. It is gone afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attire {
    /// Its coat has this colour, and the marking it had.
    Coat(i32),
    /// Its mane and tail are cut like this, by the client's number.
    Mane(i32),
    /// They have this colour, by the client's number.
    ManeColour(i32),
    /// It has this saddle on.
    Saddle(Saddle),
}

/// Something somebody does with a horse. But for riding, it has to be theirs.
#[derive(Debug, Clone, PartialEq)]
pub enum Grooming {
    /// They get on it, or off the one they are on.
    Ride,
    /// They use something that is in the room.
    With(ItemId),
    /// They use something of their own that is in no room.
    WithOwn(Box<Item>),
    /// They take its saddle off. If nobody knows any more which one it has on, it is this one, by its number in the
    /// catalogue.
    Unsaddle(Option<i32>),
    /// They let anybody ride it, or nobody but themselves any more.
    OpenOrClose,
}

/// The coat of a horse with this one, once it is dyed.
const fn dyed(coat: i32, colour: i32) -> i32 {
    let first = match colour {
        0 => return 0,
        1..=12 => colour * MARKINGS - 2,
        13..=17 => colour * MARKINGS + 9,
        18 => 86,
        // One of the hotel's own.
        _ => return colour.saturating_mul(MARKINGS).saturating_sub(2),
    };
    let marking = match coat {
        2..=49 => (coat - 2) % MARKINGS,
        61..=80 => (coat - 61) % MARKINGS,
        86..=89 => coat - 86,
        _ => 0,
    };
    first + marking
}

impl<C: Client> Room<C> {
    /// Somebody does something with a horse.
    pub(in crate::room) fn groom(&mut self, visit: VisitId, id: PetId, grooming: Grooming) {
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let horse = self.companion(id).map(|companion| &companion.pet);
        if horse.is_some_and(|pet| pet.plant().is_some()) {
            self.nurse(visit, id, grooming);
            return;
        }
        let is_theirs = horse.is_some_and(|horse| {
            Some(horse.owner.id) == user && matches!(horse.looks, Looks::Horse(_))
        });
        match grooming {
            Grooming::Ride => self.ride_or_get_off(visit, id),
            Grooming::WithOwn(item) => {
                let attire = item.definition.service.attire;
                let attire = attire.filter(|_| is_theirs && item.rented_for < 0);
                if let Some((attire, user)) = attire.zip(user) {
                    self.dress_horse(user, id, attire);
                    // The room has seen it by the time that they are told.
                    self.ledger
                        .enter(Entry::Pet(PetEntry::WornOut(visit, item.id)));
                    self.ledger.enter(Entry::Discarded(item.id));
                } else {
                    self.ledger.enter(Entry::Refused(visit, item.id));
                }
            }
            _ if !is_theirs => {}
            Grooming::With(item) => {
                let thing = self.ground.arrangement.item(item).filter(|item| {
                    Some(item.owner.id) == user && item.rented_for < 0 && !self.is_going(item.id)
                });
                let attire = thing.and_then(|thing| thing.definition.service.attire);
                if let Some((attire, user)) = attire.zip(user) {
                    self.dress_horse(user, id, attire);
                    self.do_away_with(item);
                    self.ledger.enter(Entry::Discarded(item));
                }
            }
            Grooming::Unsaddle(otherwise) => self.unsaddle(id, otherwise),
            Grooming::OpenOrClose => {
                self.change_horse(id, |_, horse| horse.is_for_all = !horse.is_for_all);
                let horse = self.companion(id);
                let is_shut = horse.is_some_and(|horse| {
                    horse.rider != Some(visit)
                        && matches!(&horse.pet.looks, Looks::Horse(looks) if !looks.is_for_all)
                });
                if is_shut {
                    self.throw_off(id, true);
                }
                if let Some(horse) = self.companion(id) {
                    self.tell_one(visit, pet_packet::horse(&horse.pet, &horse.unit));
                }
            }
        }
    }

    /// Puts something on a horse. The saddle it had on goes back to whose it is.
    fn dress_horse(&mut self, user: i32, id: PetId, attire: Attire) {
        let mut had = None;
        self.change_horse(id, |breed, horse| match attire {
            Attire::Coat(colour) => *breed = dyed(*breed, colour),
            Attire::Mane(mane) => horse.mane = mane,
            Attire::ManeColour(colour) => horse.mane_colour = colour,
            Attire::Saddle(saddle) => had = horse.saddle.replace(saddle),
        });
        self.show_horse(id);
        if let Some(had) = had.filter(|had| had.article > 0) {
            self.ledger
                .enter(Entry::Pet(PetEntry::SaddleOff(user, had.article)));
        }
    }

    fn unsaddle(&mut self, id: PetId, otherwise: Option<i32>) {
        let Some(pet) = self.companion(id).map(|companion| &companion.pet) else {
            return;
        };
        let Looks::Horse(horse) = &pet.looks else {
            return;
        };
        if self.is_ridden(id) {
            return;
        }
        let user = pet.owner.id;
        let article = horse.saddle.map(|saddle| saddle.article);
        let known = article.filter(|&article| article > 0);
        let Some(article) = known.or(otherwise).filter(|_| article.is_some()) else {
            return;
        };
        self.change_horse(id, |_, horse| horse.saddle = None);
        self.show_horse(id);
        self.ledger
            .enter(Entry::Pet(PetEntry::SaddleOff(user, article)));
    }

    /// Changes something about a horse and its breed, and has it written down.
    fn change_horse(&mut self, id: PetId, change: impl FnOnce(&mut i32, &mut super::Horse)) {
        let companion = self.companions.iter_mut().find(|c| c.pet.id == id);
        if let Some(companion) = companion
            && let Looks::Horse(horse) = &mut companion.pet.looks
        {
            change(&mut companion.pet.breed, horse);
            self.write_down_pet(id);
        }
    }

    /// Shows everybody how a horse looks.
    fn show_horse(&self, id: PetId) {
        if let Some(horse) = self.companion(id) {
            self.tell(pet_packet::horse(&horse.pet, &horse.unit));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::dyed;

    #[test]
    fn a_dyed_horse_keeps_its_marking() {
        assert_eq!(
            [0, 1, 2, 5, 9, 49].map(|coat| dyed(coat, 2)),
            [6, 6, 6, 9, 9, 9]
        );
        assert_eq!([4, 63, 88].map(|coat| dyed(coat, 13)), [63, 63, 63]);
        assert_eq!([4, 63, 88].map(|coat| dyed(coat, 18)), [88, 88, 88]);
        assert_eq!([4, 63, 88].map(|coat| dyed(coat, 0)), [0, 0, 0]);
        assert_eq!([4, 63, 88].map(|coat| dyed(coat, 30)), [118, 118, 118]);
    }
}
