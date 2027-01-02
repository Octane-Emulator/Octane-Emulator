//! Groups: having one made, running it and being in it.

use std::time::Duration;

use octane_protocol::PacketReader;
use octane_server::House;
use octane_server::club::Membership;
use octane_server::furniture::Place;
use octane_server::guild::badge::{Part, PartKind};
use octane_server::guild::painter::PainterCare;
use octane_server::guild::{Guild, GuildCare, Openness, Tie};
use octane_server::profile::Portrait;
use octane_server::purse::{Currency, Purse};
use octane_server::sample;

use crate::memory::Tables;
use crate::people::{grant, now, rooms, with};
use crate::world::{Client, World, number};

const MAY_PROTECT: u16 = 2671;
const CHANGED: u16 = 265;
const LISTED: u16 = 420;
const NOT_JOINED: u16 = 762;
const RIGHTS: u16 = 780;
const NOT_LET_IN: u16 = 818;
const BOUGHT: u16 = 869;
const MEMBERS: u16 = 1200;
const FAILED: u16 = 1404;
const DETAILS_CHANGED: u16 = 1459;
const STATUS: u16 = 1640;
const NEW_THINGS: u16 = 2103;
const INFO: u16 = 1702;
const TO_REMOVE: u16 = 1876;
const ROOMS: u16 = 2159;
const PARTS: u16 = 2238;
const BADGES: u16 = 2402;
const LIST_CHANGED: u16 = 2445;
const FOUNDED: u16 = 2808;
const GONE: u16 = 3129;
const SHOWN: u16 = 3403;
const PORTRAIT: u16 = 3898;
const CREDITS: u16 = 3475;
const MANAGED: u16 = 3965;
const REFUSED: u16 = 3988;

pub(crate) fn house() -> House {
    House {
        guilds: GuildCare {
            price: 10,
            badge_rests: 3600,
            ..GuildCare::default()
        },
        ..World::house()
    }
}

/// What badges can be made of, with users 1, 7 and 8, who have credits and are in the club.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    let part = |kind, id| Part {
        kind,
        id,
        first: format!("part_{id}"),
        second: String::new(),
    };
    tables.guild_parts = vec![
        part(PartKind::Base, 1),
        part(PartKind::Symbol, 2),
        part(PartKind::BaseColour, 3),
        part(PartKind::SymbolColour, 4),
        part(PartKind::BackgroundColour, 5),
    ];
    for user in [1, 7, 8] {
        with(tables, user, |account| {
            account.purse = Purse::new([(Currency::CREDITS, 100)]);
            account.club = Membership {
                until: now() + 1000,
                ..Membership::default()
            };
        });
    }
}

/// The same with group 3 of user 1, for room 1. User 7 is in it.
pub(crate) fn with_guild(tables: &mut Tables) {
    hotel(tables);
    let guild = Guild {
        id: 3,
        name: "Group".to_owned(),
        description: "Ours".to_owned(),
        badge: "b001030".to_owned(),
        colours: (4, 5),
        room: 1,
        owner: 1,
        ..Guild::default()
    };
    tables.rooms.get_mut(&1).unwrap().group = Some(guild.of_room());
    tables.guilds.insert(3, guild);
    tie(tables, 1, Tie::Owner);
    tie(tables, 7, Tie::Member);
}

pub(crate) fn tie(tables: &mut Tables, user: i32, tie: Tie) {
    tables.ties.insert((3, user), (tie, 1000 + i64::from(user)));
    tables.standing(1, user).group = tie.rank();
    if tie.rank().is_some() {
        with(tables, user, |account| account.guilds = vec![3]);
    }
}

pub(crate) async fn ask(client: &mut Client, header: u16, numbers: &[i32]) {
    client
        .say(header, |body| {
            for &number in numbers {
                body.write_i32(number);
            }
        })
        .await;
}

