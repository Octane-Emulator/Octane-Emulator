//! Having pets, and what becomes of them.

use std::time::Duration;

use octane_game::PetId;
use octane_game::room::pet::{Species, Teaching};
use octane_protocol::PacketReader;
use octane_server::chat::Word;
use octane_server::{House, sample};

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const USERS: u16 = 374;
const GROWN_UP: u16 = 859;
const TRICKS: u16 = 1164;
const ADDED: u16 = 2101;
const USER_LEFT: u16 = 2661;
const SCRATCHED: u16 = 2788;
const INFORMATION: u16 = 2901;
const REFUSED: u16 = 2913;
const OUT_OF_DATE: u16 = 3151;
const REMOVED: u16 = 3253;
const PETS: u16 = 3522;
const ALERT: u16 = 3801;
const TOO_YOUNG: u16 = 9470;
const RENAMED: u16 = 10301;
const WHEREABOUTS: u16 = 10307;

/// The usual rooms, and pets 5 and 6 of user 1, of which 6 is in their room 1.
fn two_pets(tables: &mut Tables) {
    rooms(tables);
    tables.shelter(sample::pet(5, 1), 0, 0, 0);
    tables.shelter(sample::pet(6, 1), 1, 1, 1);
}

/// The same, and user 1 holds these permissions.
fn two_pets_and(permissions: &'static [&'static str]) -> impl FnOnce(&mut Tables) {
    move |tables| {
        two_pets(tables);
        with(tables, 1, |account| {
            for permission in permissions {
                grant(account, permission);
            }
        });
    }
}

/// A hotel in which this holds for pets.
fn strict(change: impl FnOnce(&mut House)) -> House {
    let mut house = careful();
    change(&mut house);
    house
}

/// A kind of animal, the one there is by default, that can sit for so much experience.
fn sitting(word: &str, experience: i32) -> Species {
    Species {
        tricks: vec![Teaching {
            number: 1,
            word: word.to_owned(),
            level: 1,
            experience,
            happiness: 0,
            energy: 0,
        }],
        ..Species::default()
    }
}

async fn ask(client: &mut Client, header: u16, numbers: &[i32]) {
    client
        .say(header, |body| {
            for &number in numbers {
                body.write_i32(number);
            }
        })
        .await;
}

async fn put_down(client: &mut Client, pet: i32, x: i32, y: i32) {
    ask(client, 2647, &[pet, x, y]).await;
}

async fn pick_up(client: &mut Client, pet: i32) {
    ask(client, 1581, &[pet]).await;
}

/// Renames a pet, once the last time is long enough ago, and gives back what came of it.
async fn rename(client: &mut Client, pet: i32, name: &str) -> i32 {
    tokio::time::sleep(Duration::from_millis(1010)).await;
    client
        .say(10300, |body| {
            body.write_i32(pet);
            body.write_string(name).unwrap();
        })
        .await;
    let told = client.until(RENAMED).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_i32().unwrap(), pet);
    body.read_i32().unwrap()
}

/// How many pets somebody has, and the number of the first, as their client is told.
async fn inventory(client: &mut Client) -> (i32, Option<i32>) {
    ask(client, 3095, &[]).await;
    listed(&client.until(PETS).await)
}

/// Tells a pet something until it does it, for no pet always does, and has grown up.
async fn has_grown(client: &mut Client, line: &str) {
    for _ in 0..10 {
        talk(client, line).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        let grown = client.so_far().await;
        if grown.contains(&GROWN_UP) {
            return;
        }
    }
    panic!("no pet does as it is told: {line}");
}

fn listed(told: &[u8]) -> (i32, Option<i32>) {
    let mut body = PacketReader::new(told);
    // In how many parts, and which this is.
    body.read_bytes(8).unwrap();
    (body.read_i32().unwrap(), body.read_i32().ok())
}

#[tokio::test]
async fn people_have_the_pets_that_are_theirs_and_in_no_room() {
    let world = World::with(two_pets).await;
    assert_eq!(inventory(&mut world.log_in(1).await).await, (1, Some(5)));
    assert_eq!(inventory(&mut world.log_in(2).await).await, (0, None));
}

