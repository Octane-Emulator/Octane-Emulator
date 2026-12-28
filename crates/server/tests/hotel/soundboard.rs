//! Pressing pads of the soundboard, and looking after them.

use std::path::PathBuf;
use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::account::Rank;
use polaris_server::soundboard::{FolderCare, Pressers, Sound};
use polaris_server::{House, sample};

use crate::memory::Tables;
use crate::people::{grant, rooms, talk, together, told, with};
use crate::world::{Client, World, number};

const SETTINGS: u16 = 9405;
const PRESSED: u16 = 9406;
const SILENT: u16 = 9440;
const CATALOGUE: u16 = 9441;
const CHANGED: u16 = 9442;

const PRESS: u16 = 9306;
const OPEN: u16 = 9307;
const ASK: u16 = 9340;
const VOLUME: u16 = 9341;
const ASK_ALL: u16 = 9342;
const PUT: u16 = 9343;
const ORDER: u16 = 9344;

fn sound(id: i32, rank: i32, pause: i32) -> Sound {
    Sound {
        id,
        name: format!("Pad {id}"),
        classname: format!("pad_{id}"),
        is_on: id != 4,
        place: id * 10,
        rank,
        pause,
        ..Sound::default()
    }
}

/// Room 1 has pads for everybody: one, one with a pause of its own, one for the staff and one that is off. Nobody waits for
/// their rank. User 1 looks after the pads.
fn board(tables: &mut Tables) {
    rooms(tables);
    tables.rooms.get_mut(&1).unwrap().soundboard = Pressers::Everybody;
    tables.sounds = vec![
        sound(1, 1, 0),
        sound(2, 1, 100),
        sound(3, 7, 0),
        sound(4, 1, 0),
    ];
    for user in [1, 2] {
        with(tables, user, |account| account.rank.sound_pause = 0);
    }
    with(tables, 1, |account| {
        grant(account, "acc_soundboard_manage");
        grant(account, "cmd_update_soundboard");
    });
    let rank = Rank {
        id: 1,
        ..sample::account(1).rank
    };
    tables.ranks = polaris_server::account::Ranks::new([rank], std::collections::HashMap::new());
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

/// Waits until the same thing may be asked again.
async fn pass_time(milliseconds: u64) {
    tokio::time::sleep(Duration::from_millis(milliseconds)).await;
}

/// Why nothing was heard, and for how long that goes on.
async fn silence(client: &mut Client, pad: i32) -> [i32; 2] {
    pass_time(260).await;
    ask(client, PRESS, &[pad]).await;
    let told = client.until(SILENT).await;
    let mut body = PacketReader::new(&told);
    [(); 2].map(|()| body.read_i32().unwrap())
}

/// Whether there are pads, how long somebody waits, which there are, and for whom.
async fn settings(client: &mut Client) -> (bool, i32, Vec<String>, i32) {
    let told = client.until(SETTINGS).await;
    let mut body = PacketReader::new(&told);
    let is_on = body.read_bool().unwrap();
    let pause = body.read_i32().unwrap();
    let count = body.read_i32().unwrap();
    for _ in 0..count {
        body.read_i32().unwrap();
        body.read_string().unwrap();
        body.read_string().unwrap();
    }
    let names = (0..count).map(|_| body.read_string().unwrap().into_owned());
    let names = names.collect();
    (is_on, pause, names, body.read_i32().unwrap())
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

async fn put(client: &mut Client, id: i32, name: &str, url: &str, more: Option<(&str, i32)>) {
    pass_time(510).await;
    client
        .say(PUT, |body| {
            body.write_i32(id);
            body.write_string(name).unwrap();
            body.write_string(url).unwrap();
            body.write_i32(1);
            body.write_bool(true);
            if let Some((classname, pause)) = more {
                body.write_string(classname).unwrap();
                body.write_i32(pause);
            }
        })
        .await;
}

/// What was done, what came of it, and to which pad.
async fn changed(client: &mut Client) -> [i32; 3] {
    let told = client.until(CHANGED).await;
    let mut body = PacketReader::new(&told);
    [(); 3].map(|()| body.read_i32().unwrap())
}

#[tokio::test]
async fn whoever_comes_in_is_told_of_their_pads() {
    let world = World::with(|tables| {
        board(tables);
        with(tables, 2, |account| account.rank.sound_pause = -1);
    })
    .await;
    let mut client = world.log_in(2).await;
    client.go_to(1).await;
    let pads = names(&["pad_1", "pad_2"]);
    assert_eq!(settings(&mut client).await, (true, 60, pads.clone(), 1));
    ask(&mut client, ASK, &[]).await;
    assert_eq!(settings(&mut client).await, (true, 60, pads, 1));
    ask(&mut client, VOLUME, &[250]).await;
    world
        .wait_for(|tables| tables.sound_volumes.get(&2) == Some(&100))
        .await;
}

#[tokio::test]
async fn everybody_hears_a_pad() {
    let world = World::with(board).await;
    let [mut one, mut two] = together(&world).await;
    ask(&mut two, PRESS, &[2]).await;
    for client in [&mut one, &mut two] {
        let told = client.until(PRESSED).await;
        let mut body = PacketReader::new(&told);
        assert_eq!(body.read_i32(), Ok(2));
        assert_eq!(body.read_string().unwrap(), "");
        assert_eq!(body.read_string().unwrap(), "Pad 2");
        assert_eq!(body.read_i32(), Ok(2));
        body.read_i32().unwrap();
        assert_eq!(body.read_string().unwrap(), "user-2");
        assert_eq!(body.read_string().unwrap(), "pad_2");
    }
    assert_eq!(silence(&mut two, 2).await, [5, 100]);
    for pad in [3, 4, 5] {
        assert_eq!(silence(&mut two, pad).await, [3, 0], "{pad}");
    }
    pass_time(260).await;
    ask(&mut two, PRESS, &[1]).await;
    assert_eq!(number(&one.until(PRESSED).await), 1);
}

#[tokio::test]
async fn whoever_waits_or_is_muted_is_not_heard() {
    let world = World::with(|tables| {
        board(tables);
        with(tables, 1, |account| account.rank.sound_pause = 50);
        with(tables, 2, |account| {
            account.chat.muted_until = crate::people::now() + 1000;
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    assert_eq!(silence(&mut one, 1).await, [3, 0], "they are in no room");
    one.go_to(1).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    assert_eq!(silence(&mut two, 1).await, [3, 0]);
    pass_time(260).await;
    ask(&mut one, PRESS, &[1]).await;
    one.until(PRESSED).await;
    assert_eq!(silence(&mut one, 1).await, [1, 50]);
}

#[tokio::test]
async fn the_owner_says_who_may_press_pads() {
    let world = World::with(board).await;
    let [mut one, mut two] = together(&world).await;
    settings(&mut one).await;
    settings(&mut two).await;
    // It is not for others to say, and their client is told how it is.
    ask(&mut two, OPEN, &[0]).await;
    assert_eq!(settings(&mut two).await.3, 1);

    ask(&mut one, OPEN, &[2]).await;
    assert_eq!(settings(&mut one).await.3, 2);
    let (is_on, _, _, openness) = settings(&mut two).await;
    assert_eq!((is_on, openness), (true, 2));
    assert_eq!(silence(&mut two, 1).await, [4, 0]);
    ask(&mut one, PRESS, &[1]).await;
    two.until(PRESSED).await;

    pass_time(1010).await;
    ask(&mut one, OPEN, &[7]).await;
    assert_eq!(settings(&mut two).await.3, 0);
    assert_eq!(silence(&mut one, 1).await, [2, 0]);
    world
        .wait_for(|tables| tables.rooms[&1].soundboard == Pressers::Off)
        .await;
}

#[tokio::test]
async fn pads_are_looked_after_by_those_who_may() {
    let world = World::with(board).await;
    let [mut one, mut two] = together(&world).await;
    settings(&mut two).await;
    ask(&mut two, ASK_ALL, &[]).await;
    ask(&mut two, ORDER, &[0]).await;
    let before = two.before(CHANGED).await;
    assert!(!before.contains(&CATALOGUE));
    put(&mut two, 0, "Bell", "", Some(("bell", 0))).await;
    assert_eq!(changed(&mut two).await, [1, 1, 0]);

    ask(&mut one, ASK_ALL, &[]).await;
    assert_eq!(number(&one.until(CATALOGUE).await), 4);
    for (id, name, url, more, right) in [
        (0, " ", "", Some(("bell", 0)), 2),
        (0, "Bell", "ftp://bell", None, 3),
        (0, "Bell", "", Some(("bell", 3601)), 9),
        (99, "Bell", "/bell.mp3", None, 6),
    ] {
        put(&mut one, id, name, url, more).await;
        assert_eq!(changed(&mut one).await, [1, right, 0], "{right}");
    }
    put(&mut one, 0, "Bell", "", Some((" BELL", 5))).await;
    assert_eq!(changed(&mut one).await, [1, 0, 5]);
    let pads = names(&["pad_1", "pad_2", "bell"]);
    assert_eq!(settings(&mut two).await, (true, 0, pads, 1));
    // An older client says nothing of the pause, which stays as it was.
    put(&mut one, 5, "Bell", "/bell.mp3", None).await;
    assert_eq!(changed(&mut one).await, [1, 0, 5]);
    world.change(|tables| {
        let bell = tables.sounds.last().unwrap();
        assert_eq!((bell.pause, bell.classname.as_str()), (5, ""));
        assert_eq!((bell.place, bell.url.as_str()), (50, "/bell.mp3"));
    });
    settings(&mut two).await;

    for (ids, right) in [
        (&[2, 1, 2][..], 5),
        (&[501], 5),
        (&[-1], 5),
        (&[5, 5, 2, 1, 3, 4], 0),
    ] {
        pass_time(510).await;
        ask(&mut one, ORDER, ids).await;
        assert_eq!(changed(&mut one).await, [2, right, 0], "{ids:?}");
    }
    let pads = names(&["", "pad_2", "pad_1"]);
    assert_eq!(settings(&mut two).await.2, pads);
    world.change(|tables| {
        assert_eq!(tables.sound_log.len(), 3);
        assert_eq!(tables.sound_log[2], (1, "[5, 2, 1, 3, 4]".to_owned()));
    });
}

/// A folder with these files in it.
fn folder(name: &str, files: &[&str]) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("polaris-{name}-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&folder));
    std::fs::create_dir_all(&folder).unwrap();
    for file in files {
        std::fs::write(folder.join(file), "").unwrap();
    }
    folder
}

#[tokio::test]
async fn new_files_get_a_pad_each() {
    let folder = folder(
        "sounds",
        &["1234567 Big Bell.MP3", "pad_1.ogg", "notes.txt"],
    );
    let manifest = folder.join("SoundData.json");
    let house = House {
        sounds: FolderCare {
            sounds: folder.to_str().unwrap().to_owned(),
            manifest: manifest.to_str().unwrap().to_owned(),
            rank: 1,
            pause: 9,
            ..FolderCare::default()
        },
        ..World::house()
    };
    let world = World::open(house, board).await;
    let mut client = world.log_in(1).await;
    client.go_to(1).await;
    settings(&mut client).await;
    talk(&mut client, ":update_soundboard").await;
    let pads = names(&["pad_1", "pad_2", "big_bell"]);
    assert_eq!(settings(&mut client).await.2, pads);
    let done =
        "Soundboard updated: 1 new pads, 1 files renamed, 2 manifest entries added, 0 unchanged.";
    told(&mut client, done).await;
    assert!(folder.join("big_bell.mp3").exists());
    world.change(|tables| {
        let bell = tables.sounds.last().unwrap();
        assert_eq!((bell.name.as_str(), bell.pause), ("Big Bell", 9));
    });

    talk(&mut client, ":reload_soundboard").await;
    let done =
        "Soundboard updated: 0 new pads, 0 files renamed, 0 manifest entries added, 2 unchanged.";
    told(&mut client, done).await;
    std::fs::write(manifest, "[]").unwrap();
    talk(&mut client, ":update_soundboard").await;
    let failed =
        "The soundboard folder could not be read: The sound manifest is not a JSON object: ";
    let (text, _) = crate::people::line(&mut client, crate::people::WHISPER).await;
    assert!(text.starts_with(failed), "{text}");
    std::fs::remove_dir_all(folder).unwrap();
}

#[tokio::test]
async fn without_a_folder_nothing_is_gone_through() {
    let world = World::with(board).await;
    let mut client = world.log_in(1).await;
    client.go_to(1).await;
    talk(&mut client, ":update_soundboard").await;
    told(
        &mut client,
        "Set soundboard.sync.sounds.path and soundboard.sync.manifest.path in emulator_settings first.",
    )
    .await;
}