async fn found(client: &mut Client, name: &str, numbers: &[i32]) {
    client
        .say(230, |body| {
            body.write_string(name).unwrap();
            body.write_string("What we do").unwrap();
            for &number in numbers {
                body.write_i32(number);
            }
        })
        .await;
}

pub(crate) async fn enter<const COUNT: usize>(
    world: &World,
    users: [i32; COUNT],
) -> [Client; COUNT] {
    let mut clients = Vec::new();
    for user in users {
        let mut client = world.log_in(user).await;
        client.go_to(1).await;
        clients.push(client);
    }
    for client in &mut clients {
        // The last of all that comes with being in a room.
        client.until(MAY_PROTECT).await;
        client.so_far().await;
    }
    clients.try_into().ok().unwrap()
}

/// What a client is told it is to a group: its number, and whether it runs it.
pub(crate) fn info(body: &[u8]) -> (i32, String, i32, i32) {
    let mut body = PacketReader::new(body);
    let id = body.read_i32().unwrap();
    body.read_bool().unwrap();
    body.read_i32().unwrap();
    let name = body.read_string().unwrap().into_owned();
    body.read_string().unwrap();
    body.read_string().unwrap();
    body.read_i32().unwrap();
    body.read_string().unwrap();
    let is_in = body.read_i32().unwrap();
    (id, name, is_in, body.read_i32().unwrap())
}

#[tokio::test]
async fn somebody_has_a_group_made_for_their_room() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        tables.standing(1, 7).has_rights = true;
    })
    .await;
    let [mut owner, mut other] = enter(&world, [1, 7]).await;
    ask(&mut owner, 813, &[]).await;
    assert_eq!(number(&owner.until(PARTS).await), 1);
    ask(&mut owner, 798, &[]).await;
    let mut body = owner.until(ROOMS).await;
    body.drain(..4);
    assert_eq!(number(&body), 1);

    found(&mut owner, "New", &[1, 4, 5, 3, 1, 3, 0]).await;
    owner.until(CREDITS).await;
    owner.until(BOUGHT).await;
    assert_eq!(owner.until(FOUNDED).await, [0, 0, 0, 1, 0, 0, 0, 1]);
    assert_eq!(info(&owner.until(INFO).await), (1, "New".to_owned(), 1, 1));

    // Whoever had rights has none any more, and is nothing to the group.
    assert_eq!(number(&other.until(RIGHTS).await), 0);
    assert_eq!(info(&other.until(INFO).await), (1, "New".to_owned(), 0, 1));
    // The last thing said with what the owner is doing is that the group is theirs.
    let status = other.until(STATUS).await;
    assert_eq!(status.last(), Some(&2));

    let guild = world.change(|tables| tables.guilds[&1].clone());
    assert_eq!((guild.badge.as_str(), guild.colours), ("b001030", (4, 5)));
}

#[tokio::test]
async fn a_group_is_not_made_of_just_anything() {
    let world = World::open(house(), |tables| {
        with_guild(tables);
        with(tables, 8, |account| account.club = Membership::default());
        with(tables, 7, |account| account.purse = Purse::default());
        let mut room = tables.rooms.get(&1).unwrap().clone();
        (room.id, room.owner_id, room.group) = (4, 7, None);
        tables.rooms.insert(4, room);
    })
    .await;
    let [mut owner, mut poor, mut guest] = enter(&world, [1, 7, 8]).await;
    let badge = [4, 5, 3, 1, 3, 0];
    let of = |room: i32, rest: &[i32]| [&[room], rest].concat();
    let pause = Duration::from_millis(520);

    found(&mut owner, " ", &of(1, &badge)).await;
    assert_eq!(number(&owner.until(REFUSED).await), 1);
    found(&mut guest, "Name", &of(1, &badge)).await;
    assert_eq!(number(&guest.until(REFUSED).await), 2);
    tokio::time::sleep(pause).await;
    found(&mut owner, "Name", &of(1, &badge)).await;
    assert_eq!(number(&owner.until(REFUSED).await), 0);

    // They have no credits, and before that there is no such badge or colour.
    found(&mut poor, "Name", &of(4, &[4, 5, 3, 2, 3, 0])).await;
    poor.until(FAILED).await;
    tokio::time::sleep(pause).await;
    found(&mut poor, "Name", &of(4, &[5, 5, 3, 1, 3, 0])).await;
    assert_eq!(number(&poor.until(REFUSED).await), 1);
    tokio::time::sleep(pause).await;
    found(&mut poor, "Name", &of(99, &badge)).await;
    poor.until(FAILED).await;
    assert_eq!(world.change(|tables| tables.guilds.len()), 1);
}