#[tokio::test]
async fn a_pet_goes_into_a_room_and_comes_back() {
    let world = World::with(two_pets).await;
    let [mut one, mut two] = together(&world).await;

    put_down(&mut one, 5, 2, 2).await;
    let told = two.until(USERS).await;
    let mut body = PacketReader::new(&told);
    let told = (body.read_i32().unwrap(), body.read_i32().unwrap());
    assert_eq!(told, (1, 5), "everybody sees it");
    assert_eq!(number(&one.until(REMOVED).await), 5);
    let lodging = world.sheltered(5, 1, |_| true).await;
    assert_eq!((lodging.position.x, lodging.position.y), (2, 2));
    assert_eq!(inventory(&mut one).await, (0, None));

    // It is theirs no longer to put down, nor is it anybody's to pick up.
    put_down(&mut one, 5, 1, 2).await;
    assert!(!one.so_far().await.contains(&USERS));
    pick_up(&mut two, 5).await;
    assert!(!two.so_far().await.contains(&USER_LEFT));

    pick_up(&mut one, 5).await;
    two.until(USER_LEFT).await;
    assert_eq!(number(&one.until(ADDED).await), 5);
    world.sheltered(5, 0, |_| true).await;
    assert_eq!(inventory(&mut one).await, (1, Some(5)));
}

#[tokio::test]
async fn a_pet_that_cannot_go_there_stays_with_its_owner() {
    let world = World::with(two_pets).await;
    let mut one = world.log_in(1).await;
    // There is no room to put it in.
    put_down(&mut one, 5, 2, 2).await;
    one.go_to(1).await;

    put_down(&mut one, 5, 1, 1).await;
    assert_eq!(number(&one.until(REFUSED).await), 4, "there is one already");
    assert_eq!(inventory(&mut one).await, (1, Some(5)));
    // Without a square of its own it goes where there is space.
    put_down(&mut one, 5, 0, 0).await;
    one.until(REMOVED).await;
    let lodging = world.sheltered(5, 1, |_| true).await;
    assert_ne!((lodging.position.x, lodging.position.y), (0, 0));
}

#[tokio::test]
async fn a_room_welcomes_the_pets_of_others_or_does_not() {
    let world = World::open(strict(|house| house.pets.per_room = 2), |tables| {
        two_pets(tables);
        tables.rooms.get_mut(&2).unwrap().allows_pets = true;
        for (pet, owner) in [(7, 2), (8, 2), (9, 2), (10, 3), (11, 3), (12, 3)] {
            tables.shelter(sample::pet(pet, owner), 0, 0, 0);
        }
        with(tables, 3, |account| {
            grant(account, "acc_anyroomowner");
            grant(account, "acc_unlimited_pets");
        });
    })
    .await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    put_down(&mut two, 7, 0, 0).await;
    assert_eq!(number(&two.until(REFUSED).await), 1, "not in this room");

    two.go_to(2).await;
    for pet in [7, 8] {
        put_down(&mut two, pet, 0, 0).await;
        assert_eq!(number(&two.until(REMOVED).await), pet);
    }
    put_down(&mut two, 9, 0, 0).await;
    assert_eq!(number(&two.until(REFUSED).await), 2, "there are enough");

    // Some may, wherever they are and however many there are.
    let mut three = world.log_in(3).await;
    three.go_to(1).await;
    for pet in [10, 11] {
        put_down(&mut three, pet, 0, 0).await;
        assert_eq!(number(&three.until(REMOVED).await), pet);
    }
}

#[tokio::test]
async fn a_pet_goes_back_to_its_owner_whoever_picks_it_up() {
    let world = World::with(|tables| {
        two_pets(tables);
        with(tables, 2, |account| grant(account, "acc_anyroomowner"));
    })
    .await;
    let [mut one, mut two] = together(&world).await;

    pick_up(&mut two, 6).await;
    assert_eq!(number(&one.until(ADDED).await), 6);
    assert_eq!(inventory(&mut one).await.0, 2);
    assert!(!two.so_far().await.contains(&ADDED));
}

#[tokio::test]
async fn nobody_takes_back_more_pets_than_they_may_keep() {
    let limited = || strict(|house| house.pets.per_person = 1);
    let world = World::open(limited(), two_pets).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    pick_up(&mut one, 6).await;
    assert_eq!(
        text(&mut one, ALERT).await,
        "You've reached the maximum amount of pets in your inventory! The Limit is 1!"
    );
    put_down(&mut one, 5, 2, 2).await;
    one.until(REMOVED).await;
    pick_up(&mut one, 6).await;
    one.until(ADDED).await;

    let world = World::open(limited(), two_pets_and(&["acc_unlimited_pets"])).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    pick_up(&mut one, 6).await;
    one.until(ADDED).await;
}

