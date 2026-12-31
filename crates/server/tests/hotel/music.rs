//! Songs, discs and the jukebox of a room.

use std::sync::Arc;

use octane_game::ItemId;
use octane_game::furniture::Kind;
use octane_protocol::PacketReader;
use octane_server::furniture::Category;
use octane_server::music::{Pause, Song};
use octane_server::sample;

use crate::memory::Tables;
use crate::world::{BETWEEN_QUESTIONS, Client, World, number};

const DISCS: u16 = 34;
const PLAYS: u16 = 469;
const INVENTORY: u16 = 994;
const CODE: u16 = 1381;
const NEW_THINGS: u16 = 2103;
const GONE: u16 = 159;
const OWN_DISCS: u16 = 2602;
const SONGS: u16 = 3365;

fn song(id: i32) -> Song {
    Song {
        id,
        code: format!("code{id}"),
        name: format!("Song {id}"),
        author: "Ada".to_owned(),
        notes: "1:2,3".to_owned(),
        lasts: 100 * id,
    }
}

/// Room 1 of user 1 has a jukebox 5 with disc 10 in it. They have discs 11 and 12 with them, of which the last has a
/// song on it that nobody knows.
fn hall(tables: &mut Tables) {
    let mut room = sample::room(1);
    room.owner_id = 1;
    tables.rooms.insert(1, room);
    let mut jukebox = sample::article(1);
    Arc::make_mut(&mut jukebox.definition).kind = Kind::named("jukebox");
    let mut disc = sample::article(2);
    Arc::make_mut(&mut disc.definition).kind = Kind::named("musicdisc");
    disc.category = Category::Song;
    tables.catalogue = vec![jukebox, disc];
    tables.songs = vec![song(1), song(2)];
    for (id, article, room, song) in [(5, 1, 1, 0), (10, 2, -1, 1), (11, 2, 0, 2), (12, 2, 0, 3)] {
        let mut item = sample::stored(id, 1);
        item.article = article;
        (item.place.room, item.place.x, item.place.y) = (room, 2, 1);
        if song > 0 {
            item.state = format!("Ada\n1\n2\n2026\n9\nName\n{song}");
        }
        tables.furniture.insert(id, item);
    }
    tables.discs = vec![(ItemId::new(5), ItemId::new(10))];
}

/// Somebody in room 1, once the hotel has read what they have.
async fn at_home(world: &World) -> Client {
    let mut one = world.log_in(1).await;
    one.say(3150, |_| {}).await;
    one.until(INVENTORY).await;
    one.go_to(1).await;
    one
}

/// Pairs of a disc and the song on it.
fn pairs(body: &mut PacketReader<'_>) -> Vec<(i32, i32)> {
    let count = body.read_i32().unwrap();
    let pair = |_| (body.read_i32().unwrap(), body.read_i32().unwrap());
    let mut pairs: Vec<_> = (0..count).map(pair).collect();
    pairs.sort_unstable();
    pairs
}

async fn told_discs(client: &mut Client) -> (i32, Vec<(i32, i32)>) {
    let body = client.until(DISCS).await;
    let mut body = PacketReader::new(&body);
    (body.read_i32().unwrap(), pairs(&mut body))
}

async fn own_discs(client: &mut Client) -> Vec<(i32, i32)> {
    let body = client.until(OWN_DISCS).await;
    pairs(&mut PacketReader::new(&body))
}

#[tokio::test]
async fn a_disc_goes_into_the_jukebox_and_comes_back() {
    let world = World::with(hall).await;
    let mut one = at_home(&world).await;
    one.say(1435, |_| {}).await;
    assert_eq!(told_discs(&mut one).await, (100, vec![(10, 1)]));
    one.say(2304, |_| {}).await;
    assert_eq!(own_discs(&mut one).await, [(11, 2), (12, 3)]);

    for disc in [12, 11] {
        one.say(753, |body| {
            body.write_i32(disc);
            body.write_i32(0);
        })
        .await;
    }
    assert_eq!(told_discs(&mut one).await, (300, vec![(10, 1), (11, 2)]));
    let body = one.until(GONE).await;
    assert_eq!(number(&body), 11);
    assert_eq!(own_discs(&mut one).await, [(12, 3)]);
    let place = |tables: &Tables| (tables.furniture[&11].place.room, tables.discs.len());
    world.keeps(place, (-1, 2)).await;

    one.say(3050, |body| body.write_i32(1)).await;
    assert_eq!(told_discs(&mut one).await, (100, vec![(10, 1)]));
    one.until(NEW_THINGS).await;
    assert_eq!(own_discs(&mut one).await, [(11, 2), (12, 3)]);
    world.keeps(place, (0, 1)).await;
}