#[tokio::test]
async fn somebody_joins_a_group_and_leaves_it() {
    let world = World::open(house(), |tables| {
        with_guild(tables);
        let guild = tables.guilds.get_mut(&3).unwrap();
        guild.members_decorate = true;
        let group = guild.of_room();
        tables.rooms.get_mut(&1).unwrap().group = Some(group);
    })
    .await;
    let [mut owner, mut guest] = enter(&world, [1, 8]).await;
    ask(&mut guest, 998, &[3]).await;
    assert_eq!(
        info(&guest.until(INFO).await),
        (3, "Group".to_owned(), 1, 3)
    );
    // Its members may decorate its room.
    assert_eq!(number(&guest.until(RIGHTS).await), 2);
    assert_eq!(owner.until(STATUS).await.last(), Some(&3));

    guest
        .say(593, |body| {
            body.write_i32(3);
            body.write_i32(8);
            body.write_bool(false);
        })
        .await;
    assert_eq!(number(&guest.until(RIGHTS).await), 0);
    assert_eq!(
        info(&guest.until(INFO).await),
        (3, "Group".to_owned(), 0, 2)
    );
    assert!(!world.change(|tables| tables.ties.contains_key(&(3, 8))));
}

#[tokio::test]
async fn whoever_asks_to_join_is_let_in_or_not() {
    let world = World::open(house(), |tables| {
        with_guild(tables);
        tables.guilds.get_mut(&3).unwrap().openness = Openness::Exclusive;
    })
    .await;
    let [mut owner, mut member, mut guest] = enter(&world, [1, 7, 8]).await;
    ask(&mut guest, 998, &[3]).await;
    assert_eq!(info(&guest.until(INFO).await).2, 2);
    assert_eq!(world.change(|t| t.ties[&(3, 8)].0), Tie::Asking);

    // Only whoever runs it lets people in.
    ask(&mut member, 3386, &[3, 8]).await;
    assert_eq!(member.so_far().await, [0; 0]);
    ask(&mut owner, 3386, &[3, 8]).await;
    assert_eq!(owner.until(LIST_CHANGED).await, [0, 0, 0, 3, 0, 0, 0, 0]);
    assert_eq!(info(&guest.until(INFO).await).2, 1);

    tokio::time::sleep(Duration::from_millis(520)).await;
    ask(&mut owner, 3386, &[3, 8]).await;
    assert_eq!(owner.until(NOT_LET_IN).await, [0, 0, 0, 3, 0, 0, 0, 2]);

    world.change(|tables| tie(tables, 5, Tie::Asking));
    ask(&mut owner, 1894, &[3, 5]).await;
    owner.until(MEMBERS).await;
    owner.until(LIST_CHANGED).await;
    assert!(!world.change(|tables| tables.ties.contains_key(&(3, 5))));
}

