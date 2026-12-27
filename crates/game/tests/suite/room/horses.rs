//! What horses wear.

use std::sync::Arc;

use polaris_game::furniture::FloorItem;
use polaris_game::room::pet::packet as pet_packet;
use polaris_game::room::pet::{Attire, Grooming, Horse, Lodging, Looks, PetEntry, Saddle};
use polaris_game::walking::Unit;
use polaris_game::{
    Arrangement, Command, Direction, Entry, Item, ItemId, Pet, PetId, Rights, Room, Settings,
    VisitId,
};
use polaris_protocol::PacketReader;
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::pets::pet;
use super::stage::{Ear, Pages, at, furnished};

const HORSE: PetId = PetId::new(50);
const THING: ItemId = ItemId::new(5);

const fn saddle(article: i32) -> Saddle {
    Saddle {
        article,
        part: 9,
        palette: 0,
        effect: 77,
    }
}

fn thing(attire: Option<Attire>) -> Item {
    let mut thing = item("default", THING, "0");
    Arc::make_mut(&mut thing.definition).service.attire = attire;
    thing
}

fn horse(saddle: Option<Saddle>) -> Pet {
    Pet {
        breed: 5,
        looks: Looks::Horse(Horse {
            mane: 1,
            mane_colour: 2,
            saddle,
            is_for_all: false,
        }),
        ..pet(HORSE.get(), 1)
    }
}

/// A stable with a horse of user 1, a thing of theirs in the corner, and them.
fn stable(horse: Pet, thing: Item) -> (Room<Ear>, Pages, VisitId, Ear) {
    let thing = FloorItem {
        item: thing,
        position: at(4, 2),
        rotation: Direction::North,
        z: 0.0,
    };
    let (room, pages) = furnished(Settings::default(), Arrangement::new([thing], [], false));
    let mut room = room.with_pets([Lodging {
        pet: horse,
        position: at(3, 1),
        height: 0.0,
        facing: Direction::North,
    }]);
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    pages.take_all();
    ear.take();
    (room, pages, one, ear)
}

/// What horses have come to look like, and what else there is in the ledger.
fn entered(pages: &Pages) -> (Vec<Horse>, Vec<String>) {
    let (mut looks, mut others) = (Vec::new(), Vec::new());
    for entry in pages.take_all() {
        match entry {
            Entry::Pet(PetEntry::Changed(lodging)) => {
                if let Looks::Horse(horse) = lodging.pet.looks {
                    looks.push(horse);
                }
            }
            Entry::Pet(PetEntry::SaddleOff(user, article)) => {
                others.push(format!("saddle {article} for {user}"));
            }
            Entry::Pet(PetEntry::WornOut(_, id)) => others.push(format!("{id} is worn out")),
            Entry::Discarded(id) => others.push(format!("{id} is gone")),
            Entry::Refused(_, id) => others.push(format!("{id} stays")),
            _ => {}
        }
    }
    (looks, others)
}

#[test]
fn a_saddle_goes_onto_a_horse_and_the_one_before_goes_back() {
    let new = Attire::Saddle(saddle(8));
    let (mut room, pages, one, ear) = stable(horse(Some(saddle(7))), thing(Some(new)));
    room.apply(Command::Groom(one, HORSE, Grooming::With(THING)));
    let (looks, others) = entered(&pages);
    assert_eq!(looks[0].saddle, Some(saddle(8)));
    assert_eq!(others, ["saddle 7 for 1", "5 is gone"]);
    assert!(ear.take().iter().any(|heard| heard.contains("picked up 5")));

    // One that nobody knows does not go back to anybody.
    let (mut room, pages, one, _) = stable(horse(Some(saddle(0))), thing(Some(new)));
    room.apply(Command::Groom(one, HORSE, Grooming::With(THING)));
    assert_eq!(entered(&pages).1, ["5 is gone"]);
}

