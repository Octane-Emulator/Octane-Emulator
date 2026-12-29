//! Setting a room, with people in it.

use polaris_game::room::pet::Lodging;
use polaris_game::{Direction, PetId, Position};
use polaris_protocol::PacketReader;
use polaris_server::room::{Access, GroupRank, RoomGroup, RoomRecord, Standing};
use polaris_server::{House, Settings, sample};

use crate::estate::some_rooms;
use crate::memory::Tables;
use crate::world::{Client, World, number};

const ROOM_DATA: u16 = 687;
const SAVED: u16 = 948;
const CHAT: u16 = 1191;
const SETTINGS: u16 = 1498;
const REFUSED: u16 = 1555;
const USER_LEFT: u16 = 2661;
const CHANGED: u16 = 3297;
const THICKNESS: u16 = 3547;
const CHOOSE_CATEGORY: u16 = 3896;
const FORWARD: u16 = 160;
const IN_LINE: u16 = 2208;

/// How somebody sets a room, as far as it differs from one test to the next.
pub(crate) struct Wish {
    pub(crate) room: i32,
    pub(crate) name: &'static str,
    pub(crate) access: i32,
    pub(crate) password: &'static str,
    pub(crate) max_users: i32,
    pub(crate) category: i32,
    pub(crate) tags: &'static [&'static str],
    pub(crate) allows_pets: bool,
}

pub(crate) const WISH: Wish = Wish {
    room: 1,
    name: "A better place",
    access: 0,
    password: "",
    max_users: 40,
    category: 2,
    tags: &["#fun", "trade"],
    allows_pets: true,
};

pub(crate) async fn set(client: &mut Client, wish: Wish) {
    client
        .say(1969, |body| {
            body.write_i32(wish.room);
            body.write_string(wish.name).unwrap();
            body.write_string("to be").unwrap();
            body.write_i32(wish.access);
            body.write_string(wish.password).unwrap();
            body.write_i32(wish.max_users);
            body.write_i32(wish.category);
            body.write_i32(i32::try_from(wish.tags.len()).unwrap());
            for tag in wish.tags {
                body.write_string(tag).unwrap();
            }
            body.write_i32(2);
            for flag in [wish.allows_pets, false, true, true] {
                body.write_bool(flag);
            }
            // The walls and the floor; who may mute, show out and ban; and the chat.
            for number in [-1, 1, 1, 2, 5, 1, 2, 0, 30, 2] {
                body.write_i32(number);
            }
        })
        .await;
}

async fn ask(client: &mut Client, header: u16, room: i32) {
    client.say(header, |body| body.write_i32(room)).await;
}

fn room(world: &World, room: i32) -> RoomRecord {
    world.change(|tables| tables.rooms[&room].clone())
}

/// The number and the name with which the settings of a room begin.
async fn shown(client: &mut Client) -> (i32, String) {
    let body = client.until(SETTINGS).await;
    let mut body = PacketReader::new(&body);
    let room = body.read_i32().unwrap();
    (room, body.read_string().unwrap().into_owned())
}

#[tokio::test]
async fn everybody_in_a_room_hears_how_it_is_set_and_it_is_so() {
    let world = World::with(some_rooms).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    let mut guest = world.log_in(7).await;
    guest.go_to(1).await;
    owner.so_far().await;
    guest.so_far().await;

    set(&mut owner, WISH).await;
    assert_eq!(guest.hear(3).await, [THICKNESS, CHAT, CHANGED]);
    assert_eq!(owner.hear(4).await, [THICKNESS, CHAT, CHANGED, SAVED]);

    // The client asks at once, and must not be told of the room as it was.
    guest
        .say(2230, |body| {
            for number in [1, 0, 0] {
                body.write_i32(number);
            }
        })
        .await;
    let body = guest.until(ROOM_DATA).await;
    let mut body = PacketReader::new(&body);
    let (_entering, _room) = (body.read_bool(), body.read_i32());
    assert_eq!(body.read_string().unwrap(), "A better place");

    let set = room(&world, 1);
    assert_eq!((set.max_users, set.category), (40, 2));
    assert_eq!(set.tags, ["fun", "trade"]);
    // Neither is theirs who are not in the club, nor is there a group to have admins.
    assert_eq!((set.hides_walls, set.wall_thickness), (false, 0));
    assert_eq!((set.moderation.mute, set.moderation.ban), (1, 1));
    ask(&mut owner, 3129, 1).await;
    assert_eq!(shown(&mut owner).await, (1, "A better place".to_owned()));
}

#[tokio::test]
async fn an_owner_need_not_be_there() {
    let world = World::with(some_rooms).await;
    let mut owner = world.log_in(1).await;
    set(&mut owner, WISH).await;
    assert_eq!(owner.hear(1).await, [SAVED]);
    assert_eq!(room(&world, 1).name, "A better place");
}