#[tokio::test]
async fn nobody_joins_a_closed_group_or_one_they_were_put_out_of() {
    let world = World::open(house(), with_guild).await;
    let [mut owner, mut member, mut guest] = enter(&world, [1, 7, 8]).await;
    owner
        .say(593, |body| {
            body.write_i32(3);
            body.write_i32(7);
            body.write_bool(true);
        })
        .await;
    owner.until(LIST_CHANGED).await;
    assert_eq!(info(&member.until(INFO).await).2, 0);
    ask(&mut member, 998, &[3]).await;
    assert_eq!(number(&member.until(NOT_JOINED).await), 2);
    assert_eq!(info(&member.until(INFO).await).2, 0);

    ask(&mut owner, 2864, &[3, 7]).await;
    owner.until(LIST_CHANGED).await;
    world.change(|t| t.guilds.get_mut(&3).unwrap().openness = Openness::Closed);
    ask(&mut guest, 998, &[3]).await;
    assert_eq!(number(&guest.until(NOT_JOINED).await), 2);
    assert_eq!(guest.so_far().await, [0; 0]);
}

#[tokio::test]
async fn a_member_comes_to_run_it_and_no_longer() {
    let world = World::open(house(), with_guild).await;
    let [mut owner, mut member] = enter(&world, [1, 7]).await;
    ask(&mut owner, 2894, &[3, 7]).await;
    let body = owner.until(CHANGED).await;
    assert_eq!(body.get(..8), Some([0, 0, 0, 3, 0, 0, 0, 1].as_slice()));
    assert_eq!(number(&member.until(RIGHTS).await), 3);
    assert_eq!(member.until(STATUS).await.last(), Some(&1));

    ask(&mut member, 1004, &[3]).await;
    member.until(MANAGED).await;
    ask(&mut owner, 722, &[3, 7]).await;
    owner.until(CHANGED).await;
    assert_eq!(info(&member.until(INFO).await).2, 1);
    assert_eq!(number(&member.until(RIGHTS).await), 0);
    tokio::time::sleep(Duration::from_millis(520)).await;
    member.so_far().await;
    ask(&mut member, 1004, &[3]).await;
    assert_eq!(member.so_far().await, [0; 0]);
}

#[tokio::test]
async fn a_group_is_changed_by_its_owner_and_everybody_hears() {
    let world = World::open(house(), |tables| {
        with_guild(tables);
        with(tables, 9, |account| grant(account, "acc_guild_admin"));
    })
    .await;
    let [mut owner, mut member, mut guest] = enter(&world, [1, 7, 8]).await;
    let rename = |name: &'static str| {
        move |body: &mut octane_protocol::PacketWriter| {
            body.write_i32(3);
            body.write_string(name).unwrap();
            body.write_string("Ours").unwrap();
        }
    };
    guest.say(3137, rename("Mine")).await;
    assert_eq!(guest.so_far().await, [0; 0]);
    owner.say(3137, rename("Better")).await;
    assert_eq!(info(&member.until(INFO).await).1, "Better");
    member.until(DETAILS_CHANGED).await;
    guest.until(DETAILS_CHANGED).await;

    // A badge stays as it is for a while.
    ask(&mut owner, 1991, &[3, 6, 1, 3, 0, 2, 3, 4]).await;
    guest.until(DETAILS_CHANGED).await;
    tokio::time::sleep(Duration::from_millis(520)).await;
    ask(&mut owner, 1991, &[3, 3, 1, 3, 8]).await;
    owner.so_far().await;
    let badge = world.change(|tables| tables.guilds[&3].badge.clone());
    assert_eq!(badge, "b001030s002034");

    member.so_far().await;
    guest.so_far().await;
    owner
        .say(3435, |body| {
            for number in [3, 2, 0] {
                body.write_i32(number);
            }
            body.write_bool(true);
            body.write_bool(true);
        })
        .await;
    assert_eq!(number(&member.until(RIGHTS).await), 2);
    guest.until(DETAILS_CHANGED).await;
    let guild = world.change(|tables| tables.guilds[&3].clone());
    assert_eq!(guild.openness, Openness::Closed);
    assert!(guild.members_decorate && guild.has_forum && guild.members_invite);
}

