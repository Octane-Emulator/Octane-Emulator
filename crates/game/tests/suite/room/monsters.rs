//! Monster plants and nests to breed in, partly held to what the emulator's own classes answered.

use std::sync::{Arc, Mutex};

use polaris_game::furniture::{FloorItem, ItemId, Owner};
use polaris_game::room::pet::packet::{self, Courted, NestAnswer, NoNest, Retirement, SeedShown};
use polaris_game::room::pet::{
    Courting, GROWN, Gardening, Grooming, LIVES_FOR, Litter, Lodging, Looks, MonsterPlant,
    NestOrder, PetEntry, Seeds, Species, Teaching, Wish, Young,
};
use polaris_game::room::{Client, Departure};
use polaris_game::{
    Arrangement, Command, Direction, Entry, Layout, Licence, Pet, PetId, Position, Rights, Room,
    Settings, Unit, VisitId,
};
use polaris_protocol::Packet;
use polaris_runtime::{Room as _, RoomId, Tick};

use super::building::item;
use super::pets::{pet, standing};
use super::stage::{Pages, arrival, at, line};

/// Somebody who keeps every packet, by its number and in the figures the emulator's are written in.
#[derive(Debug, Clone, Default)]
struct Post(Arc<Mutex<Vec<(u16, String)>>>);

impl Client for Post {
    fn send(&self, packet: &Packet) {
        let mut post = self.0.lock().unwrap();
        post.push((packet.header().get(), hex(packet)));
    }

    fn left(self, _: Departure) {}
}

impl Post {
    fn take(&self) -> Vec<(u16, String)> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }

    /// What came with this number since last asked.
    fn of(&self, header: u16) -> Vec<String> {
        let all = self.take().into_iter();
        all.filter(|(of, _)| *of == header)
            .map(|(_, packet)| packet)
            .collect()
    }
}

fn hex(packet: &Packet) -> String {
    use std::fmt::Write;
    packet.frame().iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    i64::try_from(since.unwrap().as_secs()).unwrap()
}

/// A plant of somebody that is grown and could breed.
fn plant(id: i32, owner: u8) -> Pet {
    let looks = MonsterPlant {
        body: 1,
        hue: 0,
        nose: [1, 2],
        eyes: [3, 4],
        mouth: [5, 6],
        dies_at: now() + LIVES_FOR,
        may_breed: true,
        is_public: false,
        has_died: false,
        stage: GROWN,
    };
    Pet {
        name: looks.name(),
        species: Species {
            number: 16,
            ..Species::default()
        }
        .into(),
        breed: 0,
        colour: String::new(),
        looks: Looks::Plant(looks),
        born: now() - 10_000,
        ..pet(id, owner)
    }
}

fn with(mut pet: Pet, change: impl FnOnce(&mut MonsterPlant)) -> Pet {
    if let Looks::Plant(plant) = &mut pet.looks {
        change(plant);
    }
    pet
}

fn room_of(pets: Vec<Lodging>, things: Vec<FloorItem>) -> (Room<Post>, Pages) {
    let layout = Layout::parse("00000\r\n00000\r\n00000", 0, 1, 2).unwrap();
    let pages = Pages::default();
    let room = Room::new(
        RoomId::new(1),
        layout,
        Settings {
            owner: Owner {
                id: 1,
                name: "user 1".into(),
            },
            ..Settings::default()
        },
        Arrangement::new(things, [], false),
        pages.clone(),
    );
    (room.with_pets(pets), pages)
}

fn enter(room: &mut Room<Post>, user: u8) -> (VisitId, Post) {
    let post = Post::default();
    let mut arrival = arrival(i32::from(user), u64::from(user), &post);
    if user == 1 {
        arrival.rights = Rights::Owner;
    }
    room.apply(Command::Enter(Box::new(arrival)));
    post.take();
    (VisitId::new(u64::from(user)), post)
}

fn ticks(room: &mut Room<Post>, count: u32) {
    for _ in 0..count {
        room.tick(Tick {
            count: 0,
            skipped: 0,
        });
    }
}