#[tokio::test]
async fn pets_taken_back_at_once_count_from_the_first() {
    let world = World::open(strict(|house| house.pets.per_person = 2), |tables| {
        two_pets(tables);
        for pet in 7..16 {
            tables.shelter(sample::pet(pet, 1), 1, 2, 1);
        }
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    one.say_of_each(1581, 6..16).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let told = one.so_far().await;
    assert_eq!(inventory(&mut one).await.0, 2);
    assert_eq!(told.iter().filter(|&&told| told == ALERT).count(), 9);
}

#[tokio::test]
async fn a_pet_is_moved_and_stays_there() {
    let world = World::with(two_pets).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    ask(&mut one, 3449, &[6, 2, 2, 4]).await;
    world
        .sheltered(6, 1, |lodging| {
            (lodging.position.x, lodging.position.y) == (2, 2)
        })
        .await;
}

#[tokio::test]
async fn people_scratch_as_many_pets_as_they_may_in_a_day() {
    let world = World::with(|tables| {
        two_pets(tables);
        with(tables, 2, |account| account.respect.for_pets = 1);
    })
    .await;
    let [_one, mut two] = together(&world).await;
    ask(&mut two, 3202, &[6]).await;
    let told = two.until(SCRATCHED).await;
    assert_eq!(number(&told), 1);
    assert_eq!(world.book(3).await[2..], ["2 has 0 respects for pets"]);
    world
        .sheltered(6, 1, |lodging| lodging.pet.respect == 1)
        .await;

    ask(&mut two, 3202, &[6]).await;
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert!(!two.so_far().await.contains(&SCRATCHED));
}

#[tokio::test]
async fn newcomers_scratch_no_pets() {
    let world = World::open(
        strict(|house| house.pets.days_until_trusted = 3),
        |tables| {
            two_pets(tables);
            for (user, days) in [(1, 3), (2, 2)] {
                with(tables, user, |account| {
                    account.respect.for_pets = 1;
                    account.joined = now() - days * 86_400;
                });
            }
        },
    )
    .await;
    let [mut one, mut two] = together(&world).await;
    ask(&mut two, 3202, &[6]).await;
    let told = two.until(TOO_YOUNG).await;
    let mut body = PacketReader::new(&told);
    assert_eq!((body.read_i32().unwrap(), body.read_i32().unwrap()), (3, 2));
    ask(&mut one, 3202, &[6]).await;
    one.until(SCRATCHED).await;
}

#[tokio::test]
async fn a_pet_is_called_something_else_wherever_it_is() {
    let world = World::open(careful(), |tables| {
        two_pets(tables);
        tables.words.push(Word {
            text: "darn".to_owned(),
            replacement: "bobba".to_owned(),
            ..Word::default()
        });
        with(tables, 1, |account| grant(account, "acc_chat_no_filter"));
    })
    .await;
    let mut one = world.log_in(1).await;
    assert_eq!(rename(&mut one, 5, " Fido ").await, 0);
    assert_eq!(rename(&mut one, 6, "Bella").await, 5, "it is not with them");
    world
        .sheltered(5, 0, |lodging| lodging.pet.name == "Fido")
        .await;

    one.go_to(1).await;
    for (name, fault) in [
        ("ab", 1),
        ("abcdefghijklmnop", 2),
        ("a b c", 3),
        ("Darned", 4),
    ] {
        assert_eq!(rename(&mut one, 6, name).await, fault, "{name:?}");
    }
    assert_eq!(rename(&mut one, 6, "Bella").await, 0);
    world
        .sheltered(6, 1, |lodging| lodging.pet.name == "Bella")
        .await;
    assert_eq!(rename(&mut one, 5, "Rex").await, 0, "still with them");

    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    assert_eq!(rename(&mut two, 6, "Mine").await, 5);
}

#[tokio::test]
async fn a_pet_is_let_go_for_good() {
    let world = World::with(two_pets).await;
    let mut one = world.log_in(1).await;
    // The one that is in a room is not here to be let go.
    ask(&mut one, 10030, &[6]).await;
    tokio::time::sleep(Duration::from_millis(510)).await;
    assert!(!one.so_far().await.contains(&OUT_OF_DATE));
    ask(&mut one, 10030, &[5]).await;
    one.until(OUT_OF_DATE).await;
    assert_eq!(listed(&one.until(PETS).await), (0, None));
    let (store, _) = tokio::join!(world.close(), one.farewell());
    let left: Vec<PetId> = store.tables.lock().unwrap().pets.keys().copied().collect();
    assert_eq!(left, [PetId::new(6)]);
}

#[tokio::test]
async fn people_find_their_pets() {
    let world = World::with(two_pets).await;
    let mut one = world.log_in(1).await;
    ask(&mut one, 10306, &[]).await;
    let told = one.until(WHEREABOUTS).await;
    let mut body = PacketReader::new(&told);
    assert_eq!((body.read_i32().unwrap(), body.read_i32().unwrap()), (1, 6));

    let mut two = world.log_in(2).await;
    world.change(|tables| tables.is_down = true);
    ask(&mut two, 10306, &[]).await;
    assert_eq!(number(&two.until(WHEREABOUTS).await), 0, "nobody knows");
    world.change(|tables| tables.is_down = false);
}

#[tokio::test]
async fn a_pet_does_what_it_is_told_in_anybodys_words() {
    let world = World::open(
        strict(|house| {
            house.pets.temper.obeys = 100;
            house.pets.temper.pause = 0;
        }),
        |tables| {
            two_pets(tables);
            tables.shelter(sample::pet(7, 1), 1, 2, 2);
            // Their first trick makes them grow up.
            tables.species.push(sitting("sit", 100));
        },
    )
    .await;
    let mut one = world.log_in(1).await;
    one.say(10324, |body| body.write_string("1=seduto").unwrap())
        .await;
    one.go_to(1).await;
    ask(&mut one, 2934, &[6]).await;
    assert_eq!(number(&one.until(INFORMATION).await), 6);
    ask(&mut one, 2161, &[6]).await;
    assert_eq!(number(&one.until(TRICKS).await), 6);

    has_grown(&mut one, "pet6 seduto").await;
    // They may think again, wherever they are.
    tokio::time::sleep(Duration::from_millis(510)).await;
    one.say(10324, |body| body.write_string("1=giu").unwrap())
        .await;
    has_grown(&mut one, "pet7 giu").await;
}

#[tokio::test]
async fn what_the_hotel_learns_of_animals_every_pet_can_do() {
    let world = World::with(two_pets_and(&["cmd_update_pet_data"])).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    world.change(|tables| tables.species.push(sitting("sit", 5)));
    talk(&mut one, ":update_petdata").await;
    told(&mut one, "Petdata have been refreshed!").await;

    put_down(&mut one, 5, 2, 2).await;
    one.until(REMOVED).await;
    // The one that was there, and the one that they had with them.
    for pet in [6, 5] {
        ask(&mut one, 2161, &[pet]).await;
        let tricks = one.until(TRICKS).await;
        let mut body = PacketReader::new(&tricks);
        assert_eq!(
            (body.read_i32().unwrap(), body.read_i32().unwrap()),
            (pet, 1)
        );
    }
}

#[tokio::test]
async fn somebody_hears_no_more_of_pets() {
    let world = World::with(two_pets).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, ":mutepets").await;
    told(&mut one, "You're now ignoring pets.").await;
    talk(&mut one, ":ignore_pets").await;
    told(&mut one, "You're no longer ignoring pets.").await;
    let book = world.book(3).await;
    assert_eq!(book[1..], ["1 ignores pets: true", "1 ignores pets: false"]);
}

#[tokio::test]
async fn all_there_is_to_know_about_a_pet_is_told() {
    let world = World::with(two_pets_and(&["cmd_pet_info"])).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, ":petinfo").await;
    told(&mut one, "\"Please provide a petname!\"").await;
    talk(&mut one, ":petinfo nobody").await;
    assert!(!one.so_far().await.contains(&ALERT));
    talk(&mut one, ":petinfo PET6").await;
    let info = text(&mut one, ALERT).await;
    assert!(
        info.starts_with("<b>Pet Info</b>: pet6\r\nID: 6\rName: pet6\r"),
        "{info:?}"
    );
}