#[tokio::test]
async fn somebody_shows_a_group_with_their_name() {
    let world = World::open(house(), |tables| {
        with_guild(tables);
        tables.portraits.push(Portrait {
            id: 7,
            ..Portrait::default()
        });
    })
    .await;
    let [mut member, mut other] = enter(&world, [7, 1]).await;
    ask(&mut member, 3549, &[3]).await;
    assert_eq!(number(&other.until(BADGES).await), 1);
    let shown = other.until(SHOWN).await;
    assert_eq!(shown.get(4..12), Some([0, 0, 0, 3, 0, 0, 0, 0].as_slice()));

    // Whoever comes in later hears of it as well.
    let mut guest = world.log_in(8).await;
    guest.go_to(1).await;
    assert_eq!(number(&guest.until(BADGES).await), 1);

    // They see themselves with it at once.
    assert_eq!(number(&member.until(PORTRAIT).await), 7);
    ask(&mut member, 367, &[]).await;
    assert_eq!(number(&member.until(LISTED).await), 1);
    ask(&mut member, 1820, &[3]).await;
    let shown = other.until(SHOWN).await;
    assert_eq!(shown.get(4..12), Some([0, 0, 0, 0, 0, 0, 0, 3].as_slice()));
    assert_eq!(number(&member.until(PORTRAIT).await), 7);
    world.keeps(|tables| tables.worn[&7], 0).await;
}

#[tokio::test]
async fn a_group_that_is_deleted_is_nobodys_any_more() {
    let world = World::open(house(), |tables| {
        with_guild(tables);
        tie(tables, 7, Tie::Admin);
        let shown = tables.guilds[&3].shown();
        with(tables, 7, |account| account.favourite_group = Some(shown));
    })
    .await;
    let [mut owner, mut admin] = enter(&world, [1, 7]).await;
    ask(&mut admin, 1134, &[3]).await;
    assert_eq!(admin.so_far().await, [0; 0]);
    ask(&mut owner, 1134, &[3]).await;
    assert_eq!(number(&admin.until(RIGHTS).await), 0);
    admin.until(GONE).await;
    owner.until(SHOWN).await;
    ask(&mut admin, 367, &[]).await;
    assert_eq!(number(&admin.until(LISTED).await), 0);
}

/// Users 7 and 1 have a piece of furniture each in room 1: numbers 10 and 11.
fn furnished(tables: &mut Tables) {
    tables.catalogue = vec![sample::article(4)];
    for (id, owner) in [(10, 7), (11, 1)] {
        let mut item = sample::stored(id, owner);
        item.article = 4;
        item.place = Place {
            room: 1,
            x: 2,
            y: 2,
            ..item.place
        };
        tables.furniture.insert(id, item);
    }
}

#[tokio::test]
async fn whoever_is_put_out_has_their_furniture_back_from_a_room_nobody_is_in() {
    let world = World::open(house(), |tables| {
        with_guild(tables);
        furnished(tables);
    })
    .await;
    let mut owner = world.log_in(1).await;
    let mut member = world.log_in(7).await;
    owner
        .say(593, |body| {
            body.write_i32(3);
            body.write_i32(7);
            body.write_bool(false);
        })
        .await;
    owner.until(LIST_CHANGED).await;
    member.until(NEW_THINGS).await;
    let room_of = |id| move |tables: &Tables| tables.furniture[&id].place.room;
    world.keeps(room_of(10), 0).await;
    world.keeps(room_of(11), 1).await;

    // The room works as before for whoever comes next.
    owner.go_to(1).await;
    owner.until(MAY_PROTECT).await;
}

#[tokio::test]
async fn whoever_loses_their_rights_to_a_new_group_has_their_furniture_back() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        furnished(tables);
        tables.standing(1, 7).has_rights = true;
    })
    .await;
    let mut owner = world.log_in(1).await;
    let mut other = world.log_in(7).await;
    found(&mut owner, "New", &[1, 4, 5, 3, 1, 3, 0]).await;
    owner.until(FOUNDED).await;
    other.until(NEW_THINGS).await;
    let room_of = |id| move |tables: &Tables| tables.furniture[&id].place.room;
    world.keeps(room_of(10), 0).await;
    world.keeps(room_of(11), 1).await;
}