fn thing(id: i32, kind: &str, name: &str, position: Position) -> FloorItem {
    let mut item = item(kind, ItemId::new(id), "0");
    name.clone_into(&mut Arc::make_mut(&mut item.definition).name);
    Arc::make_mut(&mut item.definition).allows_walking = true;
    FloorItem {
        item,
        position,
        rotation: Direction::South,
        z: 0.0,
    }
}

fn looks(entries: &[PetEntry]) -> &MonsterPlant {
    match entries {
        [.., PetEntry::Changed(lodging)] => lodging.pet.plant().unwrap(),
        other => panic!("nothing is written down of a plant: {other:?}"),
    }
}

#[test]
fn a_plant_that_dies_is_told_of_once() {
    let dying = with(plant(41, 1), |plant| plant.dies_at = now() - 5);
    let (mut room, pages) = room_of(vec![standing(dying, at(3, 1))], vec![]);
    let (_, post) = enter(&mut room, 1);
    ticks(&mut room, 3);
    assert_eq!(post.of(1907).len(), 1);
    assert_eq!(
        pages.take_feats(),
        ["1 MonsterPlantGardenOfDeath +1 if here"]
    );
    assert!(looks(&pages.take_pets().0).has_died);
}

#[test]
fn only_a_thirsty_plant_takes_water_and_only_of_its_owner() {
    let (mut room, pages) = room_of(vec![standing(plant(41, 1), at(3, 1))], vec![]);
    let (one, post) = enter(&mut room, 1);
    let (two, _) = enter(&mut room, 2);
    let water = |visit| Command::Garden(visit, PetId::new(41), Gardening::Water);
    room.apply(water(one));
    assert_eq!(post.of(3441), [""; 0]);

    let thirsty = with(plant(41, 1), |plant| plant.dies_at = now() + 1_000);
    let (mut room, _) = room_of(vec![standing(thirsty, at(3, 1))], vec![]);
    let (one, post) = enter(&mut room, 1);
    enter(&mut room, 2);
    room.apply(water(two));
    assert_eq!(post.of(3441), [""; 0]);
    room.apply(water(one));
    let given = packet::supplemented(PetId::new(41), 1, 0).unwrap();
    assert_eq!(post.of(3441), [hex(&given)]);
    room.apply(water(one));
    assert_eq!(post.of(3441), [""; 0], "it has had enough");
    pages.take_pets();
}

#[test]
fn a_dead_plant_becomes_compost_or_comes_back() {
    let dead = || with(plant(41, 1), |plant| plant.dies_at = now() - 5);
    let (mut room, pages) = room_of(vec![standing(dead(), at(3, 1))], vec![]);
    let (one, _) = enter(&mut room, 1);
    let potion = thing(9, "default", "mnstr_revival", at(4, 2)).item;
    let mine = Owner {
        id: 1,
        name: "user 1".into(),
    };
    let potion = Box::new(polaris_game::Item {
        owner: mine,
        ..potion
    });
    room.apply(Command::Groom(
        one,
        PetId::new(41),
        Grooming::WithOwn(potion),
    ));
    assert_eq!(pages.take_feats(), ["1 MonsterPlantHealer +1"]);
    let entries = pages.take_all();
    assert!(
        entries
            .iter()
            .any(|entry| *entry == Entry::Discarded(ItemId::new(9)))
    );
    let compost = Command::Garden(one, PetId::new(41), Gardening::Compost);
    room.apply(compost);
    assert_eq!(pages.take_all(), [], "it lives");

    let (mut room, pages) = room_of(vec![standing(dead(), at(3, 1))], vec![]);
    enter(&mut room, 1);
    let compost = Command::Garden(one, PetId::new(41), Gardening::Compost);
    room.apply(compost);
    let entries = pages.take_pets().0;
    assert!(matches!(&entries[..], [PetEntry::Composted(_, l)] if l.position == at(3, 1)));
}

const SEEDS: Seeds = Seeds {
    common: true,
    rare: false,
};