#[test]
fn what_somebody_has_with_them_goes_onto_a_horse_as_well() {
    let (mut room, pages, one, _) = stable(horse(None), thing(None));
    for (attire, right) in [
        (Attire::Mane(101), (101, 2)),
        (Attire::ManeColour(50), (101, 50)),
    ] {
        let own = Box::new(thing(Some(attire)));
        room.apply(Command::Groom(one, HORSE, Grooming::WithOwn(own)));
        let (looks, others) = entered(&pages);
        assert_eq!((looks[0].mane, looks[0].mane_colour), right);
        assert_eq!(others, ["5 is worn out", "5 is gone"]);
    }
}

#[test]
fn only_what_is_for_horses_and_is_theirs_is_used_up() {
    let mut rented = thing(Some(Attire::Mane(3)));
    rented.rented_for = 100;
    let mane = Some(Attire::Mane(3));
    let wild = Pet {
        looks: Looks::Plain,
        ..horse(None)
    };
    let stranger = Pet {
        owner: pet(1, 2).owner,
        ..horse(None)
    };
    for (horse, thing) in [
        (horse(None), thing(None)),
        (horse(None), rented),
        (wild, thing(mane)),
        (stranger, thing(mane)),
    ] {
        let (mut room, pages, one, ear) = stable(horse, thing.clone());
        room.apply(Command::Groom(one, HORSE, Grooming::With(THING)));
        assert_eq!(entered(&pages), (vec![], vec![]));
        room.apply(Command::Groom(
            one,
            HORSE,
            Grooming::WithOwn(Box::new(thing)),
        ));
        assert_eq!(entered(&pages), (vec![], vec!["5 stays".to_owned()]));
        assert_eq!(ear.take(), [""; 0]);
    }
}

#[test]
fn a_saddle_is_taken_off() {
    for (had, otherwise, right) in [
        (Some(saddle(7)), Some(3), vec!["saddle 7 for 1"]),
        (Some(saddle(0)), Some(3), vec!["saddle 3 for 1"]),
        (Some(saddle(0)), None, vec![]),
        (None, Some(3), vec![]),
    ] {
        let (mut room, pages, one, _) = stable(horse(had), thing(None));
        room.apply(Command::Groom(one, HORSE, Grooming::Unsaddle(otherwise)));
        let (looks, others) = entered(&pages);
        assert_eq!(others, right);
        assert_eq!(looks.len(), right.len());
        assert!(looks.iter().all(|horse| horse.saddle.is_none()));
    }
}

#[test]
fn the_owner_says_whether_anybody_may_ride() {
    let (mut room, pages, one, _) = stable(horse(None), thing(None));
    for right in [true, false] {
        room.apply(Command::Groom(one, HORSE, Grooming::OpenOrClose));
        assert_eq!(entered(&pages).0[0].is_for_all, right);
    }
}

#[test]
fn a_client_is_told_how_a_horse_looks() {
    let told = |saddle| {
        let packet = pet_packet::horse(
            &horse(saddle),
            &Unit::new(4, at(0, 0), 0.0, Direction::North),
        )
        .unwrap();
        let mut body = PacketReader::new(&packet.frame()[6..]);
        let mut numbers: Vec<i32> = (0..4).map(|_| body.read_i32().unwrap()).collect();
        assert_eq!(body.read_string().unwrap(), "ffffff");
        let parts = if saddle.is_some() { 11 } else { 8 };
        numbers.extend((0..parts).map(|_| body.read_i32().unwrap()));
        let flags = [(); 2].map(|()| body.read_bool().unwrap());
        assert_eq!(flags, [saddle.is_some(), false]);
        assert!(body.read_bool().is_err());
        numbers
    };
    let species = horse(None).species.number;
    let mane = [2, 1, 2, 3, 1, 2];
    assert_eq!(told(None), [&[4, 50, species, 5, 1, 2][..], &mane].concat());
    let saddled = [&[4, 50, species, 5, 2, 3][..], &mane, &[4, 9, 0]].concat();
    assert_eq!(told(Some(saddle(7))), saddled);
}