/// How many of those on a level of the group somebody is shown, and on which level.
async fn list(client: &mut Client, level: i32) -> (i32, i32) {
    client
        .say(312, |body| {
            body.write_i32(3);
            body.write_i32(0);
            body.write_string("").unwrap();
            body.write_i32(level);
        })
        .await;
    let body = client.until(MEMBERS).await;
    let mut body = PacketReader::new(&body);
    body.read_i32().unwrap();
    body.read_string().unwrap();
    body.read_i32().unwrap();
    body.read_string().unwrap();
    let count = body.read_i32().unwrap();
    for _ in 0..body.read_i32().unwrap() {
        body.read_i32().unwrap();
        body.read_i32().unwrap();
        for _ in 0..3 {
            body.read_string().unwrap();
        }
    }
    body.read_bool().unwrap();
    body.read_i32().unwrap();
    body.read_i32().unwrap();
    (count, body.read_i32().unwrap())
}

#[tokio::test]
async fn those_in_a_group_are_listed_and_counted() {
    let world = World::open(house(), |tables| {
        with_guild(tables);
        tie(tables, 5, Tie::Asking);
    })
    .await;
    let [mut owner, mut guest] = enter(&world, [1, 8]).await;
    assert_eq!(list(&mut owner, 2).await, (1, 2));
    // Others see who is in it instead.
    assert_eq!(list(&mut guest, 2).await, (2, 0));
    ask(&mut owner, 3593, &[3, 7]).await;
    assert_eq!(owner.until(TO_REMOVE).await, [0, 0, 0, 7, 0, 0, 0, 0]);
}

#[tokio::test]
async fn badges_are_drawn_for_websites() {
    let place = std::env::temp_dir().join(format!("octane-painter-{}", std::process::id()));
    let (parts, folder) = (place.join("parts"), place.join("badges"));
    std::fs::create_dir_all(&parts).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    for name in ["part_1", "part_2"] {
        let file = std::fs::File::create(parts.join(format!("badgepart_{name}.png"))).unwrap();
        let mut picture = png::Encoder::new(file, 2, 1);
        picture.set_color(png::ColorType::Rgba);
        let mut picture = picture.write_header().unwrap();
        picture.write_image_data(&[255; 8]).unwrap();
    }
    let mut house = house();
    house.camera.painter = PainterCare {
        is_on: true,
        parts: parts.to_str().unwrap().to_owned(),
        folder: folder.to_str().unwrap().to_owned(),
        ..PainterCare::default()
    };
    // Another badge that some group has cannot be drawn.
    let world = World::open(house, |tables| {
        with_guild(tables);
        let other = Guild {
            id: 9,
            badge: "../../x".to_owned(),
            ..tables.guilds[&3].clone()
        };
        tables.guilds.insert(9, other);
        let old = Guild {
            id: 10,
            badge: "b01034s02030".to_owned(),
            ..tables.guilds[&3].clone()
        };
        tables.guilds.insert(10, old);
    })
    .await;
    let drawn = |name: &str| folder.join(format!("{name}.png"));
    let appears = async |name: &str| {
        for _ in 0..500 {
            if drawn(name).is_file() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("{name} is not drawn");
    };
    appears("b001030").await;
    // One from long ago is as well, under its own name.
    appears("b01034s02030").await;

    let [mut one] = enter(&world, [1]).await;
    ask(&mut one, 1991, &[3, 6, 1, 3, 4, 2, 3, 0]).await;
    appears("b001034s002030").await;
    let file = std::io::BufReader::new(std::fs::File::open(drawn("b001034s002030")).unwrap());
    let picture = png::Decoder::new(file).read_info().unwrap();
    assert_eq!((picture.info().width, picture.info().height), (39, 39));
    let files = std::fs::read_dir(&folder).unwrap().count();
    assert_eq!(files, 3, "nothing else is left there");
    std::fs::remove_dir_all(&place).unwrap();
}