#[test]
fn plants_of_two_breed_once_the_other_says_yes() {
    let open = with(plant(42, 2), |plant| plant.is_public = true);
    let both = || {
        vec![
            standing(plant(41, 1), at(3, 1)),
            standing(open.clone(), at(3, 2)),
        ]
    };
    let (mut room, pages) = room_of(both(), vec![]);
    let (one, mine) = enter(&mut room, 1);
    let (two, theirs) = enter(&mut room, 2);
    let ids = [PetId::new(41), PetId::new(42)];
    let courted = |how| vec![hex(&packet::courted(how).unwrap())];
    room.apply(Command::Court(one, ids, Courting::Ask, SEEDS));
    let asked = Courted::Asked(PetId::new(42), PetId::new(41));
    assert_eq!(theirs.of(1746), courted(asked));
    room.apply(Command::Court(two, ids, Courting::Accept, SEEDS));
    assert_eq!(mine.of(1746), courted(Courted::On));
    assert_eq!(theirs.of(1746), courted(Courted::On));
    let entries = pages.take_pets().0;
    let Some(PetEntry::Sown(seeds)) = entries.last() else {
        panic!("no seeds: {entries:?}");
    };
    let owners: Vec<i32> = seeds.iter().flatten().map(|seed| seed.owner.id).collect();
    assert_eq!(owners, [1, 2]);
    room.apply(Command::Court(one, ids, Courting::Ask, SEEDS));
    assert_eq!(theirs.of(1746), [""; 0], "each breeds once");

    let (mut room, _) = room_of(both(), vec![]);
    let (one, mine) = enter(&mut room, 1);
    let (_, theirs) = enter(&mut room, 2);
    room.apply(Command::Court(one, ids, Courting::Ask, SEEDS));
    theirs.take();
    ticks(&mut room, 121);
    assert_eq!(theirs.of(1746), [""; 0]);
    ticks(&mut room, 2);
    assert_eq!(theirs.of(1746), courted(Courted::Off));
    assert_eq!(mine.of(1746), courted(Courted::Off));
}

fn cat(id: i32, owner: u8) -> Pet {
    Pet {
        species: Species {
            number: 1,
            name: "Cat".to_owned(),
            young: Some(Young {
                species: 28,
                breeds: (0..20).map(|breed| (1 + breed.min(3), breed)).collect(),
            }),
            tricks: vec![Teaching {
                number: 46,
                word: "breed".to_owned(),
                level: 1,
                experience: 0,
                happiness: 0,
                energy: 0,
            }],
            ..Species::default()
        }
        .into(),
        name: format!("cat{id}"),
        ..pet(id, owner)
    }
}

/// Two cats of user 1 in a nest, who has been asked what their young is to be called.
fn nested() -> (Room<Post>, Pages, VisitId, Post) {
    let nest = thing(7, "breeding_nest", "pet_breeding_cat", at(3, 1));
    let cats = vec![
        standing(cat(41, 1), at(2, 1)),
        standing(cat(42, 1), at(4, 1)),
    ];
    let (mut room, pages) = room_of(cats, vec![nest]);
    let (one, post) = enter(&mut room, 1);
    for _ in 0..60 {
        for cat in ["cat41", "cat42"] {
            let words = line(polaris_game::Voice::Talk, &format!("{cat} breed"));
            room.apply(Command::Say(one, Box::new(words)));
            ticks(&mut room, 3);
        }
        if !post.of(634).is_empty() {
            pages.take_all();
            return (room, pages, one, post);
        }
    }
    panic!("they are never in it together");
}

fn wish(name: &str, is_fine: bool) -> NestOrder {
    NestOrder::Name(Wish {
        name: name.to_owned(),
        is_fine,
        parents: [PetId::new(41), PetId::new(42)],
        licence: Licence::default(),
    })
}

#[test]
fn two_in_a_nest_have_a_young_one() {
    let (mut room, pages, one, post) = nested();
    let nest = ItemId::new(7);
    let answered = |answer| [hex(&packet::nest_answered(nest, answer).unwrap())];
    room.apply(Command::Nest(one, nest, wish("!", false)));
    assert_eq!(post.of(1625), answered(NestAnswer::BadName));
    room.apply(Command::Nest(one, nest, wish("Tom", true)));
    assert_eq!(post.of(1625), answered(NestAnswer::Done));
    ticks(&mut room, 3);
    let bred = |pages: &Pages| {
        let entries = pages
            .take_all()
            .into_iter()
            .filter_map(|entry| match entry {
                Entry::Pet(PetEntry::Bred(litter)) => Some(litter),
                _ => None,
            });
        entries.collect::<Vec<Box<Litter>>>()
    };
    assert_eq!(bred(&pages), [], "it takes a while");
    ticks(&mut room, 3);
    let Some(litter) = bred(&pages).pop() else {
        panic!("there is no young one");
    };
    assert_eq!((litter.species, litter.name.as_str()), (28, "Tom"));
    assert_eq!(litter.kind, "pet_breeding_cat");

    let young = Pet {
        name: "Tom".to_owned(),
        ..pet(50, 1)
    };
    post.take();
    room.apply(Command::Born(litter, Some(Box::new(young))));
    let told = post.take();
    let is = |header| told.iter().any(|(of, _)| *of == header);
    assert!(
        is(374) && is(2703),
        "it is there and the nest is not: {told:?}"
    );
}