#[tokio::test]
async fn only_an_owner_sets_a_room_and_whoever_has_rights_sees_how() {
    let world = World::with(|tables| {
        some_rooms(tables);
        let with_rights = Standing {
            has_rights: true,
            ..Standing::default()
        };
        tables.standings.insert((1, 7), with_rights);
        let admin = Standing {
            group: Some(GroupRank::Admin),
            ..Standing::default()
        };
        tables.standings.insert((1, 8), admin);
        tables.rooms.get_mut(&1).unwrap().group = Some(RoomGroup {
            id: 3,
            name: "Group".to_owned(),
            badge: String::new(),
            members_decorate: false,
        });
    })
    .await;
    let mut helper = world.log_in(7).await;
    ask(&mut helper, 3129, 1).await;
    assert_eq!(shown(&mut helper).await.0, 1);
    set(&mut helper, WISH).await;
    assert_eq!(helper.so_far().await, [0; 0]);
    assert_eq!(room(&world, 1).name, "room-1");

    // An admin of its group only while they are there.
    let mut admin = world.log_in(8).await;
    ask(&mut admin, 3129, 1).await;
    assert_eq!(admin.so_far().await, [0; 0]);
    admin.go_to(1).await;
    admin.so_far().await;
    ask(&mut admin, 3129, 1).await;
    assert_eq!(shown(&mut admin).await.0, 1);

    let mut stranger = world.log_in(9).await;
    stranger.go_to(1).await;
    stranger.so_far().await;
    ask(&mut stranger, 3129, 1).await;
    ask(&mut stranger, 3129, 99).await;
    assert_eq!(stranger.so_far().await, [0; 0]);
}

#[tokio::test]
async fn an_owner_is_told_what_is_wrong() {
    let settings = [("hotel.room.tags.staff".to_owned(), "staff;".to_owned())];
    let house = House {
        releases: "TEST".to_owned(),
        ..House::new(&Settings::new(settings.into()))
    };
    let world = World::open(house, some_rooms).await;
    let mut owner = world.log_in(1).await;
    for (wish, expected) in [
        (Wish { name: " ", ..WISH }, (1, 7, "")),
        (Wish { access: 2, ..WISH }, (1, 5, "")),
        (
            Wish {
                tags: &["fun", "xstaff"],
                ..WISH
            },
            (1, 12, "xstaff"),
        ),
    ] {
        set(&mut owner, wish).await;
        let body = owner.until(REFUSED).await;
        let mut body = PacketReader::new(&body);
        let told = (body.read_i32().unwrap(), body.read_i32().unwrap());
        assert_eq!((told.0, told.1), (expected.0, expected.1));
        assert_eq!(body.read_string().unwrap(), expected.2);
    }
    // What their client would not have let them send is not answered.
    let forged = Wish {
        max_users: 201,
        ..WISH
    };
    set(&mut owner, forged).await;
    assert_eq!(owner.so_far().await, [0; 0]);
    assert_eq!(room(&world, 1), sample::room(1));
}

#[tokio::test]
async fn a_room_stays_under_its_category_until_there_is_a_better_one() {
    let world = World::with(some_rooms).await;
    let mut owner = world.log_in(1).await;
    let elsewhere = Wish {
        category: 1,
        ..WISH
    };
    set(&mut owner, elsewhere).await;
    owner.until(SAVED).await;
    assert_eq!(number(&owner.until(CHOOSE_CATEGORY).await), 2);
    let set = room(&world, 1);
    assert_eq!((set.category, set.name.as_str()), (0, "A better place"));
}

#[tokio::test]
async fn the_door_goes_by_what_was_set_last() {
    let world = World::with(some_rooms).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    owner.so_far().await;
    let small = Wish {
        max_users: 1,
        ..WISH
    };
    set(&mut owner, small).await;
    owner.until(SAVED).await;
    let mut guest = world.log_in(7).await;
    guest.ask_for_room(1, "").await;
    guest.until(IN_LINE).await;

    let secret = Wish {
        access: 2,
        password: "secret",
        ..WISH
    };
    set(&mut owner, secret).await;
    owner.until(SAVED).await;
    // More fit in, but there is a password now.
    guest.until(FORWARD).await;
    // The password stays when none is typed.
    set(&mut owner, Wish { access: 2, ..WISH }).await;
    owner.until(SAVED).await;
    let set = room(&world, 1);
    assert_eq!(
        (set.access, set.password.as_str()),
        (Access::Password, "secret")
    );
    let mut other = world.log_in(8).await;
    other.ask_for_room(1, "wrong").await;
    other.until(1600).await;
}

#[tokio::test]
async fn pets_go_back_to_their_owners_from_a_room_that_no_longer_welcomes_them() {
    fn with_pets(tables: &mut Tables) {
        some_rooms(tables);
        for (id, owner) in [(5, 1), (6, 2)] {
            let lodging = Lodging {
                pet: sample::pet(id, owner),
                position: Position::new(u16::try_from(id - 4).unwrap(), 2),
                height: 0.0,
                facing: Direction::North,
            };
            tables.pets.insert(PetId::new(id), (1, lodging));
        }
    }
    let world = World::with(with_pets).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    owner.so_far().await;
    let unwelcoming = Wish {
        allows_pets: false,
        ..WISH
    };
    set(&mut owner, unwelcoming).await;
    owner.until(USER_LEFT).await;
    world.sheltered(6, 0, |_| true).await;
    world.sheltered(5, 1, |_| true).await;
}