#[tokio::test]
async fn a_jukebox_plays_and_stops() {
    let world = World::with(hall).await;
    let mut one = at_home(&world).await;
    let first = ItemId::new(5);
    let pause = |tables: &Tables| tables.music.get(&1).copied();
    let known = Pause {
        jukebox: first,
        played: None,
    };
    world.keeps(pause, Some(known)).await;
    for song in [1, -1] {
        one.say(99, |body| {
            body.write_i32(5);
            body.write_i32(0);
        })
        .await;
        assert_eq!(number(&one.until(PLAYS).await), song);
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }
    one.say(1325, |_| {}).await;
    assert_eq!(number(&one.until(PLAYS).await), -1);
}

#[tokio::test]
async fn a_jukebox_keeps_its_discs_when_it_is_moved_to_another_room() {
    let world = World::with(hall).await;
    let mut one = at_home(&world).await;
    one.say(3456, |body| {
        body.write_i32(2);
        body.write_i32(5);
    })
    .await;
    one.until(PLAYS).await;
    world.keeps(|tables| tables.music.len(), 0).await;
    one.until(NEW_THINGS).await;
    one.say(1258, |body| body.write_string("5 2 1 0").unwrap())
        .await;
    world.keeps(|tables| tables.music.len(), 1).await;
    for _ in 0..50 {
        one.say(1435, |_| {}).await;
        if told_discs(&mut one).await == (100, vec![(10, 1)]) {
            return;
        }
        tokio::time::sleep(BETWEEN_QUESTIONS).await;
    }
    panic!("the disc is not in it any more");
}

#[tokio::test]
async fn clients_hear_about_the_songs_they_ask_for() {
    let world = World::with(hall).await;
    let mut one = world.log_in(1).await;
    for code in ["nothing", "code2"] {
        one.say(3189, |body| body.write_string(code).unwrap()).await;
    }
    let body = one.until(CODE).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_string().unwrap(), "code2");
    assert_eq!(body.read_i32().unwrap(), 2);

    // The first says there are more than follow, and is not heard. Nobody is told of the same one twice.
    for asked in [&[9, 1][..], &[4, 2, 7, 1, 2]] {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        one.say(3082, |body| {
            for &number in asked {
                body.write_i32(number);
            }
        })
        .await;
    }
    let body = one.until(SONGS).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), 2);
    assert_eq!(body.read_i32().unwrap(), 2);
    let texts = [(); 3].map(|()| body.read_string().unwrap().into_owned());
    assert_eq!(texts, ["code2", "Song 2", "1:2,3"]);
    assert_eq!(body.read_i32().unwrap(), 200_000);
    assert_eq!(body.read_string().unwrap(), "Ada");
}

#[tokio::test]
async fn whoever_has_many_songs_hears_about_all_of_them() {
    let world = World::with(|tables| {
        hall(tables);
        // One is too long for any client, and there are 480 thousand bytes of the others.
        tables.songs = (1..=41).map(song).collect();
        for song in &mut tables.songs {
            song.notes = "1:1,1".repeat(2_400);
        }
        tables.songs[6].notes = "1:1,1".repeat(20_000);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.say(3082, |body| {
        for number in [41].into_iter().chain(1..=41) {
            body.write_i32(number);
        }
    })
    .await;
    let mut heard = Vec::new();
    while heard.len() < 40 {
        let body = one.until(SONGS).await;
        let mut body = PacketReader::new(&body);
        for _ in 0..body.read_i32().unwrap() {
            heard.push(body.read_i32().unwrap());
            for _ in 0..3 {
                body.read_string().unwrap();
            }
            body.read_i32().unwrap();
            body.read_string().unwrap();
        }
    }
    let right: Vec<i32> = (1..=41).filter(|&song| song != 7).collect();
    assert_eq!(heard, right);
}

#[tokio::test]
async fn whoever_throws_a_jukebox_away_has_the_discs_that_were_in_it() {
    let world = World::with(|tables| {
        hall(tables);
        tables.furniture.get_mut(&5).unwrap().place.room = 0;
    })
    .await;
    let mut one = at_home(&world).await;
    one.say(10_018, |body| {
        body.write_i32(5);
        body.write_i32(1);
    })
    .await;
    one.until(NEW_THINGS).await;
    one.say(2304, |_| {}).await;
    assert_eq!(own_discs(&mut one).await, [(10, 1), (11, 2), (12, 3)]);
    let place = |tables: &Tables| (tables.furniture[&10].place.room, tables.discs.len());
    world.keeps(place, (0, 0)).await;
    world
        .keeps(|tables| tables.furniture.contains_key(&5), false)
        .await;
}