#[test]
fn whoever_does_not_want_a_young_one_keeps_the_nest() {
    let (mut room, pages, one, post) = nested();
    room.apply(Command::Nest(one, ItemId::new(7), NestOrder::Stop));
    let done = packet::nest_answered(ItemId::new(7), NestAnswer::Done).unwrap();
    assert_eq!(post.of(1625), [hex(&done)]);
    room.apply(Command::Nest(one, ItemId::new(7), wish("Tom", true)));
    let gone = packet::nest_answered(ItemId::new(7), NestAnswer::NoParents).unwrap();
    assert_eq!(post.of(1625), [hex(&gone)]);
    pages.take_all();
}

/// The fields of one line, taken in order.
struct Fields<'a>(std::str::Split<'a, char>);

impl<'a> Fields<'a> {
    fn text(&mut self) -> &'a str {
        self.0.next().expect("another field")
    }

    fn read<T: std::str::FromStr>(&mut self) -> T {
        let field = self.text();
        let read = field.parse();
        read.unwrap_or_else(|_| panic!("a field that cannot be read: {field:?}"))
    }
}

/// What the clock of the emulator was at.
const THEN: i64 = 1_700_000_000;

fn golden_plant(line: &mut Fields<'_>) {
    let (id, name) = (line.read(), line.text());
    let mut plant = MonsterPlant {
        body: line.read(),
        hue: line.read(),
        nose: [line.read(), line.read()],
        eyes: [line.read(), line.read()],
        mouth: [line.read(), line.read()],
        dies_at: line.read(),
        may_breed: line.read(),
        is_public: line.read(),
        has_died: false,
        stage: 0,
    };
    plant.stage = line.read();
    assert_eq!(plant.name(), name);
    let pet = Pet {
        id: PetId::new(id),
        name: name.to_owned(),
        owner: Owner {
            id: 7,
            name: "Zoë".into(),
        },
        born: line.read(),
        experience: line.read(),
        needs: polaris_game::room::pet::Needs {
            happiness: line.read(),
            ..Default::default()
        },
        respect: line.read(),
        looks: Looks::Plant(plant),
        ..self::plant(1, 7)
    };
    assert_eq!(plant.rarity(), line.read::<i32>());
    let number = line.read();
    let unit = Unit::new(
        number,
        Position::new(line.read(), line.read()),
        0.5,
        Direction::from_rotation(line.read()),
    );
    // Whether it is dead goes by the clock on the wall where everybody sees it, which no plant here minds.
    let ours = [
        packet::pets([(&pet, &unit)]),
        packet::information(&pet, THEN, false, false),
        packet::pleased(&pet, number, THEN),
        packet::added(&pet),
        packet::grown(pet.id, number, plant.stage),
    ];
    for ours in ours {
        assert_eq!(hex(&ours.unwrap()), line.text(), "{pet:#?}");
    }
}

/// How far a plant of this age is said to have come, and what it is seen doing.
fn growth(age: i64) -> (i32, String) {
    let young = Pet {
        born: now() - age,
        ..with(plant(41, 1), |plant| plant.stage = 0)
    };
    let (mut room, _) = room_of(vec![standing(young, at(3, 1))], vec![]);
    let (_, post) = enter(&mut room, 1);
    ticks(&mut room, 1);
    let told = post.take();
    let of = |header| told.iter().find(|(of, _)| *of == header);
    let (_, stage) = of(2824).expect("how far it is");
    let stage = i32::from_str_radix(&stage[stage.len() - 8..], 16).unwrap();
    let doing = (1..=7).find(|stage| {
        let word = hex_of(&format!("/grw{stage} "));
        let mut seen = told.iter().filter(|(of, _)| *of == 1640);
        seen.any(|(_, told)| told.contains(&word))
    });
    let doing = doing.map_or_else(|| "-".to_owned(), |stage| format!("grw{stage}"));
    (stage, doing)
}