#[tokio::test]
async fn pets_are_done_away_with_once_somebody_means_it() {
    let world = World::with(|tables| {
        two_pets_and(&["cmd_empty_pets", "acc_empty_others"])(tables);
        tables.shelter(sample::pet(7, 2), 0, 0, 0);
        with(tables, 2, |account| account.rank.level = 0);
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, ":emptypets").await;
    told(
        &mut one,
        "This will remove all pets from your inventory. Type :emptypets Yes to continue!",
    )
    .await;
    talk(&mut one, ":emptypets Yes nobody").await;
    told(&mut one, "Target Habbo does not exist or is not online.").await;

    talk(&mut one, ":emptypets Yes").await;
    one.until(OUT_OF_DATE).await;
    assert_eq!(listed(&one.until(PETS).await), (0, None));
    told(&mut one, "Pets inventory cleared!").await;
    assert_eq!(inventory(&mut two).await.0, 1, "theirs are another matter");
    let (store, ..) = tokio::join!(world.close(), one.farewell(), two.farewell());
    let left: Vec<PetId> = store.tables.lock().unwrap().pets.keys().copied().collect();
    assert_eq!(left, [PetId::new(6), PetId::new(7)]);
}

#[tokio::test]
async fn pets_nobody_could_look_up_are_looked_up_again() {
    let world = World::with(|tables| {
        two_pets(tables);
        tables.refuses_inventories = true;
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    // It is not known what is theirs, so nothing of it can be put anywhere.
    put_down(&mut one, 5, 2, 2).await;
    assert!(!one.so_far().await.contains(&USERS));
    world.change(|tables| tables.refuses_inventories = false);
    assert_eq!(inventory(&mut one).await, (1, Some(5)));
}