fn hex_of(text: &str) -> String {
    use std::fmt::Write;
    text.bytes().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

fn golden_parents(line: &mut Fields<'_>) {
    let nest = ItemId::new(line.read());
    let [one, two] = std::array::from_fn(|_| Pet {
        id: PetId::new(line.read()),
        name: line.text().to_owned(),
        experience: line.read(),
        colour: line.text().to_owned(),
        owner: Owner {
            id: 7,
            name: line.text().into(),
        },
        ..pet(1, 7)
    });
    let young = Young {
        species: 28,
        breeds: (0..20)
            .map(|breed| {
                let rarity = match breed {
                    ..=7 => 1,
                    8..=12 => 2,
                    13..=16 => 3,
                    _ => 4,
                };
                (rarity, breed)
            })
            .collect(),
    };
    let ours = packet::breeding(nest, [&one, &two], &young).unwrap();
    assert_eq!(hex(&ours), line.text(), "{} {}", one.level(), two.level());
}

/// Everything else the emulator was asked for, in its order.
fn few() -> Vec<Packet> {
    let seed = || {
        Some(SeedShown {
            item: ItemId::new(901),
            sprite: 4582,
            name: "mnstr_seed_rare".to_owned(),
            owner: Owner {
                id: 7,
                name: "Zoë".into(),
            },
            rarity: 9,
            is_rare: true,
        })
    };
    let (one, nest) = (PetId::new(41), ItemId::new(77));
    let mut all = vec![
        packet::seeds(&[seed(), seed()]),
        packet::seeds(&[seed(), None]),
        packet::seeds(&[None, seed()]),
        packet::supplemented(one, 7, 0),
        packet::supplemented(one, 7, 1),
        packet::courted(Courted::Off),
        packet::courted(Courted::On),
        packet::courted(Courted::Asked(one, PetId::new(42))),
    ];
    let answers = [
        NestAnswer::Done,
        NestAnswer::NoNest,
        NestAnswer::NoParents,
        NestAnswer::BadName,
    ];
    all.extend(answers.map(|answer| packet::nest_answered(nest, answer)));
    let reasons = [
        NoNest::Nowhere,
        NoNest::NoneSuitable,
        NoNest::Full,
        NoNest::InOneAlready,
        NoNest::OutOfReach,
        NoNest::TooTired,
    ];
    all.extend(reasons.map(packet::no_nest));
    let ends = [
        Retirement::Done,
        Retirement::NotOffered,
        Retirement::NotYours,
        Retirement::TooDear,
        Retirement::Failed,
    ];
    all.extend(ends.map(|end| packet::retired(one, end)));
    all.push(packet::retirement_price(None));
    all.push(packet::retirement_price(Some(25)));
    all.push(packet::born(one, 3));
    all.into_iter().map(Result::unwrap).collect()
}

#[test]
#[ignore = "monsters.txt is made, and is still to be put into tests/golden by hand"]
fn plants_and_parents_are_as_the_emulator_has_them() {
    let path = std::env::var("POLARIS_MONSTERS_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/monsters.txt").into()
    });
    let golden = std::fs::read_to_string(path).unwrap();
    let mut few = few().into_iter();
    let mut compared = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let mut line = Fields(line.split('\t'));
        match line.text() {
            "plant" => golden_plant(&mut line),
            "grows" => {
                let (stage, doing) = growth(line.read());
                assert_eq!(stage, line.read::<i32>());
                assert_eq!(doing, line.text());
            }
            "breeds" => golden_parents(&mut line),
            _ => {
                let right = line.0.next_back().unwrap();
                assert_eq!(hex(&few.next().unwrap()), right);
            }
        }
        compared += 1;
    }
    assert!(few.next().is_none());
    assert_eq!(compared, 417);
}
